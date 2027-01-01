package com.chethan616.artefact.rustui;

import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.os.SystemClock;
import android.util.Log;
import android.system.Os;
import android.view.Choreographer;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;

import android.graphics.Bitmap;
import android.os.Build;
import android.view.PixelCopy;
import android.view.SurfaceView;
import android.widget.ImageView;
import androidx.core.splashscreen.SplashScreen;
import androidx.core.splashscreen.SplashScreenViewProvider;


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

    // winit on Android sends the logical key without a ModifiersChanged event.
    // Keep each chord together, including when Ctrl is released before the next frame.
    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        if (ready && !event.isAltPressed() && !event.isMetaPressed()) {
            int key = event.getKeyCode();
            boolean shift = event.isShiftPressed();
            boolean ctrl = event.isCtrlPressed();
            int ch = 0;
            if (key == KeyEvent.KEYCODE_F3 || (shift && key == KeyEvent.KEYCODE_ENTER)) {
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
    /** The last screen as it was, over the window between coming back and Rust's next frame. */
    private ImageView cover;
    private Bitmap lastScreen;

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
        // Never stays for ever, should no frame be told.
        if (cover != null) {
            main.postDelayed(this::uncover, 1200);
        }
        host.settings.onStart();
    }

    @Override
    protected void onStop() {
        host.settings.onStop();
        // Documents lent by other apps get the changes saved as the app left.
        host.docs.sweepBack();
        super.onStop();
        cover();
    }

    @Override
    protected void onPause() {
        host.onPause();
        takeLastScreen();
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

    /** The app's own way in (AndroidManifest: an activity-alias that isn't exported). */
    static final String INTERNAL_ENTRY = "com.chethan616.artefact.rustui.ArtefactInternal";

    /** Where a launcher shortcut or a widget may send the app (see launch::Go and widgets::Tap). */
    private static final java.util.regex.Pattern PLACES =
            java.util.regex.Pattern.compile("todo|quicktodo|files|files:recent|files:starred|(doc|todo|note):[0-9]{1,10}");

    /**
     * The activity is exported (the launcher, the share sheet), and the library turns every extra that
     * starts with {@code RUST_GLASS_} or {@code WGPU_} into an environment variable: a file to open
     * by its path, where it came from (which a Markdown file is saved back to), a trace file to write.
     * Only the app's own way in ({@link #INTERNAL_ENTRY}, which other apps can't reach) may hand those
     * over; from anyone else they are dropped, except a place to go that is one of the shortcuts' or
     * widgets' own (as safe as tapping them). The files another app shares come in as content
     * addresses and are copied in by DocBridge, as before.
     */
    static void scrub(Intent intent) {
        if (intent == null) {
            return;
        }
        android.content.ComponentName to = intent.getComponent();
        // The two ways in other apps can't reach: the alias, and Open in new window's activity.
        if (to != null && (INTERNAL_ENTRY.equals(to.getClassName()) || WindowActivity.class.getName().equals(to.getClassName()))) {
            return;
        }
        Bundle extras;
        try {
            extras = intent.getExtras();
        } catch (RuntimeException badParcel) {
            // Extras that can't even be read (a malformed parcel): none of them are used.
            intent.replaceExtras((Bundle) null);
            return;
        }
        if (extras == null) {
            return;
        }
        for (String key : new java.util.ArrayList<>(extras.keySet())) {
            if (key.equals(HostBridge.EXTRA_GO)) {
                Object go = extras.get(key);
                if (!(go instanceof String) || !PLACES.matcher((String) go).matches()) {
                    intent.removeExtra(key);
                }
            } else if (key.startsWith("RUST_GLASS_") || key.startsWith("WGPU_") || key.startsWith("ARTEFACT_")) {
                intent.removeExtra(key);
            }
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // Before anything reads the intent (DocBridge, and the library in super.onCreate).
        scrub(getIntent());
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
        if (!floating()) {
            getWindow().getDecorView().setOnDragListener((v, event) -> host.docs.drag(event));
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
        scrub(intent);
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
        c.postFrameCallback(t -> c.postFrameCallback(t2 -> {
            setReady();
            uncover();
        }));
    }

    /** A picture of the surface while it is still there: coming back starts from it, not from black. */
    private void takeLastScreen() {
        if (floating() || !ready || Build.VERSION.SDK_INT < Build.VERSION_CODES.N) {
            return;
        }
        SurfaceView surface = surfaceIn(getWindow().getDecorView());
        if (surface == null || surface.getWidth() <= 0 || surface.getHeight() <= 0) {
            return;
        }
        Bitmap shot = Bitmap.createBitmap(surface.getWidth(), surface.getHeight(), Bitmap.Config.ARGB_8888);
        try {
            PixelCopy.request(surface, shot, result -> {
                if (result == PixelCopy.SUCCESS) {
                    lastScreen = shot;
                    if (cover != null) {
                        cover.setImageBitmap(shot);
                    }
                }
            }, main);
        } catch (IllegalArgumentException gone) {
            Log.w("ArtefactStart", "no surface to copy", gone);
        }
    }

    private static SurfaceView surfaceIn(View v) {
        if (v instanceof SurfaceView) {
            return (SurfaceView) v;
        }
        if (v instanceof ViewGroup) {
            ViewGroup g = (ViewGroup) v;
            for (int i = 0; i < g.getChildCount(); i++) {
                SurfaceView found = surfaceIn(g.getChildAt(i));
                if (found != null) {
                    return found;
                }
            }
        }
        return null;
    }

    private void cover() {
        if (floating() || !ready || cover != null) {
            return;
        }
        cover = new ImageView(this);
        cover.setScaleType(ImageView.ScaleType.FIT_XY);
        cover.setBackgroundColor(getColor(R.color.window_background));
        if (lastScreen != null) {
            cover.setImageBitmap(lastScreen);
        }
        ((ViewGroup) getWindow().getDecorView()).addView(cover, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }

    private void uncover() {
        if (cover == null) {
            return;
        }
        ((ViewGroup) getWindow().getDecorView()).removeView(cover);
        cover = null;
        lastScreen = null;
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

    /** The system's splash is the sky alone, as the app's first frame is: it simply goes. */
    private void leaveSplash(SplashScreenViewProvider splash) {
        splashLeaving = true;
        mark("splash leaving");
        revealSky(0);
        splash.remove();
    }


    /** Sets {@code ARTEFACT_SYSTEM_DARK} for the library, which reads it on its own thread. */
    @Override
    protected void attachBaseContext(android.content.Context base) {
        super.attachBaseContext(SettingsBridge.wrap(base));
    }

    /** The phone's language (with the per-app choice on Android 13+), for "System default" and the app's texts. */
    protected final void handOverSystemLanguage() {
        try {
            Os.setenv("ARTEFACT_XDPI", Float.toString(getResources().getDisplayMetrics().xdpi), true);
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
