//! Ghi cấu hình provider vào `~/.claude/settings.json`.
//!
//! Chỉ đụng tới đúng các khoá `ANTHROPIC_*` trong `env`, giữ nguyên mọi thứ
//! khác (permissions, plugins, theme, modelSettings, các env lạ...).

use crate::{probe, Provider};
use chrono::Local;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn first_non_empty(values: &[&str]) -> String {
    values
        .iter()
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

/// Cặp env sẽ ghi, đúng theo thứ tự Claude Code đọc.
pub fn env_pairs(p: &Provider) -> Vec<(String, String)> {
    let base = probe::normalize_base(&p.base_url);
    let sonnet = first_non_empty(&[&p.sonnet, &p.model]);
    let opus = first_non_empty(&[&p.opus, &p.sonnet, &p.model]);
    let haiku = first_non_empty(&[&p.haiku, &p.sonnet, &p.model]);
    let fable = first_non_empty(&[&p.fable, &p.opus, &p.sonnet, &p.model]);
    let main = first_non_empty(&[&p.model, &p.sonnet, &p.opus, &p.haiku]);

    vec![
        ("ANTHROPIC_BASE_URL".into(), base),
        ("ANTHROPIC_AUTH_TOKEN".into(), p.key.trim().to_string()),
        ("ANTHROPIC_MODEL".into(), main),
        ("ANTHROPIC_DEFAULT_SONNET_MODEL".into(), sonnet.clone()),
        ("ANTHROPIC_DEFAULT_SONNET_MODEL_NAME".into(), sonnet),
        ("ANTHROPIC_DEFAULT_OPUS_MODEL".into(), opus.clone()),
        ("ANTHROPIC_DEFAULT_OPUS_MODEL_NAME".into(), opus),
        ("ANTHROPIC_DEFAULT_HAIKU_MODEL".into(), haiku.clone()),
        ("ANTHROPIC_DEFAULT_HAIKU_MODEL_NAME".into(), haiku),
        ("ANTHROPIC_DEFAULT_FABLE_MODEL".into(), fable.clone()),
        ("ANTHROPIC_DEFAULT_FABLE_MODEL_NAME".into(), fable),
    ]
}

/// Merge env vào object gốc. Tách riêng để test được mà không cần file.
pub fn merge_env(root: &mut Value, p: &Provider) {
    if !root.is_object() {
        *root = json!({});
    }
    let obj = root.as_object_mut().expect("đã kiểm tra là object");
    let env = obj.entry("env").or_insert_with(|| json!({}));
    if !env.is_object() {
        *env = json!({});
    }
    let env = env.as_object_mut().expect("vừa mới đảm bảo là object");

    // Để cả API key gốc lẫn auth token thì Claude Code có thể nhặt nhầm key cũ.
    env.remove("ANTHROPIC_API_KEY");

    for (k, v) in env_pairs(p) {
        env.insert(k, Value::String(v));
    }
}

pub fn apply(path: &Path, p: &Provider) -> Result<Option<String>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}".to_string(),
        Err(e) => return Err(format!("Không đọc được {}: {e}", path.display())),
    };

    let mut root: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&text)
            .map_err(|e| format!("settings.json đang không phải JSON hợp lệ: {e}"))?
    };
    if !root.is_object() {
        return Err("settings.json gốc không phải object JSON".into());
    }

    merge_env(&mut root, p);

    let backup = if path.exists() {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        let stamp = Local::now().format("%Y%m%d%H%M%S");
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("settings.json");
        let backup: PathBuf = dir.join(format!("{name}.backup.{stamp}"));
        std::fs::write(&backup, &text)
            .map_err(|e| format!("Không tạo được file backup: {e}"))?;
        Some(backup.display().to_string())
    } else {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Không tạo được thư mục ~/.claude: {e}"))?;
        }
        None
    };

    let out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    crate::store::atomic_write(path, &format!("{out}\n"))?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider() -> Provider {
        Provider {
            id: "p1".into(),
            name: "test".into(),
            key: "sk-abc".into(),
            base_url: "hhtechapi.com/".into(),
            model: "claude-sonnet-5-5".into(),
            sonnet: "claude-sonnet-5-5".into(),
            opus: "claude-opus-5-5".into(),
            haiku: "claude-haiku-5-5".into(),
            fable: "claude-fable-5-2".into(),
            models: vec![],
        }
    }

    #[test]
    fn day_du_khoa_env() {
        let env: std::collections::HashMap<_, _> = env_pairs(&provider()).into_iter().collect();
        assert_eq!(env["ANTHROPIC_BASE_URL"], "https://hhtechapi.com");
        assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "sk-abc");
        assert_eq!(env["ANTHROPIC_MODEL"], "claude-sonnet-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_SONNET_MODEL"], "claude-sonnet-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_SONNET_MODEL_NAME"], "claude-sonnet-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_OPUS_MODEL"], "claude-opus-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_OPUS_MODEL_NAME"], "claude-opus-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_HAIKU_MODEL"], "claude-haiku-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_HAIKU_MODEL_NAME"], "claude-haiku-5-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_FABLE_MODEL"], "claude-fable-5-2");
        assert_eq!(env["ANTHROPIC_DEFAULT_FABLE_MODEL_NAME"], "claude-fable-5-2");
    }

    #[test]
    fn thieu_fable_thi_lay_opus() {
        let mut p = provider();
        p.fable.clear();
        let env: std::collections::HashMap<_, _> = env_pairs(&p).into_iter().collect();
        assert_eq!(env["ANTHROPIC_DEFAULT_FABLE_MODEL"], "claude-opus-5-5");
    }

    #[test]
    fn thieu_haiku_thi_lay_sonnet() {
        let mut p = provider();
        p.haiku.clear();
        let env: std::collections::HashMap<_, _> = env_pairs(&p).into_iter().collect();
        assert_eq!(env["ANTHROPIC_DEFAULT_HAIKU_MODEL"], "claude-sonnet-5-5");
    }

    #[test]
    fn thieu_opus_thi_lay_sonnet() {
        let mut p = provider();
        p.opus.clear();
        let env: std::collections::HashMap<_, _> = env_pairs(&p).into_iter().collect();
        assert_eq!(env["ANTHROPIC_DEFAULT_OPUS_MODEL"], "claude-sonnet-5-5");
    }

    #[test]
    fn giu_nguyen_phan_con_lai_cua_settings() {
        let mut root: Value = serde_json::from_str(
            r#"{
              "env": {"API_TIMEOUT_MS": "3000000", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "ANTHROPIC_API_KEY": "sk-old"},
              "permissions": {"allow": ["Bash(git status:*)"]},
              "theme": "dark",
              "enabledPlugins": {"x@y": false}
            }"#,
        )
        .unwrap();

        merge_env(&mut root, &provider());

        let env = root["env"].as_object().unwrap();
        assert_eq!(env["API_TIMEOUT_MS"], "3000000");
        assert_eq!(env["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"], "1");
        assert_eq!(env["ANTHROPIC_BASE_URL"], "https://hhtechapi.com");
        assert!(!env.contains_key("ANTHROPIC_API_KEY"), "phải xoá key cũ");
        assert_eq!(root["theme"], "dark");
        assert_eq!(root["permissions"]["allow"][0], "Bash(git status:*)");
        assert_eq!(root["enabledPlugins"]["x@y"], false);
    }

    #[test]
    fn tao_env_neu_chua_co() {
        let mut root = json!({});
        merge_env(&mut root, &provider());
        assert_eq!(root["env"]["ANTHROPIC_MODEL"], "claude-sonnet-5-5");
    }

    #[test]
    fn env_hong_bi_thay_bang_object() {
        let mut root = json!({ "env": "hỏng" });
        merge_env(&mut root, &provider());
        assert!(root["env"].is_object());
    }

    #[test]
    fn ghi_file_that_va_tao_backup() {
        let dir = std::env::temp_dir().join(format!("apikey-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"env":{"A":"1"},"theme":"dark"}"#).unwrap();

        let backup = apply(&path, &provider()).unwrap().expect("phải có backup");
        assert!(Path::new(&backup).exists());

        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["theme"], "dark");
        assert_eq!(after["env"]["A"], "1");
        assert_eq!(after["env"]["ANTHROPIC_BASE_URL"], "https://hhtechapi.com");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_chua_ton_tai_thi_tao_moi() {
        let dir = std::env::temp_dir().join(format!("apikey-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        let backup = apply(&path, &provider()).unwrap();
        assert!(backup.is_none());
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["env"]["ANTHROPIC_AUTH_TOKEN"], "sk-abc");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_hong_thi_bao_loi_chu_khong_ghi_de() {
        let dir = std::env::temp_dir().join(format!("apikey-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, "{ hỏng").unwrap();

        assert!(apply(&path, &provider()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ hỏng");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
