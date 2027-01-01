//! The thought of the day in the phone's language: the Kotlin app's quotes and reflections
//! per language (`thoughts_i18n`), chosen by the system language, English when the language
//! has none. Settings can set its own language with [`set_language`].

use std::sync::{Mutex, OnceLock};

use crate::thoughts_i18n::TABLES;

static CHOSEN: Mutex<Option<String>> = Mutex::new(None);

/// The language the person picked in Settings (a tag such as `de` or `pt-BR`); None follows the system.
pub fn set_language(tag: Option<&str>) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = tag.map(str::to_string);
}

/// The system language as a tag (`de-DE`), empty when unknown.
pub fn system_language() -> &'static str {
    static SYSTEM: OnceLock<String> = OnceLock::new();
    SYSTEM.get_or_init(detect)
}

#[cfg(target_os = "android")]
fn detect() -> String {
    unsafe extern "C" {
        fn __system_property_get(name: *const std::ffi::c_char, value: *mut std::ffi::c_char) -> i32;
    }
    for name in [c"persist.sys.locale", c"ro.product.locale"] {
        let mut buf = [0 as std::ffi::c_char; 92];
        let n = unsafe { __system_property_get(name.as_ptr(), buf.as_mut_ptr()) };
        if n > 0 {
            let bytes: Vec<u8> = buf[..n as usize].iter().map(|&c| c as u8).collect();
            return String::from_utf8_lossy(&bytes).into_owned();
        }
    }
    String::new()
}

#[cfg(windows)]
fn detect() -> String {
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { String::new() }
}

#[cfg(not(any(target_os = "android", windows)))]
fn detect() -> String {
    for var in ["LC_ALL", "LANGUAGE", "LANG"] {
        if let Ok(v) = std::env::var(var)
            && !v.is_empty()
            && v != "C"
            && v != "POSIX"
        {
            return v.split([':', '.', '@']).next().unwrap_or("").to_string();
        }
    }
    String::new()
}

/// The table for a tag: the exact tag (`pt-BR`), else its language (`pt`).
fn table(tag: &str) -> Option<&'static (&'static str, [&'static str; 30], [&'static str; 30])> {
    let tag = tag.replace('_', "-");
    let exact = TABLES.iter().find(|t| t.0.eq_ignore_ascii_case(&tag));
    exact.or_else(|| {
        let primary = tag.split('-').next().unwrap_or("");
        TABLES.iter().find(|t| t.0.eq_ignore_ascii_case(primary))
    })
}

/// The quote and reflection of thought `i` (0 to 29) in the language in use, None for English.
pub fn localized(i: usize) -> Option<(&'static str, &'static str)> {
    let chosen = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // Tests read the English text whatever the machine speaks.
    if cfg!(test) && chosen.is_none() {
        return None;
    }
    let tag = chosen.as_deref().unwrap_or_else(|| system_language());
    let t = table(tag)?;
    Some((t.1[i % 30], t.2[i % 30]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_find_their_table() {
        assert_eq!(table("de-DE").map(|t| t.0), Some("de"));
        assert_eq!(table("pt_BR").map(|t| t.0), Some("pt-BR"));
        assert_eq!(table("pt-PT").map(|t| t.0), Some("pt"));
        assert!(table("en-US").is_none());
        assert!(table("").is_none());
    }

    #[test]
    fn every_language_has_all_thirty() {
        for t in TABLES {
            assert!(t.1.iter().chain(t.2.iter()).all(|s| !s.trim().is_empty()), "{}", t.0);
        }
    }
}
