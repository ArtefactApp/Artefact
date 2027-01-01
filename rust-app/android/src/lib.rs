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
    log::info!("artefact: android_main at {} ms", artefact_app::startup_ms());
    // What started this activity: a file to preview or to open, and the
    // system's theme, handed over by the activity in environment variables
    // (and taken out of the environment again: the next activity sets its own).
    const HANDED: [&str; 6] = [
        "ARTEFACT_PREVIEW",
        "ARTEFACT_PREVIEW_NAME",
        "RUST_GLASS_ARTEFACT_OPEN",
        "RUST_GLASS_ARTEFACT_OPEN_NAME",
        "ARTEFACT_SYSTEM_DARK",
        "RUST_GLASS_ARTEFACT_GO",
    ];
    // A widget's tap (a note, a list, Files on a tab) is not one of the launcher's: it goes in the
    // first frames, as a running app's would.
    if let Ok(go) = std::env::var("RUST_GLASS_ARTEFACT_GO")
        && artefact_app::widgets::Tap::parse(&go).is_some()
    {
        artefact_app::host::push_go(go);
    }
    let launch = artefact_app::launch::Launch::from_env(app.internal_data_path(), |k| std::env::var(k).ok());
    for k in HANDED {
        // Safe: nothing else of this activity runs yet.
        unsafe { std::env::remove_var(k) };
    }
    let mut artefact = artefact_app::ArtefactApp::launched(launch);
    // The engine on the app's own files (files/Documents, and its folder on
    // shared storage); the mock when the app has no files folder. Its scan of
    // the folders starts now, on its own thread, while the window comes up;
    // the first frame takes the result.
    if let Some(internal) = app.internal_data_path() {
        let external = app.external_data_path();
        artefact_app::voice::set_dir(internal.join("voice"));
        let app_fonts = internal.join("fonts");
        let _ = std::fs::create_dir_all(&app_fonts);
        artefact_app::backend::allow_font_dirs(vec![
            "/system/fonts".into(),
            "/product/fonts".into(),
            "/system_ext/fonts".into(),
            "/vendor/fonts".into(),
            "/data/fonts".into(),
            app_fonts.to_string_lossy().into_owned(),
        ]);
        artefact_app::host::set_phone_fonts(bridge::phone_fonts_for);
        let dirs = artefact_app::backend::AppDirs::android(&internal, external.as_deref());
        artefact.use_backend_early(artefact_app::backend::start_early(&dirs, false));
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
    use jni::objects::{Global, JByteArray, JByteBuffer, JClass, JObjectArray};
    use jni::sys::{jboolean, jint};
    use std::sync::OnceLock;

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_ArtefactActivity_nativeShortcut(
        _env: EnvUnowned<'_>,
        _class: JClass<'_>,
        character: jint,
        ctrl: jboolean,
        shift: jboolean,
        down: jboolean,
    ) -> jboolean {
        host::shortcut(character, ctrl, shift, down)
    }

    struct PhoneFontsRef {
        vm: jni::JavaVM,
        class: Global<JClass<'static>>,
    }

    static PHONE_FONTS: OnceLock<PhoneFontsRef> = OnceLock::new();

    /// Saves a global reference to `PhoneFonts` so engine worker threads can resolve
    /// the phone's own fonts for scripts beyond the bundled faces.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_HostBridge_nativePhoneFonts<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        phone_fonts: JClass<'l>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            if PHONE_FONTS.get().is_none() {
                let vm = env.get_java_vm()?;
                let class = env.new_global_ref(phone_fonts)?;
                let _ = PHONE_FONTS.set(PhoneFontsRef { vm, class });
            }
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// Calls `PhoneFonts.forText(text)` on Android; returns `(path, ttc_index)` pairs.
    pub fn phone_fonts_for(text: &str) -> Vec<(String, u32)> {
        let Some(r) = PHONE_FONTS.get() else {
            return Vec::new();
        };
        r.vm.attach_current_thread(|env| -> jni::errors::Result<Vec<(String, u32)>> {
            let input = env.new_string(text)?;
            let arr = env
                .call_static_method(
                    &r.class,
                    jni::jni_str!("forText"),
                    jni::jni_sig!("(Ljava/lang/String;)[Ljava/lang/String;"),
                    &[jni::objects::JValue::Object(&input)],
                )?
                .l()?;
            let arr = JObjectArray::<JString>::cast_local(env, arr)?;
            let len = arr.len(env)?;
            let mut out = Vec::with_capacity(len);
            for i in 0..len {
                let item = arr.get_element(env, i)?;
                let s = item.try_to_string(env).unwrap_or_default();
                if let Some((path, idx)) = s.rsplit_once('\t')
                    && !path.is_empty()
                {
                    out.push((path.to_string(), idx.parse::<u32>().unwrap_or(0)));
                }
            }
            Ok(out)
        })
        .unwrap_or_default()
    }

    /// A launcher shortcut tapped while the app runs: `todo`, `files` or `doc:<id>`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_HostBridge_nativeGo<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        go: jni::objects::JString<'l>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            host::push_go(go.try_to_string(env).unwrap_or_default());
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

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

    /// A colour preview frame of the scan camera. True while it is still wanted.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_HostBridge_nativeColorFrame<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        rgba: JByteArray<'l>,
        w: jint,
        h: jint,
    ) -> jboolean {
        env.with_env(|env| -> jni::errors::Result<jboolean> {
            let rgba = env.convert_byte_array(&rgba)?;
            let ok = w > 0 && h > 0 && rgba.len() == (w as usize) * (h as usize) * 4;
            Ok(ok && host::push_color_frame(w as usize, h as usize, rgba))
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// A scan preview frame as the camera's YUV planes (direct buffers, read
    /// in place while Java holds the image open): converted to upright RGBA
    /// here in one pass, with no copy in Java or through JNI. 1 taken, 0 no
    /// longer wanted, -1 the planes could not be read (Java converts it).
    #[unsafe(no_mangle)]
    #[allow(clippy::too_many_arguments)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_HostBridge_nativeColorPlanes<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        y: JByteBuffer<'l>,
        y_row: jint,
        u: JByteBuffer<'l>,
        v: JByteBuffer<'l>,
        c_row: jint,
        c_pixel: jint,
        w: jint,
        h: jint,
        turn: jint,
    ) -> jint {
        env.with_env(|env| -> jni::errors::Result<jint> {
            if !host::camera_wanted() {
                return Ok(0);
            }
            if [y_row, c_row, c_pixel, w, h, turn].iter().any(|v| *v < 0) {
                return Ok(-1);
            }
            // Safe: the buffers are the image's planes, which Java keeps open until this call returns.
            let (Some(y), Some(u), Some(v)) = (unsafe { plane(env, &y) }, unsafe { plane(env, &u) }, unsafe { plane(env, &v) })
            else {
                return Ok(-1);
            };
            let planes = host::YuvPlanes {
                y,
                y_row: y_row as usize,
                u,
                v,
                c_row: c_row as usize,
                c_pixel: c_pixel as usize,
                w: w as usize,
                h: h as usize,
            };
            Ok(match host::push_yuv_frame(&planes, turn as u32) {
                Some(true) => 1,
                Some(false) => 0,
                None => -1,
            })
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// The memory of a direct byte buffer, read in place.
    ///
    /// # Safety
    /// The slice must not be used after the buffer's memory is let go (for a
    /// camera plane: after the JNI call it came with returns).
    unsafe fn plane<'a>(env: &jni::Env<'_>, b: &JByteBuffer<'_>) -> Option<&'a [u8]> {
        let at = env.get_direct_buffer_address(b).ok()?;
        let len = env.get_direct_buffer_capacity(b).ok()?;
        // Safe: the caller keeps the buffer's memory alive while the slice is used.
        (!at.is_null() && len > 0).then(|| unsafe { std::slice::from_raw_parts(at as *const u8, len) })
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

    // ----- documents (DocBridge.java) -----

    /// Files that came in: `purpose` `open` or `id`, `lines` one `path<TAB>name` per line.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_DocBridge_nativeFiles<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        purpose: jni::objects::JString<'l>,
        lines: jni::objects::JString<'l>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            let purpose = purpose.try_to_string(env).unwrap_or_default();
            let lines = lines.try_to_string(env).unwrap_or_default();
            host::push_files(&purpose, &lines);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// A button of read aloud's notification.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativeMedia<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        action: jni::objects::JString<'l>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            host::push_media(&action.try_to_string(env).unwrap_or_default());
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    // ----- voice (VoiceBridge.java) -----

    use artefact_app::voice::bridge;
    use artefact_app::voice::VoiceInfo;
    use jni::objects::{JShortArray, JString};
    use jni::sys::{jboolean as jbool, jlong};

    /// The speech engine is up (`ok`) or not; `voices` is one `id<TAB>name<TAB>tag` per line.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativeTts<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        ok: jbool,
        voices: JString<'l>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            let text = voices.try_to_string(env).unwrap_or_default();
            let list = text
                .lines()
                .filter_map(|l| {
                    let mut p = l.split('\t');
                    Some(VoiceInfo { id: p.next()?.into(), name: p.next()?.into(), lang: p.next()?.into() })
                })
                .collect();
            bridge::on_tts(ok, list);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// What the engine said about utterance `id`: kind 0 started, 1 a word (`start`..`end`, UTF-16), 2 done, 3 failed.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativeSpeech<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        id: jlong,
        kind: jint,
        start: jint,
        end: jint,
    ) {
        env.with_env(|_| -> jni::errors::Result<()> {
            let said = match kind {
                0 => bridge::Said::Started,
                1 => bridge::Said::Range(start.max(0) as usize, end.max(0) as usize),
                2 => bridge::Said::Done,
                _ => bridge::Said::Error,
            };
            bridge::on_speech(id as u64, said);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// 16 kHz mono samples from the microphone.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativeSamples<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        samples: JShortArray<'l>,
        n: jint,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            let n = n.max(0) as usize;
            let mut buf = vec![0i16; n];
            samples.get_region(env, 0, &mut buf)?;
            bridge::on_samples(&buf);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// The microphone: 1 recording, -1 it cannot (no permission, no device).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativeRec<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        status: jint,
    ) {
        env.with_env(|_| -> jni::errors::Result<()> {
            bridge::on_rec(status);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// The player opened the file (`duration` ms) or could not (negative).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativePlayOpen<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        duration: jint,
    ) {
        env.with_env(|_| -> jni::errors::Result<()> {
            bridge::on_play_open(duration);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// Where the player is.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_chethan616_artefact_rustui_VoiceBridge_nativePlayState<'l>(
        mut env: EnvUnowned<'l>,
        _class: JClass<'l>,
        ms: jint,
        playing: jboolean,
    ) {
        env.with_env(|_| -> jni::errors::Result<()> {
            bridge::on_play_state(ms, playing);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }
}
