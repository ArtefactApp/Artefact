package com.chethan616.artefact.rustui;

import android.app.KeyguardManager;
import android.app.StatusBarManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.drawable.Icon;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Toast;

import androidx.appcompat.app.AppCompatActivity;

/**
 * What Settings asks of the phone: the app lock (biometrics or the screen lock when the app comes
 * back), the Quick Settings to-do tile, the default-apps and voice settings pages, and the
 * "PDFs as separate cards in Recents" choice (kept here for the launcher side).
 */
final class SettingsBridge {
    private static final String TAG = "SettingsBridge";
    /** Back within this long after leaving (a picker, the share sheet), no lock. */
    private static final long GRACE_MS = 30_000;

    private final AppCompatActivity activity;
    private SharedPreferences prefs;
    private boolean unlocked;
    private long leftAt;
    private boolean prompting;
    private View cover;

    SettingsBridge(AppCompatActivity activity) {
        this.activity = activity;
    }

    private SharedPreferences prefs() {
        if (prefs == null) {
            prefs = activity.getSharedPreferences("host", Context.MODE_PRIVATE);
        }
        return prefs;
    }

    void command(String what, String on) {
        switch (what) {
            case "app_lock":
                setLock("1".equals(on));
                break;
            case "app_language":
                setLanguage(on == null ? "" : on);
                break;
            case "pdf_recents_cards":
                prefs().edit().putBoolean("pdf_recents_cards", "1".equals(on)).apply();
                break;
            case "quick_todo_tile":
                addTile();
                break;
            case "preferred_apps":
                activity.runOnUiThread(() -> com.chethan616.clearpdf.preview.PreferredAppsKt.configurePreferredApps(activity));
                break;
            case "voice_settings":
                open(new Intent("com.android.settings.TTS_SETTINGS"), new Intent(Settings.ACTION_SETTINGS));
                break;
            default:
                break;
        }
    }

    /**
     * The app's language (Android 13+: the system's per-app language, which the phone's own dialogs
     * and pickers follow; earlier: kept, and applied to the activity's resources at the next start).
     * Empty: the phone's.
     */
    private void setLanguage(String tag) {
        prefs().edit().putString("app_language", tag).apply();
        if (Build.VERSION.SDK_INT >= 33) {
            android.app.LocaleManager manager = activity.getSystemService(android.app.LocaleManager.class);
            if (manager != null) {
                manager.setApplicationLocales(tag.isEmpty()
                        ? android.os.LocaleList.getEmptyLocaleList()
                        : android.os.LocaleList.forLanguageTags(tag));
            }
        }
    }

    /** Before Android 13: the chosen language on the activity's base context. */
    static Context wrap(Context base) {
        if (Build.VERSION.SDK_INT >= 33) {
            return base;
        }
        String tag = base.getSharedPreferences("host", Context.MODE_PRIVATE).getString("app_language", "");
        if (tag == null || tag.isEmpty()) {
            return base;
        }
        java.util.Locale locale = java.util.Locale.forLanguageTag(tag);
        java.util.Locale.setDefault(locale);
        android.content.res.Configuration config = new android.content.res.Configuration(base.getResources().getConfiguration());
        config.setLocale(locale);
        return base.createConfigurationContext(config);
    }

    private void open(Intent first, Intent fallback) {
        try {
            activity.startActivity(first);
        } catch (Exception e) {
            try {
                activity.startActivity(fallback);
            } catch (Exception ignored) {
                toast("This setting isn’t on this phone.");
            }
        }
    }

    private void toast(String text) {
        activity.runOnUiThread(() -> Toast.makeText(activity, text, Toast.LENGTH_SHORT).show());
    }

    // ----- the Quick Settings tile -----

    private void addTile() {
        if (Build.VERSION.SDK_INT >= 33) {
            StatusBarManager bar = activity.getSystemService(StatusBarManager.class);
            if (bar != null) {
                bar.requestAddTileService(new ComponentName(activity, QuickTodoTile.class), "To-do",
                        Icon.createWithResource(activity, R.drawable.ic_tile_todo), activity.getMainExecutor(), result -> { });
                return;
            }
        }
        toast("Swipe down twice, tap the pencil, and drag Quick to-do into your tiles.");
    }

    // ----- the app lock -----

    private boolean secure() {
        KeyguardManager k = activity.getSystemService(KeyguardManager.class);
        return k != null && k.isDeviceSecure();
    }

    private void setLock(boolean on) {
        if (on && !secure()) {
            toast("Set a screen lock in Android settings first.");
            return;
        }
        prefs().edit().putBoolean("app_lock", on).apply();
        // Turned on from inside the app: it is open now.
        unlocked = true;
        activity.runOnUiThread(this::hideFromRecents);
    }

    private boolean locked() {
        return prefs().getBoolean("app_lock", false) && secure();
    }

    /**
     * With App lock on, Recents shows a blank card instead of a picture of the last screen (the Kotlin
     * app's {@code setRecentsScreenshotEnabled}); Android 13 and later.
     */
    void hideFromRecents() {
        if (Build.VERSION.SDK_INT >= 33) {
            try {
                activity.setRecentsScreenshotEnabled(!locked());
            } catch (Exception e) {
                Log.w(TAG, "recents", e);
            }
        }
    }

    void onStart() {
        hideFromRecents();
        if (!locked()) {
            return;
        }
        boolean away = leftAt != 0 && SystemClock.elapsedRealtime() - leftAt > GRACE_MS;
        if (unlocked && !away) {
            return;
        }
        unlocked = false;
        showCover();
        prompt();
    }

    void onStop() {
        leftAt = SystemClock.elapsedRealtime();
    }

    private void showCover() {
        if (cover != null) {
            return;
        }
        cover = new View(activity);
        cover.setBackgroundColor(activity.getColor(R.color.window_background));
        cover.setClickable(true);
        cover.setOnClickListener(v -> prompt());
        ((ViewGroup) activity.getWindow().getDecorView()).addView(cover, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }

    private void hideCover() {
        View c = cover;
        cover = null;
        if (c != null) {
            c.animate().alpha(0f).setDuration(180).withEndAction(() -> {
                if (c.getParent() != null) {
                    ((ViewGroup) c.getParent()).removeView(c);
                }
            }).start();
        }
    }

    @SuppressWarnings("deprecation")
    private void prompt() {
        if (prompting) {
            return;
        }
        prompting = true;
        try {
            BiometricPrompt.Builder b = new BiometricPrompt.Builder(activity)
                    .setTitle("Unlock Artefact")
                    .setSubtitle("Your documents and notes are locked");
            if (Build.VERSION.SDK_INT >= 30) {
                b.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK
                        | BiometricManager.Authenticators.DEVICE_CREDENTIAL);
            } else {
                b.setDeviceCredentialAllowed(true);
            }
            b.build().authenticate(new CancellationSignal(), activity.getMainExecutor(),
                    new BiometricPrompt.AuthenticationCallback() {
                        @Override
                        public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                            prompting = false;
                            unlocked = true;
                            hideCover();
                        }

                        @Override
                        public void onAuthenticationError(int code, CharSequence message) {
                            prompting = false;
                            // Cancelled: the app steps back; the cover stays until it is unlocked.
                            activity.moveTaskToBack(true);
                        }
                    });
        } catch (Exception e) {
            // A phone that refuses the prompt outright: the cover stays (tap it to ask again), as the
            // Kotlin app's AppLock.ask counts it as backing out. Never opened without the proof.
            Log.w(TAG, "prompt", e);
            prompting = false;
        }
    }
}
