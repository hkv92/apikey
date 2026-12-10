//! Đọc số dư và request cuối của provider có API quản lý (hiện là Vilao).
//!
//! PAT gắn với tài khoản chứ không gắn với từng key chat: mọi provider dùng chung
//! một PAT sẽ thấy cùng số dư và cùng request cuối của tài khoản đó. Key chat
//! `sk-...` không gọi được endpoint này.

use crate::probe::{normalize_base, snippet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);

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
    /// Chỉ có khi hỏi nhịp chậm; nhịp nhanh trả `None` để UI giữ số cũ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<UsageLast>,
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

async fn get_json(client: &reqwest::Client, url: &str, pat: &str) -> Result<Value, String> {
    let resp = client
        .get(url)
        .header("authorization", format!("Bearer {pat}"))
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("{url} — {e}"))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("{} {} — {}", status.as_u16(), url, snippet(&body)));
    }
    serde_json::from_str(&body).map_err(|e| format!("{url} — phản hồi không đọc được: {e}"))
}

/// Lịch sử trả mới nhất trước; `page_size=1` chỉ lấy đúng request mới nhất.
fn first_record(body: &Value) -> Option<UsageLast> {
    let item = body.get("data").and_then(Value::as_array)?.first()?;
    let num = |key: &str| item.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    Some(UsageLast {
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
    })
}

pub async fn fetch_usage(base_url: &str, pat: &str, deep: bool) -> Result<UsageSummary, String> {
    let root = api_root(base_url);
    if root.is_empty() {
        return Err("Chưa nhập Base URL".into());
    }
    let pat = pat.trim();
    if !pat.starts_with("pat-") {
        return Err("Chưa nhập PAT (pat-...)".into());
    }

    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| format!("Không tạo được HTTP client: {e}"))?;

    // Số dư đổi chậm nên chỉ hỏi ở nhịp chậm; lỗi số dư không làm mất request cuối.
    let balance = if deep {
        match get_json(&client, &format!("{root}/api/v2/account/balance"), pat).await {
            Ok(body) => body
                .get("data")
                .and_then(|d| d.get("balance"))
                .and_then(Value::as_f64),
            Err(e) => {
                eprintln!("apikey: đọc số dư lỗi: {e}");
                None
            }
        }
    } else {
        None
    };

    let body = get_json(
        &client,
        &format!("{root}/api/v2/llm/usage?page_size=1"),
        pat,
    )
    .await?;

    Ok(UsageSummary {
        balance,
        last: first_record(&body),
    })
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
    fn lay_dung_ban_ghi_moi_nhat() {
        let body = json!({"data":[
            {"model_id":"m1","input_tokens":20,"output_tokens":3,"total_cost":2.5,"latency_ms":40,"created_at":"t2","success":false},
            {"model_id":"m2","input_tokens":10,"output_tokens":2,"total_cost":1.5,"latency_ms":30,"created_at":"t1","success":true}
        ]});
        let last = first_record(&body).unwrap();
        assert_eq!(last.model, "m1");
        assert_eq!(last.input_tokens, 20);
        assert_eq!(last.output_tokens, 3);
        assert_eq!(last.cost, 2.5);
        assert_eq!(last.latency_ms, 40);
        assert_eq!(last.created_at, "t2");
        assert!(!last.success);
    }

    #[test]
    fn lich_su_rong_tra_none() {
        assert!(first_record(&json!({"data": []})).is_none());
        assert!(first_record(&json!({})).is_none());
    }
}
