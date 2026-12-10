//! Gọi endpoint `/v1/models` của provider để lấy danh sách model.
//!
//! Mỗi relay một kiểu: có cái nhận `Authorization: Bearer`, có cái chỉ nhận
//! `x-api-key`. Có cái base đã kèm `/v1`, có cái chưa. Nên thử lần lượt các
//! tổ hợp và lấy kết quả đầu tiên thành công.

use serde_json::Value;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy)]
enum Auth {
    Bearer,
    XApiKey,
}

pub fn normalize_base(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

/// Ghép `/v1/models` mà không nhân đôi `/v1` khi base đã có sẵn.
pub fn models_url(base: &str) -> String {
    let base = base.trim_end_matches('/');
    if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    }
}

pub async fn fetch_models(base_url: &str, api_key: &str) -> Result<Vec<String>, String> {
    let base = normalize_base(base_url);
    if base.is_empty() {
        return Err("Chưa nhập Base URL".into());
    }
    if api_key.trim().is_empty() {
        return Err("Chưa nhập API key".into());
    }

    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| format!("Không tạo được HTTP client: {e}"))?;

    let v1 = models_url(&base);
    let plain = format!("{base}/models");
    let attempts = [
        (v1.clone(), Auth::Bearer),
        (v1, Auth::XApiKey),
        (plain.clone(), Auth::Bearer),
        (plain, Auth::XApiKey),
    ];

    let mut errors: Vec<String> = Vec::new();
    for (url, auth) in attempts {
        let mut req = client.get(&url);
        req = match auth {
            Auth::Bearer => req.header("authorization", format!("Bearer {}", api_key.trim())),
            Auth::XApiKey => req
                .header("x-api-key", api_key.trim())
                .header("anthropic-version", "2023-06-01"),
        };
        match req.send().await {
            Ok(resp) => {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                if status.is_success() {
                    let mut models = parse_models(&body);
                    if models.is_empty() {
                        errors.push(format!("{} {} — phản hồi không có model", status.as_u16(), url));
                        continue;
                    }
                    models.sort_by_key(|m| (rank(m), m.to_lowercase()));
                    models.dedup_by(|a, b| a.to_lowercase() == b.to_lowercase());
                    return Ok(models);
                }
                errors.push(format!("{} {} — {}", status.as_u16(), url, snippet(&body)));
            }
            Err(e) => errors.push(format!("{url} — {e}")),
        }
    }

    Err(if errors.is_empty() {
        "Không gọi được endpoint models".to_string()
    } else {
        errors.join("\n")
    })
}

/// Một số relay gắn hậu tố cỡ ngữ cảnh vào tên model, ví dụ `claude-sonnet-5[1M]`.
/// Bỏ đúng hậu tố `[1M]` ở cuối, giữ nguyên phần còn lại.
pub fn clean_model(model: &str) -> String {
    let s = model.trim();
    let lower = s.to_lowercase();
    match lower.rfind("[1m]") {
        Some(pos) if pos + 4 == s.len() => s[..pos].trim_end().to_string(),
        _ => s.to_string(),
    }
}

fn rank(model: &str) -> u8 {
    let m = model.to_lowercase();
    if m.contains("claude") {
        0
    } else if m.contains("gpt") || m.contains("o1") || m.contains("o3") {
        1
    } else {
        2
    }
}

pub(crate) fn snippet(body: &str) -> String {
    let one_line = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = one_line.chars().take(240).collect();
    if cut.is_empty() {
        "(rỗng)".to_string()
    } else {
        cut
    }
}

/// Nhận cả `{data:[{id}]}`, `{models:[{name}]}`, `{results:[...]}` và mảng chuỗi.
pub fn parse_models(text: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();

    match &value {
        Value::Array(items) => {
            for item in items {
                pick_model(item, &mut out);
            }
        }
        Value::Object(obj) => {
            let arr = ["data", "models", "results", "model_list"]
                .iter()
                .find_map(|key| obj.get(*key).and_then(|v| v.as_array()));
            if let Some(items) = arr {
                for item in items {
                    pick_model(item, &mut out);
                }
            } else if let Some(single) = obj.get("id").and_then(|v| v.as_str()) {
                out.push(single.to_string());
            }
        }
        _ => {}
    }

    out.into_iter()
        .map(|m| clean_model(m.trim().trim_start_matches("models/")))
        .filter(|m| !m.is_empty() && !is_non_chat(m))
        .collect()
}

fn pick_model(item: &Value, out: &mut Vec<String>) {
    if let Some(s) = item.as_str() {
        out.push(s.to_string());
        return;
    }
    for key in ["id", "name", "model", "model_id"] {
        if let Some(s) = item.get(key).and_then(|v| v.as_str()) {
            out.push(s.to_string());
            return;
        }
    }
}

/// Bỏ các model không dùng để chat được — chọn nhầm sẽ làm Claude Code lỗi.
fn is_non_chat(model: &str) -> bool {
    let m = model.to_lowercase();
    [
        "embed",
        "whisper",
        "tts",
        "dall-e",
        "moderation",
        "rerank",
        "image",
        "audio",
        "realtime",
        "transcribe",
        "speech",
    ]
    .iter()
    .any(|k| m.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_them_scheme_va_bo_slash() {
        assert_eq!(normalize_base(" hhtechapi.com/ "), "https://hhtechapi.com");
        assert_eq!(normalize_base("https://x.vn//"), "https://x.vn");
        assert_eq!(normalize_base(""), "");
    }

    #[test]
    fn khong_nhan_doi_v1() {
        assert_eq!(models_url("https://x.vn"), "https://x.vn/v1/models");
        assert_eq!(models_url("https://x.vn/v1"), "https://x.vn/v1/models");
        assert_eq!(models_url("https://x.vn/v1/"), "https://x.vn/v1/models");
    }

    #[test]
    fn doc_dang_openai() {
        let body = r#"{"object":"list","data":[{"id":"claude-sonnet-5-5"},{"id":"text-embedding-3"}]}"#;
        assert_eq!(parse_models(body), vec!["claude-sonnet-5-5"]);
    }

    #[test]
    fn doc_dang_models_va_bo_tien_to() {
        let body = r#"{"models":[{"name":"models/claude-opus-5-5"},{"id":"claude-haiku-5-5"}]}"#;
        assert_eq!(
            parse_models(body),
            vec!["claude-opus-5-5", "claude-haiku-5-5"]
        );
    }

    #[test]
    fn doc_mang_chuoi() {
        let body = r#"["claude-sonnet-5-5","claude-opus-5-5"]"#;
        assert_eq!(
            parse_models(body),
            vec!["claude-sonnet-5-5", "claude-opus-5-5"]
        );
    }

    #[test]
    fn json_hong_tra_rong() {
        assert!(parse_models("<html>502</html>").is_empty());
        assert!(parse_models("").is_empty());
    }

    #[test]
    fn bo_hau_to_1m() {
        assert_eq!(clean_model("claude-sonnet-5[1M]"), "claude-sonnet-5");
        assert_eq!(clean_model("claude-sonnet-5[1m]"), "claude-sonnet-5");
        assert_eq!(clean_model(" claude-opus-5 [1M] "), "claude-opus-5");
        assert_eq!(clean_model("claude-haiku-5-5"), "claude-haiku-5-5");
        assert_eq!(clean_model("[1M]x"), "[1M]x");

        let body = r#"{"data":[{"id":"claude-sonnet-5[1M]"},{"id":"claude-sonnet-5"},{"id":"claude-opus-5[1M]"}]}"#;
        assert_eq!(
            parse_models(body),
            vec!["claude-sonnet-5", "claude-sonnet-5", "claude-opus-5"]
        );
    }

    #[test]
    fn sap_xep_claude_len_dau() {
        let body = r#"{"data":[{"id":"gpt-4o"},{"id":"claude-sonnet-5-5"},{"id":"zzz"}]}"#;
        let mut models = parse_models(body);
        models.sort_by_key(|m| (rank(m), m.to_lowercase()));
        assert_eq!(models[0], "claude-sonnet-5-5");
    }
}
