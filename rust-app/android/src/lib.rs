//! Artefact as an Android app. The activity (`android/`) loads this library
//! and calls `android_main` on its own thread.

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: rust_glass::android_activity::AndroidApp) {
    if let Err(e) = rust_glass::run(app, artefact_app::options(), artefact_app::ArtefactApp::new()) {
        log::error!("{e}");
    }
}
