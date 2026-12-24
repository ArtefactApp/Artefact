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
    /** The share sheet, the gallery, the camera and the photo picker (see HostBridge). */
    private final HostBridge host = new HostBridge(this);

    /**
     * The library's open-link channel is also how the Rust app asks for the
     * platform's features: addresses that start with {@code https://artefact.app/host/}.
     */
    @Override
    public String glassOpenUrl(String url) {
        if (url != null && url.startsWith(HostBridge.PREFIX)) {
            host.command(url);
            return null;
        }
        return super.glassOpenUrl(url);
    }

    @Override
    protected void onPause() {
        host.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        host.onDestroy();
        super.onDestroy();
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        host.onPermissionResult(requestCode, grantResults);
    }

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
