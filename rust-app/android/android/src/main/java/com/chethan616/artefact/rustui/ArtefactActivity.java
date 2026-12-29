package com.chethan616.artefact.rustui;

import android.animation.ObjectAnimator;
import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.os.SystemClock;
import android.util.Log;
import android.provider.Settings;
import android.system.Os;
import android.view.Choreographer;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.Interpolator;
import android.view.animation.PathInterpolator;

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

    private static native boolean nativeShortcut(int character, boolean ctrl, boolean shift, boolean down);

    private static native boolean nativeCanPaste();
    private static native void nativePaste(String text);

    // winit on Android sends the logical key without a ModifiersChanged event.
    // Keep each chord together, including when Ctrl is released before the next frame.
    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        if (ready && !event.isAltPressed() && !event.isMetaPressed()) {
            int key = event.getKeyCode();
            boolean shift = event.isShiftPressed();
            boolean ctrl = event.isCtrlPressed();
            int ch = 0;
            if ((key == KeyEvent.KEYCODE_PASTE || (ctrl && key == KeyEvent.KEYCODE_V)) && nativeCanPaste()) {
                if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
                    String text = glassPaste();
                    if (text != null) nativePaste(text);
                }
                return true;
            }
            if (key == KeyEvent.KEYCODE_COPY || key == KeyEvent.KEYCODE_CUT) {
                ch = key == KeyEvent.KEYCODE_COPY ? 'c' : 'x';
                ctrl = true;
            } else if (key == KeyEvent.KEYCODE_F3 || (shift && key == KeyEvent.KEYCODE_ENTER)) {
                ch = '\n';
            } else if (shift && key == KeyEvent.KEYCODE_SPACE) {
                ch = ' ';
            } else if (ctrl) {
                ch = event.getUnicodeChar(0);
            }
            if (ch > 0 && nativeShortcut(ch, ctrl, shift,
                    event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0)) {
                return true;
            }
        }
        return super.dispatchKeyEvent(event);
    }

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
    private static final long HANDOVER_MS = 380;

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
    protected void onStart() {
        super.onStart();
        host.settings.onStart();
    }

    @Override
    protected void onStop() {
        host.settings.onStop();
        super.onStop();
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
        // A file shared to Artefact or opened with it: copied in, and handed to the library with the
        // start's other extras (read in super.onCreate).
        host.docs.prepareStart(getIntent());
        // The system's splash stays until Rust's first frame is on the display (the surface is
        // black until then), and hands over to the desk with the mark flying to its place.
        if (!floating()) {
            SplashScreen splash = SplashScreen.installSplashScreen(this);
            splash.setKeepOnScreenCondition(() -> !ready);
            splash.setOnExitAnimationListener(this::leaveSplash);
        }
        super.onCreate(savedInstanceState);
        if (!floating()) {
            sky = new View(this);
            sky.setBackgroundColor(getColor(R.color.window_background));
            // On the decor itself: setContentView (the activity's own) must not take it away.
            ((ViewGroup) getWindow().getDecorView()).addView(sky, new ViewGroup.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        }
        mark("created");
        host.setFirstFrameListener(this::firstFrame);
        // Recently Deleted is emptied of what is past its 30 days once a day, also while the app is closed.
        TrashCleanup.schedule(this);
        // Never hold the splash for ever, if the library cannot start.
        main.postDelayed(() -> setReady(), 8000);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        // A launcher shortcut or a widget tapped while the app runs (at the start the library reads it itself).
        host.go(intent.getStringExtra(HostBridge.EXTRA_GO));
        // A file shared or opened with Artefact, or Quick Preview's Open, while the app runs.
        host.docs.newIntent(intent);
    }

    /** Rust drew its first frame; a refresh or two later it is on the display. */
    private void firstFrame() {
        mark("first frame told");
        Choreographer c = Choreographer.getInstance();
        c.postFrameCallback(t -> c.postFrameCallback(t2 -> setReady()));
    }

    /** A translucent window over another app (Quick to-do): no splash, no sky. */
    protected boolean floating() {
        return false;
    }

    private void setReady() {
        if (ready) {
            return;
        }
        ready = true;
        mark("splash released");
        // Without a splash to leave (it is not shown for every start), the sky fades by itself.
        main.postDelayed(() -> {
            if (!splashLeaving) {
                revealSky(200);
            }
        }, 250);
    }

    /** The start's log: milliseconds since the process began. */
    private static void mark(String what) {
        Log.i("ArtefactStart", what + " at " + (SystemClock.uptimeMillis() - Process.getStartUptimeMillis()) + " ms");
    }

    private void revealSky(long ms) {
        View s = sky;
        if (s == null) {
            return;
        }
        sky = null;
        if (ms <= 0 || s.getParent() == null) {
            if (s.getParent() != null) {
                ((ViewGroup) s.getParent()).removeView(s);
            }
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
        mark("splash leaving");
        // The splash is opaque over the sky: the sky can go at once.
        revealSky(0);
        View view = splash.getView();
        View icon = splash.getIconView();
        boolean still = reduceMotion();
        long ms = still ? 200 : HANDOVER_MS;
        // The mark's flight: a standard ease (the sheet curve is too front-loaded to be seen at this size).
        Interpolator curve = new PathInterpolator(0.4f, 0f, 0.2f, 1f);
        Interpolator soft = new PathInterpolator(0.3f, 0f, 0.4f, 1f);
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
            fade.setInterpolator(soft);
            fade.start();
        }
        view.animate().alpha(0f).setDuration(ms).setInterpolator(soft).withEndAction(splash::remove).start();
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
    @Override
    protected void attachBaseContext(android.content.Context base) {
        super.attachBaseContext(SettingsBridge.wrap(base));
    }

    /** The phone's language (with the per-app choice on Android 13+), for "System default" and the app's texts. */
    protected final void handOverSystemLanguage() {
        try {
            Os.setenv("ARTEFACT_LOCALE", getResources().getConfiguration().getLocales().get(0).toLanguageTag(), true);
        } catch (Exception ignored) {
            // English.
        }
    }

    protected final void handOverSystemTheme() {
        handOverSystemLanguage();
        int night = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        try {
            Os.setenv("ARTEFACT_SYSTEM_DARK", night == Configuration.UI_MODE_NIGHT_YES ? "1" : "0", true);
        } catch (Exception ignored) {
            // The theme stays light.
        }
    }
}
