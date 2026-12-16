//! Log hoạt động chỉ cho bản dev (build thường qua `tauri dev`).
//! Bản release không ghi file — `log_dev!` chỉ còn `eprintln!`.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::OnceLock;

/// Đường dẫn file log; khởi tạo lười một lần. Lỗi lấy thư mục thì bỏ qua ghi file.
static LOG_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

fn log_path() -> Option<PathBuf> {
    LOG_PATH
        .get_or_init(|| {
            std::env::var("APPDATA").ok().map(|root| {
                PathBuf::from(root)
                    .join("com.apikey.app")
                    .join("apikey-dev.log")
            })
        })
        .clone()
}

/// Giây epoch thành chuỗi UTC `YYYY-MM-DD HH:MM:SS` không cần thư viện ngoài.
fn utc_string(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Công thức civil-from-days (Howard Hinnant) cho lịch Gregorian.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y + 1 } else { y };
    format!("{y:04}-{mth:02}-{d:02} {h:02}:{m:02}:{s:02}")
}

/// Ghi một dòng kèm thời gian vào file log (chạy cả trong `#[cfg]` của macro).
pub(crate) fn append(msg: &str) {
    let Some(path) = log_path() else { return };
    let Ok(_guard) = LOCK.lock() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(f, "[{} UTC] {msg}", utc_string(secs));
    }
}

/// In lỗi ra console và (bản dev) ghi thêm vào file log trong thư mục cấu hình.
macro_rules! log_dev {
    ($($arg:tt)*) => {{
        if cfg!(debug_assertions) {
            $crate::devlog::append(&format!($($arg)*));
        }
        eprintln!($($arg)*);
    }};
}
pub(crate) use log_dev;

/// Có ghi log hoạt động thường kỳ (mỗi vòng kiểm tra số dư, mỗi lần bật/ẩn
/// popup) hay không. Mặc định tắt cho log khỏi phình; bật lại bằng biến môi
/// trường `APIKEY_DEV_LOG=1` khi chạy bản dev.
pub(crate) fn verbose() -> bool {
    static VERBOSE: OnceLock<bool> = OnceLock::new();
    *VERBOSE.get_or_init(|| std::env::var_os("APIKEY_DEV_LOG").is_some())
}

/// Log hoạt động thường kỳ: chỉ ghi khi bật log chi tiết, và chỉ ở bản dev.
macro_rules! log_trace {
    ($($arg:tt)*) => {{
        if cfg!(debug_assertions) && $crate::devlog::verbose() {
            $crate::devlog::append(&format!($($arg)*));
        }
    }};
}
pub(crate) use log_trace;
