//! Mã hoá API key khi lưu xuống đĩa.
//!
//! Trên Windows dùng DPAPI (CryptProtectData) — chỉ tài khoản Windows hiện tại
//! giải mã được, nên copy file providers.json sang máy khác cũng vô dụng.
//! Nơi khác (chỉ để build dev trên Linux/macOS) giữ nguyên chuỗi.

use base64::Engine;

const PREFIX: &str = "dpapi:";

pub fn encrypt(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        match dpapi::protect(plain.as_bytes()) {
            Ok(blob) => format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(blob)),
            // Không mã hoá được thì thà mất key còn hơn ghi plaintext xuống đĩa.
            Err(_) => String::new(),
        }
    }
    #[cfg(not(windows))]
    {
        plain.to_string()
    }
}

pub fn decrypt(stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    let Some(rest) = stored.strip_prefix(PREFIX) else {
        // Dữ liệu cũ / nhập tay: coi như plaintext.
        return stored.to_string();
    };
    #[cfg(windows)]
    {
        let Ok(blob) = base64::engine::general_purpose::STANDARD.decode(rest) else {
            return String::new();
        };
        match dpapi::unprotect(&blob) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
            Err(_) => String::new(),
        }
    }
    #[cfg(not(windows))]
    {
        rest.to_string()
    }
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        unsafe {
            let input = DataBlob {
                cb_data: data.len() as u32,
                pb_data: data.as_ptr() as *mut u8,
            };
            let mut out = DataBlob {
                cb_data: 0,
                pb_data: std::ptr::null_mut(),
            };
            let ok = CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            );
            if ok == 0 {
                return Err(format!(
                    "CryptProtectData lỗi: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let bytes = std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec();
            LocalFree(out.pb_data as *mut c_void);
            Ok(bytes)
        }
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        unsafe {
            let input = DataBlob {
                cb_data: data.len() as u32,
                pb_data: data.as_ptr() as *mut u8,
            };
            let mut out = DataBlob {
                cb_data: 0,
                pb_data: std::ptr::null_mut(),
            };
            let ok = CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            );
            if ok == 0 {
                return Err(format!(
                    "CryptUnprotectData lỗi: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let bytes = std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec();
            LocalFree(out.pb_data as *mut c_void);
            Ok(bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plaintext_van_doc_duoc() {
        assert_eq!(decrypt("sk-abc"), "sk-abc");
        assert_eq!(decrypt(""), "");
    }

    #[test]
    fn chuoi_rong_khong_bi_ma_hoa() {
        assert_eq!(encrypt(""), "");
    }

    #[cfg(windows)]
    #[test]
    fn ma_hoa_roi_giai_ma_lai_duoc() {
        let enc = encrypt("sk-test-123456");
        assert!(enc.starts_with(PREFIX), "phải là blob DPAPI: {enc}");
        assert_eq!(decrypt(&enc), "sk-test-123456");
    }
}
