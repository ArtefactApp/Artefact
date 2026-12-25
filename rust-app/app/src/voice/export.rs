//! Leaving the app and the storage guard for voice recordings.
//!
//! - [`free_bytes`] / [`enough_storage`]: Kotlin refuses to record under 60 MB free.
//! - [`save_m4a`]: a recording to Downloads as `.m4a`. Kotlin encodes the WAV with
//!   MediaCodec (`AudioExport.kt`). Android: asks the host (`wav_to_m4a`, ANDROID
//!   AGENT: encode `path` to AAC in an MP4 container with MediaCodec + MediaMuxer, save it to
//!   Downloads as `name` and toast on failure). Elsewhere there is no AAC encoder in the
//!   tree, so the WAV itself goes to Downloads, named `.wav`, and the toast says so.
//! - [`open_app_settings`]: the app's page in the system settings (host call `app_settings`,
//!   ANDROID AGENT: ACTION_APPLICATION_DETAILS_SETTINGS).

use std::path::Path;

use rust_glass::context::HostCommand;
use rust_glass::prelude::*;

/// Free storage needed to start a voice comment (Kotlin: 60 MB).
pub const MIN_FREE: u64 = 60 * 1024 * 1024;

/// Bytes free for this app where `dir` is (or would be), None when unknown.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    // The folder may not exist yet: ask about the nearest one that does.
    let mut at = dir;
    while !at.exists() {
        at = at.parent()?;
    }
    imp::free(at)
}

/// Whether a recording may start. An unknown amount counts as enough.
pub fn enough_storage(dir: &Path) -> bool {
    free_bytes(dir).is_none_or(|f| f >= MIN_FREE)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod imp {
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn statvfs(path: *const std::ffi::c_char, buf: *mut u8) -> i32;
    }
    pub fn free(at: &std::path::Path) -> Option<u64> {
        let mut path = at.as_os_str().as_bytes().to_vec();
        path.push(0);
        // `struct statvfs` begins with unsigned long f_bsize, f_frsize, f_blocks, f_bfree, f_bavail.
        let mut buf = [0usize; 64];
        let ok = unsafe { statvfs(path.as_ptr().cast(), buf.as_mut_ptr().cast()) } == 0;
        ok.then(|| (buf[1] as u64).saturating_mul(buf[4] as u64))
    }
}

#[cfg(windows)]
mod imp {
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }
    pub fn free(at: &std::path::Path) -> Option<u64> {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = at.as_os_str().encode_wide().chain(Some(0)).collect();
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) } != 0;
        ok.then_some(avail)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
mod imp {
    pub fn free(_: &std::path::Path) -> Option<u64> {
        None
    }
}

/// The recording at `wav` to Downloads, named `title`.
pub fn save_m4a(ctx: &mut Context, data_dir: Option<&Path>, wav: &Path, title: &str) {
    if !wav.exists() {
        ctx.toast(Some(Icon::Warning), "No recording to export");
        return;
    }
    let title = title.trim();
    let title = if title.is_empty() { "Voice note" } else { title };
    if crate::host::ANDROID {
        let mut url = format!("{}wav_to_m4a?path=", crate::host::PREFIX);
        url.push_str(&escape(&wav.to_string_lossy()));
        url.push_str("&name=");
        url.push_str(&escape(&format!("{title}.m4a")));
        ctx.host_commands.push(HostCommand::OpenUrl(url));
        ctx.toast(Some(Icon::Download), format!("Saved {title}.m4a in Downloads"));
    } else {
        crate::host::hand_file(ctx, data_dir, wav, &format!("{title}.wav"), crate::host::Hand::Downloads);
    }
}

/// Opens the app's page in the system settings (for a refused microphone).
pub fn open_app_settings(ctx: &mut Context) {
    ctx.host_commands.push(HostCommand::OpenUrl(format!("{}app_settings", crate::host::PREFIX)));
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_space_is_known_here() {
        let f = free_bytes(&std::env::temp_dir());
        assert!(f.is_none_or(|f| f > 0));
        assert!(free_bytes(&std::env::temp_dir().join("no").join("such")).is_some() || cfg!(not(any(windows, target_os = "linux"))));
    }
}
