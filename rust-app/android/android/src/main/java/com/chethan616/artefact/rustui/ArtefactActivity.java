package com.chethan616.artefact.rustui;

import android.animation.ObjectAnimator;
import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.system.Os;
import android.view.Choreographer;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.AnimationUtils;
import android.view.animation.Interpolator;

import androidx.core.splashscreen.SplashScreen;
import androidx.core.splashscreen.SplashScreenViewProvider;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;

import dev.rustglass.GlassActivity;

/**
 * Artefact on rust-glass. Everything happens in GlassActivity and the native
 * library; this adds what the native side needs to know when it starts: whether
 * the system is in dark mode (what the app's "System" theme follows).
 */
public class ArtefactActivity extends GlassActivity {
    /** The share sheet, the gallery, the camera and the photo picker (see HostBridge). */
    private final HostBridge host = new HostBridge(this);

    private final Handler main = new Handler(Looper.getMainLooper());
    /** Rust's first frame is on the display: the splash may go. */
    private boolean ready;
    /** The sky, over the surface until the first frame (it is black before it has one). */
    private View sky;
    private boolean splashLeaving;
    /** Where the mark of the desk's header is, from the top left, in dp: the splash's mark flies there. */
    private static final float MARK_X_DP = 50f;
    private static final float MARK_Y_DP = 34f;
    private static final float MARK_SIZE_DP = 44f;
    /** The handover, in milliseconds. */
    private static final long HANDOVER_MS = 360;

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
        // The system's splash stays until Rust's first frame is on the display (the surface is
        // black until then), and hands over to the desk with the mark flying to its place.
        SplashScreen splash = SplashScreen.installSplashScreen(this);
        splash.setKeepOnScreenCondition(() -> !ready);
        splash.setOnExitAnimationListener(this::leaveSplash);
        super.onCreate(savedInstanceState);
        sky = new View(this);
        sky.setBackgroundColor(getColor(R.color.window_background));
        addContentView(sky, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        host.setFirstFrameListener(this::firstFrame);
        // Never hold the splash for ever, if the library cannot start.
        main.postDelayed(() -> setReady(), 4000);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        // A launcher shortcut tapped while the app runs (at the start the library reads it itself).
        host.go(intent.getStringExtra(HostBridge.EXTRA_GO));
    }

    /** Rust drew its first frame; a refresh or two later it is on the display. */
    private void firstFrame() {
        Choreographer c = Choreographer.getInstance();
        c.postFrameCallback(t -> c.postFrameCallback(t2 -> setReady()));
    }

    private void setReady() {
        if (ready) {
            return;
        }
        ready = true;
        // Without a splash to leave (it is not shown for every start), the sky fades by itself.
        main.postDelayed(() -> {
            if (!splashLeaving) {
                revealSky(200);
            }
        }, 250);
    }

    private void revealSky(long ms) {
        View s = sky;
        if (s == null) {
            return;
        }
        sky = null;
        if (ms <= 0) {
            ((ViewGroup) s.getParent()).removeView(s);
            return;
        }
        s.animate().alpha(0f).setDuration(ms).withEndAction(() -> {
            if (s.getParent() != null) {
                ((ViewGroup) s.getParent()).removeView(s);
            }
        }).start();
    }

    /**
     * The splash's mark leaves for the logo's place at the top left, small and fading, while the sky
     * fades off the desk. Short and calm; with Reduce Motion it only fades.
     */
    private void leaveSplash(SplashScreenViewProvider splash) {
        splashLeaving = true;
        // The splash is opaque over the sky: the sky can go at once.
        revealSky(0);
        View view = splash.getView();
        View icon = splash.getIconView();
        boolean still = reduceMotion();
        long ms = still ? 200 : HANDOVER_MS;
        Interpolator curve = AnimationUtils.loadInterpolator(this, R.interpolator.ui_curve);
        float density = getResources().getDisplayMetrics().density;
        if (icon != null && !still && icon.getWidth() > 0) {
            WindowInsetsCompat insets = ViewCompat.getRootWindowInsets(getWindow().getDecorView());
            float top = insets != null ? insets.getInsets(WindowInsetsCompat.Type.statusBars()).top : 24 * density;
            int[] at = new int[2];
            icon.getLocationOnScreen(at);
            float dx = MARK_X_DP * density - (at[0] + icon.getWidth() / 2f);
            float dy = top + MARK_Y_DP * density - (at[1] + icon.getHeight() / 2f);
            // The visible disc is two thirds of the icon's box.
            float scale = MARK_SIZE_DP * density / (icon.getWidth() * 0.667f);
            icon.animate().translationX(dx).translationY(dy).scaleX(scale).scaleY(scale)
                    .setDuration(ms).setInterpolator(curve).start();
            ObjectAnimator fade = ObjectAnimator.ofFloat(icon, View.ALPHA, 1f, 0f);
            fade.setStartDelay(ms * 35 / 100);
            fade.setDuration(ms * 65 / 100);
            fade.setInterpolator(curve);
            fade.start();
        }
        view.animate().alpha(0f).setDuration(ms).setInterpolator(curve).withEndAction(splash::remove).start();
    }

    /** Reduce Motion in Settings, or no animations in the system's developer options. */
    private boolean reduceMotion() {
        try {
            if (Settings.Global.getFloat(getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) {
                return true;
            }
            // prefs.txt: glass_more=legacy,tint,adaptive,reduce_transparency,reduce_motion,contrast
            try (BufferedReader in = new BufferedReader(new FileReader(new File(getFilesDir(), "prefs.txt")))) {
                for (String line; (line = in.readLine()) != null; ) {
                    if (line.startsWith("glass_more=")) {
                        String[] v = line.substring("glass_more=".length()).split(",");
                        return v.length > 4 && v[4].trim().equals("1");
                    }
                }
            }
        } catch (Exception ignored) {
            // Motion stays on.
        }
        return false;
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
