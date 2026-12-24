package com.chethan616.artefact.rustui;

import android.content.res.Configuration;
import android.os.Bundle;
import android.system.Os;

import dev.rustglass.GlassActivity;

/**
 * Artefact on rust-glass. Everything happens in GlassActivity and the native
 * library; this adds what the native side needs to know when it starts: whether
 * the system is in dark mode (what the app's "System" theme follows).
 */
public class ArtefactActivity extends GlassActivity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        handOverSystemTheme();
        super.onCreate(savedInstanceState);
    }

    /** Sets {@code ARTEFACT_SYSTEM_DARK} for the library, which reads it on its own thread. */
    protected final void handOverSystemTheme() {
        int night = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        try {
            Os.setenv("ARTEFACT_SYSTEM_DARK", night == Configuration.UI_MODE_NIGHT_YES ? "1" : "0", true);
        } catch (Exception ignored) {
            // The theme stays light.
        }
    }
}
