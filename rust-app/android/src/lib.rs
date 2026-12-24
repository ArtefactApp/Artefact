//! Artefact as an Android app. The activity (`android/`) loads this library
//! and calls `android_main` on its own thread.

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: rust_glass::android_activity::AndroidApp) {
    // A frame trace for measuring, when the app's files hold `trace-on`
    // (put there with adb on a test device): every frame's times go to
    // `trace.txt` beside it. The app's own files, or its files on shared
    // storage, which adb can write to on a phone that is not rooted.
    let dirs = [app.internal_data_path(), app.external_data_path()];
    let mut artefact = artefact_app::ArtefactApp::new();
    // The engine on the app's own files (files/Documents, and its folder on
    // shared storage); the mock when the app has no files folder.
    if let Some(internal) = app.internal_data_path() {
        let external = app.external_data_path();
        let dirs = artefact_app::backend::AppDirs::android(&internal, external.as_deref());
        artefact.use_backend(artefact_app::backend::start(&dirs, false));
    }
    if let Some(dir) = dirs.into_iter().flatten().find(|d| d.join("trace-on").exists()) {
        // Safe: nothing else runs yet.
        unsafe { std::env::set_var("RUST_GLASS_TRACE", dir.join("trace.txt")) };
        // `crowd` in the file fills the desk with many cards, to measure it.
        let words = std::fs::read_to_string(dir.join("trace-on")).unwrap_or_default();
        if words.contains("crowd") {
            artefact_app::perf::crowd(&mut artefact.data, 48);
        }
    }
    if let Err(e) = rust_glass::run(app, artefact_app::options(), artefact) {
        log::error!("{e}");
    }
}
