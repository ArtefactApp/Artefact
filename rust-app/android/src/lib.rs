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
    // What started this activity: a file to preview or to open, and the
    // system's theme, handed over by the activity in environment variables
    // (and taken out of the environment again: the next activity sets its own).
    const HANDED: [&str; 5] = [
        "ARTEFACT_PREVIEW",
        "ARTEFACT_PREVIEW_NAME",
        "RUST_GLASS_ARTEFACT_OPEN",
        "RUST_GLASS_ARTEFACT_OPEN_NAME",
        "ARTEFACT_SYSTEM_DARK",
    ];
    let launch = artefact_app::launch::Launch::from_env(app.internal_data_path(), |k| std::env::var(k).ok());
    for k in HANDED {
        // Safe: nothing else of this activity runs yet.
        unsafe { std::env::remove_var(k) };
    }
    let mut artefact = artefact_app::ArtefactApp::launched(launch);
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

/// What the activity's `HostBridge` hands over: camera frames and the photo
/// picker's answer (see `artefact_app::host`).
#[cfg(target_os = "android")]
mod bridge {
    use artefact_app::host;
    use jni::EnvUnowned;
    use jni::errors::ThrowRuntimeExAndDefault;
    use jni::objects::{JByteArray, JClass};
    use jni::sys::{jboolean, jint};

    /// A greyscale camera frame. True while the scanner still wants the camera.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_HostBridge_nativeFrame<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        luma: JByteArray<'l>,
        w: jint,
        h: jint,
    ) -> jboolean {
        env.with_env(|env| -> jni::errors::Result<jboolean> {
            let luma = env.convert_byte_array(&luma)?;
            let ok = w > 0 && h > 0 && luma.len() >= (w as usize) * (h as usize);
            Ok(ok && host::push_frame(w as usize, h as usize, luma))
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// The photo picker's answer: 1 an image, 0 cancelled, -1 failed.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_HostBridge_nativePicked<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        status: jint,
        rgba: JByteArray<'l>,
        w: jint,
        h: jint,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            let picked = if status == 1 {
                let rgba = env.convert_byte_array(&rgba)?;
                host::Picked::Image { w: w.max(0) as usize, h: h.max(0) as usize, rgba }
            } else if status == 0 {
                host::Picked::Cancelled
            } else {
                host::Picked::Failed
            };
            host::push_picked(picked);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }
}
