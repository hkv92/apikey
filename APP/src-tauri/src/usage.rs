//! Đọc số dư và request cuối của provider có API quản lý (hiện là Vilao).
//!
//! Số dư là của cả tài khoản (Vilao chỉ có một ví). Request cuối thì lấy của
//! đúng key đang dùng: Vilao không cho lọc lịch sử theo key (tham số lọc bị bỏ
//! qua — đã xác minh trong TEST\03-vilao-usage-probe), nên mỗi lần hỏi sẽ lấy
//! danh sách key để khớp với key đang dùng, rồi dò từng trang lịch sử và dừng
//! ngay khi chạm mốc để không đọc lại toàn bộ lịch sử.

use crate::probe::{normalize_base, snippet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
/// Số trang lịch sử tối đa mỗi lần hỏi (Vilao trả ~100 dòng/trang); chặn việc
/// đọc dài vô hạn khi key ít được dùng, trong khi vẫn phủ được vài giờ hoạt động.
const MAX_USAGE_PAGES: usize = 10;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UsageLast {
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost: f64,
    pub latency_ms: u64,
    pub created_at: String,
    pub success: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct UsageSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
    /// Request mới nhất của đúng key đang dùng; `None` = chưa thấy request nào mới.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<UsageLast>,
}

/// Một dòng trong danh sách key của Vilao; `key_prefix` là dạng rút gọn
/// kiểu `sk-cade...25a5`, không phải key đầy đủ.
#[derive(Clone, Debug, Deserialize)]
struct VilaoKey {
    id: String,
    key_prefix: String,
    #[serde(default)]
    last_used_at: Option<String>,
}

/// `https://api.vilao.ai/v1` → `https://vilao.ai`.
fn api_root(base: &str) -> String {
    let base = normalize_base(base);
    let Some((scheme, rest)) = base.split_once("://") else {
        return String::new();
    };
    let host = rest.split('/').next().unwrap_or("");
    let host = host.strip_prefix("api.").unwrap_or(host);
    if host.is_empty() {
        return String::new();
    }
    format!("{scheme}://{host}")
}

async fn get_json(
    client: &reqwest::Client,
    url: &str,
    page_token: Option<&str>,
    pat: &str,
) -> Result<(Value, Option<String>), String> {
    let mut req = client
        .get(url)
        .header("authorization", format!("Bearer {pat}"))
        .header("accept", "application/json");
    if let Some(token) = page_token {
        req = req.query(&[("page_token", token)]);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("{url} — {e}"))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("{} {} — {}", status.as_u16(), url, snippet(&body)));
    }
    let value: Value =
        serde_json::from_str(&body).map_err(|e| format!("{url} — phản hồi không đọc được: {e}"))?;
    let next_page_token = value
        .get("next_page_token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string);
    Ok((value, next_page_token))
}

/// Vilao chỉ giữ key dạng rút gọn `đầu...cuối`; khớp với key đầy đủ khi trùng
/// cả phần đầu và phần cuối.
fn key_matches(key_prefix: &str, full_key: &str) -> bool {
    let full_key = full_key.trim();
    if full_key.is_empty() {
        return false;
    }
    let (head, tail) = key_prefix.split_once("...").unwrap_or((key_prefix, ""));
    full_key.starts_with(head) && (tail.is_empty() || full_key.ends_with(tail))
}

/// Khi nhiều key trùng nhau thì lấy key có lần dùng gần nhất.
fn pick_key<'a>(full_key: &str, keys: &'a [VilaoKey]) -> Option<&'a VilaoKey> {
    keys.iter()
        .filter(|k| key_matches(&k.key_prefix, full_key))
        .max_by_key(|k| k.last_used_at.clone().unwrap_or_default())
}

fn to_record(item: &Value) -> UsageLast {
    let num = |key: &str| item.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    UsageLast {
        model: item
            .get("model_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        input_tokens: num("input_tokens") as u64,
        output_tokens: num("output_tokens") as u64,
        cost: num("total_cost"),
        latency_ms: num("latency_ms") as u64,
        created_at: item
            .get("created_at")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        success: item
            .get("success")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    }
}

/// Lịch sử trả theo thời gian giảm. Dò từng trang để tìm request mới nhất của
/// đúng key, tạo sau mốc `since`; chạm mốc hoặc hết dữ liệu thì dừng.
async fn fetch_latest_for_key(
    client: &reqwest::Client,
    root: &str,
    pat: &str,
    key_id: &str,
    since: Option<&str>,
) -> Result<Option<UsageLast>, String> {
    let url = format!("{root}/api/v2/llm/usage");
    let mut next: Option<String> = None;

    for _page in 0..MAX_USAGE_PAGES {
        let (body, next_token) = get_json(client, &url, next.as_deref(), pat).await?;
        let rows: Vec<Value> = body
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for row in &rows {
            let is_match = row.get("consumer_key_id").and_then(Value::as_str) == Some(key_id);
            if let Some(created) = row.get("created_at").and_then(Value::as_str) {
                let at_or_before_marker = since.map_or(false, |s| created <= s);
                if at_or_before_marker {
                    // Chạm mốc: trùng đúng key thì đây là request mới nhất của key,
                    // còn không thì không có gì mới.
                    return Ok(if is_match {
                        Some(to_record(row))
                    } else {
                        None
                    });
                }
                if is_match {
                    return Ok(Some(to_record(row)));
                }
            }
        }
        next = next_token;
        if next.is_none() {
            break;
        }
    }
    Ok(None)
}

/// Số dư ví của tài khoản; lỗi không làm hỏng kết quả chung.
async fn fetch_balance(client: &reqwest::Client, root: &str, pat: &str) -> Option<f64> {
    match get_json(client, &format!("{root}/api/v2/account/balance"), None, pat).await {
        Ok((body, _)) => body
            .get("data")
            .and_then(|d| d.get("balance"))
            .and_then(Value::as_f64),
        Err(e) => {
            crate::devlog::log_dev!("apikey: đọc số dư Vilao lỗi: {e}");
            None
        }
    }
}

/// Danh sách key của tài khoản; lỗi trả ra để giữ nguyên số liệu cũ ở tầng trên.
async fn fetch_keys(
    client: &reqwest::Client,
    root: &str,
    pat: &str,
) -> Result<Vec<VilaoKey>, String> {
    let (body, _) = get_json(client, &format!("{root}/api/v2/llm/keys"), None, pat).await?;
    Ok(body
        .get("data")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|v| serde_json::from_value::<VilaoKey>(v.clone()).ok())
        .collect())
}

/// Số dư tài khoản và request mới nhất của đúng key đang dùng.
///
/// `seen` là mốc thời gian bản ghi đã hiển thị ở lần hỏi trước; mốc dò là giá
/// trị lớn hơn giữa mốc đó và lần dùng cuối của key (Vilao trả sẵn trong danh
/// sách key) nên không phải đọc lại toàn bộ lịch sử.
pub async fn fetch_usage(
    base_url: &str,
    pat: &str,
    api_key: &str,
    seen: Option<&str>,
) -> Result<UsageSummary, String> {
    let root = api_root(base_url);
    if root.is_empty() {
        return Err("Chưa nhập Base URL".into());
    }
    let pat = pat.trim();
    if !pat.starts_with("pat-") {
        return Err("Chưa nhập PAT (pat-...)".into());
    }
    let api_key = api_key.trim();

    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| format!("Không tạo được HTTP client: {e}"))?;

    let balance = fetch_balance(&client, &root, pat).await;

    let mut last: Option<UsageLast> = None;
    // Lỗi lấy danh sách key không làm hỏng số dư; chu kỳ sau thử lại.
    let keys = match fetch_keys(&client, &root, pat).await {
        Ok(keys) => keys,
        Err(e) => {
            crate::devlog::log_dev!("apikey: đọc danh sách key Vilao lỗi: {e}");
            return Ok(UsageSummary {
                balance,
                last: None,
            });
        }
    };
    let picked = pick_key(api_key, &keys);
    match picked {
        Some(key) => crate::devlog::log_trace!(
            "apikey: khớp key '{}' (lần dùng cuối {:?}), tổng {} key",
            key.key_prefix,
            key.last_used_at,
            keys.len()
        ),
        None => crate::devlog::log_trace!(
            "apikey: KHÔNG khớp key nào trong {} key của tài khoản -> không có request cuối",
            keys.len()
        ),
    }
    if let Some(key) = picked {
        // `last_used_at` là mốc Vilao trả sẵn cho key này; chuỗi `0001-01-01`
        // nghĩa là key chưa từng dùng.
        let last_used = key
            .last_used_at
            .as_deref()
            .filter(|v| !v.starts_with("0001-01-01"));
        let seen_empty = seen.map_or(true, |s| s.trim().is_empty());
        // Key chưa từng dùng và chưa thấy request nào trước đó: không tốn trang đọc.
        if last_used.is_some() || !seen_empty {
            let since = [seen.unwrap_or_default(), last_used.unwrap_or_default()]
                .iter()
                .copied()
                .filter(|v| !v.trim().is_empty())
                .max();
            last = match fetch_latest_for_key(&client, &root, pat, &key.id, since).await {
                Ok(record) => record,
                // Lỗi mạng: không làm hỏng số dư đã lấy được.
                Err(e) => {
                    crate::devlog::log_dev!("apikey: đọc lịch sử Vilao lỗi: {e}");
                    None
                }
            };
        }
    }

    Ok(UsageSummary { balance, last })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn api_root_bo_api_va_duong_dan() {
        assert_eq!(api_root("https://api.vilao.ai"), "https://vilao.ai");
        assert_eq!(api_root("https://api.vilao.ai/v1"), "https://vilao.ai");
        assert_eq!(api_root("vilao.ai"), "https://vilao.ai");
        assert_eq!(api_root(""), "");
    }

    #[test]
    fn khop_key_dang_rut_gon() {
        assert!(key_matches("sk-cade...25a5", "sk-cadededede25a5"));
        assert!(!key_matches("sk-cade...25a5", "sk-cadededede9999"));
        assert!(!key_matches("sk-cade...25a5", ""));
        // Vilao trả key dạng đầy đủ (không rút gọn) thì khớp nguyên văn.
        assert!(key_matches("sk-abcdef123456", "sk-abcdef123456"));
    }

    #[test]
    fn chon_key_dang_dung_gan_nhat() {
        let keys = vec![
            VilaoKey {
                id: "k1".into(),
                key_prefix: "sk-cade...25a5".into(),
                last_used_at: Some("2026-12-01T00:00:00Z".into()),
            },
            VilaoKey {
                id: "k2".into(),
                key_prefix: "sk-cade...25a5".into(),
                last_used_at: Some("2026-12-02T00:00:00Z".into()),
            },
        ];
        let hit = pick_key("sk-cadededede25a5", &keys).unwrap();
        assert_eq!(hit.id, "k2");
    }

    #[test]
    fn doc_truong_ban_ghi() {
        let rec = to_record(&json!({
            "model_id":"m1","input_tokens":20,"output_tokens":3,
            "total_cost":2.5,"latency_ms":40,"created_at":"t1","success":false
        }));
        assert_eq!(rec.model, "m1");
        assert_eq!(rec.input_tokens, 20);
        assert_eq!(rec.output_tokens, 3);
        assert_eq!(rec.cost, 2.5);
        assert_eq!(rec.created_at, "t1");
        assert!(!rec.success);
    }
}
