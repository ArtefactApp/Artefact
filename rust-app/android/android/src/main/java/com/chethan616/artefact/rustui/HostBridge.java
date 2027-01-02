package com.chethan616.artefact.rustui;

import android.Manifest;
import android.content.ComponentName;
import android.content.ClipData;
import android.content.ContentValues;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.util.Log;
import android.util.Size;
import android.view.Surface;
import android.webkit.MimeTypeMap;
import android.widget.Toast;

import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.PickVisualMediaRequest;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.content.FileProvider;
import androidx.core.content.pm.ShortcutInfoCompat;
import androidx.core.content.pm.ShortcutManagerCompat;
import androidx.core.graphics.drawable.IconCompat;

import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * What the Rust app asks of the platform through the library's open-link
 * channel, with addresses that start with {@link #PREFIX}: the share sheet,
 * saving a picture to the gallery, the camera for the QR scanner and the
 * system photo picker. Camera frames and the picked image go back to Rust
 * through the two native methods (see {@code rust-app/app/src/host.rs}).
 *
 * <p>Files named by a command must be in {@code files/share/}: a link from
 * a scanned code or a document must not be able to hand other files away.
 */
final class HostBridge {
    static final String PREFIX = "https://artefact.app/host/";
    private static final String TAG = "HostBridge";
    private static final int CAMERA_REQUEST = 4711;
    /** The camera permission asked for before a still photo (Scan, Add image). */
    private static final int PHOTO_REQUEST = 4712;
    /** A frame about every 100 ms: ten a second (the QR reader). */
    private static final long FRAME_GAP_MS = 100;
    /**
     * The scan's picture fills the screen, so it moves at the camera's own 30 a second; ten a
     * second showed as a picture that jerked along behind the phone.
     */
    private static final long SCAN_FRAME_GAP_MS = 30;
    private static final int PICK_MAX = 2048;

    /** A greyscale camera frame (upright) for the scanner. False: no longer wanted, stop. */
    private static native boolean nativeFrame(byte[] luma, int w, int h);

    /** A colour preview frame for the scan camera (upright RGBA). */
    private static native boolean nativeColorFrame(byte[] rgba, int w, int h);

    /**
     * A scan preview frame as the camera's own planes (direct buffers, read in place): Rust turns
     * it into upright RGBA in one pass with no copies in Java. 1 taken, 0 no longer wanted (stop),
     * -1 the planes could not be read (Java makes the frame itself).
     */
    private static native int nativeColorPlanes(ByteBuffer y, int yRow, ByteBuffer u, ByteBuffer v, int cRow,
            int cPixel, int w, int h, int turn);

    /** The picker's answer: 1 an image (RGBA pixels), 0 cancelled, -1 failed. */
    private static native void nativePicked(int status, byte[] rgba, int w, int h);

    /** Where a launcher shortcut goes, while the app runs: {@code todo}, {@code files} or {@code doc:<id>}. */
    private static native void nativeGo(String go);

    /** Hands {@link PhoneFonts} to Rust so background workers can resolve phone font files. */
    private static native void nativePhoneFonts(Class<?> phoneFonts);

    /** The intent extra the launcher's shortcuts carry (read by the library as an environment variable at start). */
    static final String EXTRA_GO = "RUST_GLASS_ARTEFACT_GO";

    private final AppCompatActivity activity;
    /** Told when Rust's first frame is on its way to the screen. */
    private Runnable onFirstFrame;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ActivityResultLauncher<PickVisualMediaRequest> picker;
    /** The photo picker for a purpose: one picture, or several (answered as files, see DocBridge). */
    private final ActivityResultLauncher<PickVisualMediaRequest> photoOne;
    private final ActivityResultLauncher<PickVisualMediaRequest> photoMany;
    private String photoPurpose = "photos";
    /** The camera app taking one still photo into {@code files/camera/}. */
    private final ActivityResultLauncher<Uri> camera;
    /** The photo being taken: its file and what it is for (empty: Add image, answered as pixels). */
    private File shot;
    private String shotPurpose = "";
    /** Android's lock prompt is up. */
    private boolean authing;
    private boolean permissionAsked;
    private final VoiceBridge voice;
    /** Documents in and out: open with, the file picker, share, Downloads, print. */
    final DocBridge docs;
    /** Settings' rows that act on the phone (app lock, tile, default apps, voice settings). */
    final SettingsBridge settings;

    /** One run of the camera. All fields change on the main thread, except what the frame callback reads. */
    private static final class Session {
        volatile boolean dead;
        CameraDevice device;
        CameraCaptureSession capture;
        ImageReader reader;
        HandlerThread thread;
        int sensor;
        long last;
        CaptureRequest.Builder request;
        Handler handler;
        /** The sensor's active area and the largest zoom it allows (for the crop on Android 10). */
        android.graphics.Rect active;
        float maxZoom = 1f;
        /** The widest zoom: under 1 on a phone whose back camera has an ultra wide (the scan only). */
        float minZoom = 1f;
        boolean hasFlash;
        /** The scan camera: colour preview frames, and full pictures on the shutter. */
        boolean scan;
        ImageReader stills;
    }

    /** The camera was asked for by the scan (colour) and not the QR reader (grey). */
    private boolean scanMode;

    /** The scanner's torch and zoom (kept between runs of the camera). */
    private boolean torch;
    private float zoom = 1f;

    private Session session;

    /** Must be created while the activity is being constructed (the picker registers then). */
    HostBridge(AppCompatActivity activity) {
        this.activity = activity;
        voice = new VoiceBridge(activity);
        docs = new DocBridge(activity);
        settings = new SettingsBridge(activity);
        picker = activity.registerForActivityResult(new ActivityResultContracts.PickVisualMedia(), this::picked);
        photoOne = activity.registerForActivityResult(new ActivityResultContracts.PickVisualMedia(),
                uri -> docs.deliver(photoPurpose, uri == null ? null : Collections.singletonList(uri)));
        photoMany = activity.registerForActivityResult(new ActivityResultContracts.PickMultipleVisualMedia(),
                uris -> docs.deliver(photoPurpose, uris));
        camera = activity.registerForActivityResult(new ActivityResultContracts.TakePicture(), this::photoTaken);
    }

    void setFirstFrameListener(Runnable listener) {
        onFirstFrame = listener;
    }

    /** A launcher shortcut tapped while the app runs (or any intent with {@link #EXTRA_GO}). */
    void go(String where) {
        if (where == null || where.isEmpty()) {
            return;
        }
        try {
            nativeGo(where);
        } catch (UnsatisfiedLinkError notYet) {
            // The library is not up: this intent is the start's own, which it reads by itself.
        }
    }

    /** The short tone of a QR code read (follows the ringer: silent on silent). */
    private void beep() {
        try {
            android.media.AudioManager am = (android.media.AudioManager) activity.getSystemService(android.content.Context.AUDIO_SERVICE);
            if (am != null && am.getRingerMode() != android.media.AudioManager.RINGER_MODE_NORMAL) {
                return;
            }
            final android.media.ToneGenerator tone = new android.media.ToneGenerator(android.media.AudioManager.STREAM_MUSIC, 60);
            tone.startTone(android.media.ToneGenerator.TONE_PROP_BEEP, 120);
            main.postDelayed(tone::release, 400);
        } catch (RuntimeException e) {
            Log.w(TAG, "beep", e);
        }
    }

    private android.media.SoundPool sounds;
    private final android.util.SparseIntArray loaded = new android.util.SparseIntArray();

    /** A short sound of the app, only while the phone's ringer is on. */
    private void sound(int res) {
        android.media.AudioManager audio = activity.getSystemService(android.media.AudioManager.class);
        if (audio == null || audio.getRingerMode() != android.media.AudioManager.RINGER_MODE_NORMAL) return;
        if (sounds == null) {
            sounds = new android.media.SoundPool.Builder().setMaxStreams(3)
                    .setAudioAttributes(new android.media.AudioAttributes.Builder()
                            .setUsage(android.media.AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build())
                    .build();
            sounds.setOnLoadCompleteListener((pool, id, status) -> {
                if (status == 0) pool.play(id, 1f, 1f, 1, 0, 1f);
            });
        }
        int id = loaded.get(res);
        if (id == 0) loaded.put(res, sounds.load(activity, res, 1));
        else sounds.play(id, 1f, 1f, 1, 0, 1f);
    }

    /**
     * Keeps the Back swipe off the sides of a card being resized ({@code left,top,right,bottom} in
     * window pixels; empty: no card). Android honours at most 200 dp on each edge of the screen, so
     * only the middle of a tall side is kept.
     */
    private void guardSides(String card) {
        if (Build.VERSION.SDK_INT < 29) return;
        List<android.graphics.Rect> sides = new ArrayList<>();
        if (card != null && !card.isEmpty()) {
            String[] at = card.split(",");
            int left = Integer.parseInt(at[0]), top = Integer.parseInt(at[1]);
            int right = Integer.parseInt(at[2]), bottom = Integer.parseInt(at[3]);
            float dp = activity.getResources().getDisplayMetrics().density;
            int reach = Math.round(32 * dp);
            int middle = (top + bottom) / 2, half = Math.min((bottom - top) / 2, Math.round(96 * dp));
            for (int x : new int[] {left, right}) {
                sides.add(new android.graphics.Rect(x - reach, middle - half, x + reach, middle + half));
            }
        }
        activity.getWindow().getDecorView().setSystemGestureExclusionRects(sides);
    }

    /** One command: {@code <PREFIX><what>?<arguments>}. */
    void command(String url) {
        Uri uri = Uri.parse(url);
        String what = uri.getLastPathSegment();
        if (what == null) {
            return;
        }
        main.post(() -> {
            try {
                switch (what) {
                    case "share":
                        share(uri.getQueryParameter("path"), uri.getQueryParameter("mime"), uri.getQueryParameter("text"));
                        break;
                    case "share_text":
                        shareText(uri.getQueryParameter("text"));
                        break;
                    case "save_back":
                        docs.saveBack(uri.getQueryParameter("path"));
                        break;
                    case "share_many":
                        shareMany(uri.getQueryParameter("paths"), uri.getQueryParameter("mime"));
                        break;
                    case "translate":
                        translate(uri.getQueryParameter("text"));
                        break;
                    case "save":
                        save(uri.getQueryParameter("path"), uri.getQueryParameter("name"));
                        break;
                    case "with":
                        docs.openWith(uri.getQueryParameter("path"), uri.getQueryParameter("mime"));
                        break;
                    case "download":
                        docs.download(uri.getQueryParameter("path"), uri.getQueryParameter("name"), uri.getQueryParameter("mime"));
                        break;
                    case "print":
                        docs.print(uri.getQueryParameter("path"), uri.getQueryParameter("name"));
                        break;
                    case "kotlin_import":
                        docs.kotlinImport(uri.getQueryParameter("pairs"), uri.getQueryParameter("uris"));
                        break;
                    case "save_as":
                        docs.saveAs(uri.getQueryParameter("path"), uri.getQueryParameter("name"), uri.getQueryParameter("mime"));
                        break;
                    case "immersive": {
                        boolean on = "1".equals(uri.getQueryParameter("on"));
                        android.view.Window window = activity.getWindow();
                        androidx.core.view.WindowInsetsControllerCompat bars =
                                androidx.core.view.WindowCompat.getInsetsController(window, window.getDecorView());
                        if (on) {
                            bars.setSystemBarsBehavior(androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                            bars.hide(androidx.core.view.WindowInsetsCompat.Type.systemBars());
                        } else {
                            bars.show(androidx.core.view.WindowInsetsCompat.Type.systemBars());
                        }
                        break;
                    }
                    case "awake":
                        if ("1".equals(uri.getQueryParameter("on"))) {
                            activity.getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                        } else {
                            activity.getWindow().clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                        }
                        break;
                    case "back_guard":
                        guardSides(uri.getQueryParameter("card"));
                        break;
                    case "app_lock":
                    case "pdf_recents_cards":
                    case "quick_todo_tile":
                    case "preferred_apps":
                    case "voice_settings":
                        settings.command(what, uri.getQueryParameter("on"));
                        break;
                    case "app_language":
                        settings.command(what, uri.getQueryParameter("tag"));
                        break;
                    case "openurl": {
                        // "Open with": the system's app chooser for a web address.
                        String target = uri.getQueryParameter("url");
                        if (target != null && !target.isEmpty()) {
                            Intent view = new Intent(Intent.ACTION_VIEW, Uri.parse(target));
                            Intent chooser = Intent.createChooser(view, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                            try {
                                activity.startActivity(chooser);
                            } catch (Exception ignored) {
                                // No app takes it.
                            }
                        }
                        break;
                    }
                    case "beep":
                        beep();
                        break;
                    case "sound_plip":
                        sound(R.raw.sound_plip);
                        break;
                    case "sound_tick":
                        sound(R.raw.sound_tick);
                        break;
                    case "sound_chime":
                        sound(R.raw.sound_chime);
                        break;
                    case "quick_todo_close":
                        activity.finish();
                        activity.overridePendingTransition(0, 0);
                        break;
                    case "widgets":
                        ArtefactWidgets.refresh(activity);
                        break;
                    case "pick_folder":
                        docs.pickFolder();
                        break;
                    case "scan_folders":
                        docs.scanFolders();
                        break;
                    case "remove_folder":
                        docs.removeFolder(uri.getQueryParameter("name"));
                        break;
                    case "pick_file":
                        docs.pick(uri.getQueryParameter("purpose"), uri.getQueryParameter("types"));
                        break;
                    case "camera": {
                        boolean scan = "1".equals(uri.getQueryParameter("scan"));
                        if (session != null && session.scan != scan) {
                            stopCamera();
                        }
                        scanMode = scan;
                        startCamera();
                        break;
                    }
                    case "shutter":
                        shutter();
                        break;
                    case "torch":
                        torch = "1".equals(uri.getQueryParameter("on"));
                        relight();
                        break;
                    case "zoom":
                        try {
                            zoom = Float.parseFloat(uri.getQueryParameter("x"));
                        } catch (Exception ignored) {
                            zoom = 1f;
                        }
                        relight();
                        break;
                    case "camera_stop":
                        stopCamera();
                        break;
                    case "ready":
                        nativePhoneFonts(PhoneFonts.class);
                        if (onFirstFrame != null) {
                            onFirstFrame.run();
                        }
                        break;
                    case "shortcuts":
                        shortcuts(uri);
                        break;
                    case "pick":
                        try {
                            picker.launch(new PickVisualMediaRequest.Builder()
                                    .setMediaType(ActivityResultContracts.PickVisualMedia.ImageOnly.INSTANCE)
                                    .build());
                        } catch (android.content.ActivityNotFoundException e) {
                            toast("No app on this phone can do that.");
                            nativePicked(0, null, 0, 0);
                        }
                        break;
                    case "pick_photos":
                        pickPhotos(uri.getQueryParameter("purpose"), "1".equals(uri.getQueryParameter("many")));
                        break;
                    case "take_photo":
                        takePhoto(uri.getQueryParameter("purpose"));
                        break;
                    case "auth":
                        authenticate(uri.getQueryParameter("title"));
                        break;
                    case "window":
                        window(uri.getQueryParameter("path"), uri.getQueryParameter("name"));
                        break;
                    case "status_bar": {
                        android.view.Window w = activity.getWindow();
                        androidx.core.view.WindowInsetsControllerCompat bars =
                                androidx.core.view.WindowCompat.getInsetsController(w, w.getDecorView());
                        if ("1".equals(uri.getQueryParameter("hidden"))) {
                            bars.setSystemBarsBehavior(androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                            bars.hide(androidx.core.view.WindowInsetsCompat.Type.statusBars());
                        } else {
                            bars.show(androidx.core.view.WindowInsetsCompat.Type.statusBars());
                        }
                        break;
                    }
                    case "brightness": {
                        float level;
                        try {
                            level = Float.parseFloat(uri.getQueryParameter("level"));
                        } catch (Exception ignored) {
                            level = -1f;
                        }
                        android.view.WindowManager.LayoutParams lp = activity.getWindow().getAttributes();
                        lp.screenBrightness = level < 0f
                                ? android.view.WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
                                : Math.max(0.01f, Math.min(1f, level));
                        activity.getWindow().setAttributes(lp);
                        break;
                    }
                    default:
                        if (what.startsWith("tts-") || what.startsWith("rec-") || what.startsWith("play-")) {
                            voice.command(what, uri);
                        } else {
                            Log.w(TAG, "unknown command " + what);
                        }
                }
            } catch (Exception e) {
                Log.w(TAG, what, e);
            }
        });
    }

    // ----- the launcher icon's menu -----

    /** The newest documents in the launcher icon's menu, after the two fixed shortcuts. */
    private void shortcuts(Uri uri) {
        List<ShortcutInfoCompat> list = new ArrayList<>();
        int room = 2;
        try {
            int fixed = ShortcutManagerCompat.getShortcuts(activity, ShortcutManagerCompat.FLAG_MATCH_MANIFEST).size();
            room = Math.min(room, ShortcutManagerCompat.getMaxShortcutCountPerActivity(activity) - fixed);
        } catch (Exception ignored) {
            // Two fits in every launcher.
        }
        for (int i = 0; i < room; i++) {
            String id = uri.getQueryParameter("id" + i);
            String name = uri.getQueryParameter("name" + i);
            if (id == null || name == null) {
                break;
            }
            int dot = name.lastIndexOf('.');
            String shortName = dot > 0 ? name.substring(0, dot) : name;
            Intent open = new Intent(activity, ArtefactActivity.class)
                    .setAction(Intent.ACTION_VIEW)
                    .putExtra(EXTRA_GO, "doc:" + id);
            list.add(new ShortcutInfoCompat.Builder(activity, "doc_" + id)
                    .setShortLabel(shortName)
                    .setLongLabel(name)
                    .setIcon(IconCompat.createWithResource(activity, docIcon(uri.getQueryParameter("kind" + i))))
                    .setIntent(open)
                    .setRank(i)
                    .build());
        }
        ShortcutManagerCompat.setDynamicShortcuts(activity, list);
    }

    private static int docIcon(String kind) {
        if (kind == null) {
            return R.drawable.ic_shortcut_doc_pdf;
        }
        switch (kind) {
            case "word": return R.drawable.ic_shortcut_doc_word;
            case "sheets": return R.drawable.ic_shortcut_doc_sheets;
            case "slides": return R.drawable.ic_shortcut_doc_slides;
            case "text": return R.drawable.ic_shortcut_doc_text;
            default: return R.drawable.ic_shortcut_doc_pdf;
        }
    }

    // ----- share and gallery -----

    /** The file, when it is in files/share/ and exists. */
    private File shared(String path) {
        if (path == null) {
            return null;
        }
        try {
            File dir = new File(activity.getFilesDir(), "share").getCanonicalFile();
            File file = new File(path).getCanonicalFile();
            return file.isFile() && file.getPath().startsWith(dir.getPath() + File.separator) ? file : null;
        } catch (Exception e) {
            return null;
        }
    }

    /** Several of the app's shared files (one path per line) to the share sheet. */
    private void shareMany(String paths, String mime) {
        if (paths == null || paths.isEmpty()) {
            return;
        }
        ArrayList<Uri> uris = new ArrayList<>();
        ClipData clip = null;
        for (String path : paths.split("\n")) {
            File file = shared(path);
            if (file == null) {
                Log.w(TAG, "share: not a shared file: " + path);
                continue;
            }
            Uri uri = FileProvider.getUriForFile(activity, activity.getPackageName() + ".share", file);
            uris.add(uri);
            if (clip == null) {
                clip = ClipData.newRawUri(file.getName(), uri);
            } else {
                clip.addItem(new ClipData.Item(uri));
            }
        }
        if (uris.isEmpty()) {
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND_MULTIPLE)
                .setType(mime == null || mime.isEmpty() ? "*/*" : mime)
                .putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        send.setClipData(clip);
        Intent chooser = Intent.createChooser(send, null);
        if (Build.VERSION.SDK_INT >= 24) {
            String pkg = activity.getPackageName();
            chooser.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, new ComponentName[] {
                new ComponentName(pkg, pkg + ".ArtefactActivity"),
                new ComponentName(pkg, "com.chethan616.clearpdf.preview.QuickPreviewActivity"),
            });
        }
        activity.startActivity(chooser);
    }

    /** Plain text to the share sheet (the selected words of a page). */
    private void shareText(String text) {
        if (text == null || text.isEmpty()) {
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text);
        activity.startActivity(Intent.createChooser(send, null));
    }

    /** Apps that translate a piece of text: those answering a plain translate request first. */
    private void translate(String text) {
        if (text == null || text.isEmpty()) {
            return;
        }
        Intent process = new Intent(Intent.ACTION_PROCESS_TEXT).setType("text/plain")
                .putExtra(Intent.EXTRA_PROCESS_TEXT, text)
                .putExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, true);
        Intent translate = new Intent("android.intent.action.TRANSLATE").putExtra(Intent.EXTRA_TEXT, text);
        Intent chooser = Intent.createChooser(process, "Translate");
        chooser.putExtra(Intent.EXTRA_INITIAL_INTENTS, new Intent[] {translate});
        activity.startActivity(chooser);
    }

    private void share(String path, String mime, String text) {
        File file = shared(path);
        if (file == null) {
            Log.w(TAG, "share: not a shared file: " + path);
            return;
        }
        Uri uri = FileProvider.getUriForFile(activity, activity.getPackageName() + ".share", file);
        Intent send = new Intent(Intent.ACTION_SEND)
                .setType(mime == null || mime.isEmpty() ? "application/octet-stream" : mime)
                .putExtra(Intent.EXTRA_STREAM, uri)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        send.setClipData(ClipData.newRawUri(file.getName(), uri));
        if (text != null && !text.isEmpty()) {
            send.putExtra(Intent.EXTRA_TEXT, text);
        }
        Intent chooser = Intent.createChooser(send, null);
        if (Build.VERSION.SDK_INT >= 24) {
            // Not offered back to ourselves.
            String pkg = activity.getPackageName();
            chooser.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, new ComponentName[] {
                new ComponentName(pkg, pkg + ".ArtefactActivity"),
                new ComponentName(pkg, "com.chethan616.clearpdf.preview.QuickPreviewActivity"),
            });
        }
        activity.startActivity(chooser);
    }

    /** Pictures/Artefact through MediaStore: no storage permission from Android 10 on. */
    private void save(String path, String name) {
        File file = shared(path);
        if (file == null) {
            Log.w(TAG, "save: not a shared file: " + path);
            toast("Couldn’t save the picture.");
            return;
        }
        String display = name == null || name.isEmpty() ? file.getName() : name.replaceAll("[\\\\/:*?\"<>|]", " ");
        new Thread(() -> {
            boolean ok = false;
            Uri target = null;
            try {
                String ext = MimeTypeMap.getFileExtensionFromUrl(display.replace(" ", "_"));
                String mime = ext == null ? null : MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext.toLowerCase());
                ContentValues values = new ContentValues();
                values.put(MediaStore.Images.Media.DISPLAY_NAME, display);
                values.put(MediaStore.Images.Media.MIME_TYPE, mime == null ? "image/png" : mime);
                values.put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/Artefact");
                values.put(MediaStore.Images.Media.IS_PENDING, 1);
                target = activity.getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values);
                if (target != null) {
                    try (InputStream in = new FileInputStream(file);
                         OutputStream out = activity.getContentResolver().openOutputStream(target)) {
                        byte[] buf = new byte[16384];
                        for (int n; (n = in.read(buf)) > 0; ) {
                            out.write(buf, 0, n);
                        }
                    }
                    values.clear();
                    values.put(MediaStore.Images.Media.IS_PENDING, 0);
                    activity.getContentResolver().update(target, values, null, null);
                    ok = true;
                }
            } catch (Exception e) {
                Log.w(TAG, "save", e);
                if (target != null) {
                    try {
                        activity.getContentResolver().delete(target, null, null);
                    } catch (Exception ignored) {
                        // Left pending; the system cleans it up.
                    }
                }
            }
            if (!ok) {
                toast("Couldn’t save the picture.");
            }
        }, "save-image").start();
    }

    private void toast(String text) {
        main.post(() -> Toast.makeText(activity, text, Toast.LENGTH_SHORT).show());
    }

    // ----- the photo picker -----

    private void picked(Uri uri) {
        if (uri == null) {
            nativePicked(0, null, 0, 0);
            return;
        }
        decodeToRust(uri, null);
    }

    /** The picture at {@code uri}, at most PICK_MAX on its longest side, as RGBA to Rust; {@code drop} deleted after. */
    private void decodeToRust(Uri uri, File drop) {
        new Thread(() -> {
            try {
                Bitmap bitmap = ImageDecoder.decodeBitmap(
                        ImageDecoder.createSource(activity.getContentResolver(), uri), (decoder, info, source) -> {
                            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                            int w = info.getSize().getWidth();
                            int h = info.getSize().getHeight();
                            int longest = Math.max(w, h);
                            if (longest > PICK_MAX) {
                                float k = (float) PICK_MAX / longest;
                                decoder.setTargetSize(Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)));
                            }
                        });
                if (bitmap.getConfig() != Bitmap.Config.ARGB_8888) {
                    bitmap = bitmap.copy(Bitmap.Config.ARGB_8888, false);
                }
                // ARGB_8888 is stored as R, G, B, A bytes.
                byte[] rgba = new byte[bitmap.getByteCount()];
                bitmap.copyPixelsToBuffer(ByteBuffer.wrap(rgba));
                nativePicked(1, rgba, bitmap.getWidth(), bitmap.getHeight());
            } catch (Throwable e) {
                Log.w(TAG, "picked", e);
                nativePicked(-1, null, 0, 0);
            } finally {
                if (drop != null) {
                    //noinspection ResultOfMethodCallIgnored
                    drop.delete();
                }
            }
        }, "pick-image").start();
    }

    // ----- the photo picker for a purpose, and the camera's still photo -----

    /** The system photo picker; the pictures go to Rust as files tagged {@code purpose}. */
    private void pickPhotos(String purpose, boolean many) {
        photoPurpose = purpose == null || purpose.isEmpty() ? "photos" : purpose;
        PickVisualMediaRequest request = new PickVisualMediaRequest.Builder()
                .setMediaType(ActivityResultContracts.PickVisualMedia.ImageOnly.INSTANCE)
                .build();
        try {
            (many ? photoMany : photoOne).launch(request);
        } catch (android.content.ActivityNotFoundException e) {
            toast("No app on this phone can do that.");
            docs.send(photoPurpose, "");
        }
    }

    /** Where a photo being taken is remembered, should Android close the app while the camera is in front. */
    private File pendingFile() {
        return new File(new File(activity.getFilesDir(), "camera"), "pending.txt");
    }

    /**
     * The camera app takes one photo into {@code files/camera/} (a content address of the app's
     * FileProvider). {@code purpose} names the answer: the file goes to Rust as files do; with no
     * purpose (Add image) the picture goes as pixels, as the photo picker's does.
     */
    private void takePhoto(String purpose) {
        File dir = new File(activity.getFilesDir(), "camera");
        //noinspection ResultOfMethodCallIgnored
        dir.mkdirs();
        shot = new File(dir, "photo-" + System.currentTimeMillis() + ".jpg");
        shotPurpose = purpose == null ? "" : purpose;
        try (java.io.FileWriter w = new java.io.FileWriter(pendingFile())) {
            w.write(shotPurpose + "\t" + shot.getAbsolutePath() + "\n");
        } catch (Exception e) {
            Log.w(TAG, "pending photo", e);
        }
        if (activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            activity.requestPermissions(new String[] {Manifest.permission.CAMERA}, PHOTO_REQUEST);
            return;
        }
        launchCamera();
    }

    private void launchCamera() {
        if (shot == null) {
            return;
        }
        try {
            Uri out = FileProvider.getUriForFile(activity, activity.getPackageName() + ".share", shot);
            camera.launch(out);
        } catch (android.content.ActivityNotFoundException e) {
            toast("No app on this phone can do that.");
            photoTaken(false);
        } catch (SecurityException e) {
            toast("Android didn\u2019t allow that.");
            photoTaken(false);
        } catch (Exception e) {
            Log.w(TAG, "camera app", e);
            photoTaken(false);
        }
    }

    /** The camera app came back (after Android closed the app meanwhile, the file says what it was for). */
    private void photoTaken(Boolean ok) {
        File file = shot;
        String purpose = shotPurpose;
        if (file == null) {
            try (java.io.BufferedReader in = new java.io.BufferedReader(new java.io.FileReader(pendingFile()))) {
                String line = in.readLine();
                int tab = line == null ? -1 : line.indexOf('\t');
                if (tab >= 0) {
                    purpose = line.substring(0, tab);
                    file = new File(line.substring(tab + 1).trim());
                }
            } catch (Exception ignored) {
                // Nothing was being taken.
            }
        }
        shot = null;
        shotPurpose = "";
        //noinspection ResultOfMethodCallIgnored
        pendingFile().delete();
        boolean good = ok != null && ok && file != null && file.isFile() && file.length() > 0;
        if (purpose != null && !purpose.isEmpty()) {
            docs.send(purpose, good ? file.getAbsolutePath() + "\t" + file.getName() + "\n" : "");
            if (!good && file != null) {
                //noinspection ResultOfMethodCallIgnored
                file.delete();
            }
            return;
        }
        if (!good) {
            if (file != null) {
                //noinspection ResultOfMethodCallIgnored
                file.delete();
            }
            nativePicked(0, null, 0, 0);
            return;
        }
        File taken = file;
        // Pixels for Add image, turned upright as the camera meant them (ImageDecoder reads the EXIF turn).
        decodeToRust(Uri.fromFile(taken), taken);
    }

    // ----- proving it is the owner -----

    /**
     * Android's own prompt: a fingerprint or face, or the phone's PIN, pattern or password (the
     * Kotlin app's AppLock.ask). The answer goes to Rust tagged {@code auth}: one line {@code /ok}
     * when the person passed, none when they backed out. With no screen lock there is nothing to ask.
     */
    private void authenticate(String title) {
        android.app.KeyguardManager keys = activity.getSystemService(android.app.KeyguardManager.class);
        if (keys == null || !keys.isDeviceSecure()) {
            docs.send("auth", "/ok\n");
            return;
        }
        if (authing) {
            return;
        }
        authing = true;
        try {
            android.hardware.biometrics.BiometricPrompt.Builder b = new android.hardware.biometrics.BiometricPrompt.Builder(activity)
                    .setTitle(title == null || title.isEmpty() ? "Unlock Artefact" : title);
            if (Build.VERSION.SDK_INT >= 30) {
                b.setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK
                        | android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL);
            } else {
                setCredentialAllowed(b);
            }
            b.build().authenticate(new android.os.CancellationSignal(), activity.getMainExecutor(),
                    new android.hardware.biometrics.BiometricPrompt.AuthenticationCallback() {
                        @Override
                        public void onAuthenticationSucceeded(android.hardware.biometrics.BiometricPrompt.AuthenticationResult result) {
                            authing = false;
                            docs.send("auth", "/ok\n");
                        }

                        @Override
                        public void onAuthenticationError(int code, CharSequence message) {
                            authing = false;
                            docs.send("auth", "");
                        }
                    });
        } catch (Exception e) {
            // A phone that refuses the prompt outright: backed out, the app stays as it is.
            Log.w(TAG, "auth", e);
            authing = false;
            docs.send("auth", "");
        }
    }

    @SuppressWarnings("deprecation")
    private static void setCredentialAllowed(android.hardware.biometrics.BiometricPrompt.Builder b) {
        b.setDeviceCredentialAllowed(true);
    }

    // ----- a window of its own -----

    /**
     * Open in new window: the document in a task of its own beside this one (split screen, a
     * tablet's desktop), opened by {@link WindowActivity}. Only the app's own files.
     */
    private void window(String path, String name) {
        File file;
        try {
            file = path == null ? null : new File(path).getCanonicalFile();
        } catch (Exception e) {
            file = null;
        }
        if (file == null || !file.isFile() || !ours(file)) {
            Log.w(TAG, "window: not one of the app's files: " + path);
            toast("The file couldn\u2019t be read.");
            return;
        }
        Intent open = new Intent(activity, WindowActivity.class)
                .putExtra("RUST_GLASS_ARTEFACT_OPEN", file.getAbsolutePath())
                .putExtra("RUST_GLASS_ARTEFACT_OPEN_NAME", name == null || name.isEmpty() ? file.getName() : name)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_DOCUMENT | Intent.FLAG_ACTIVITY_MULTIPLE_TASK
                        | Intent.FLAG_ACTIVITY_LAUNCH_ADJACENT | Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            activity.startActivity(open);
        } catch (Exception e) {
            Log.w(TAG, "window", e);
            toast("No app on this phone can do that.");
        }
    }

    /** In the app's own files, or its folder on shared storage. */
    private boolean ours(File file) {
        try {
            String p = file.getCanonicalPath();
            File in = activity.getFilesDir().getCanonicalFile();
            if (p.startsWith(in.getPath() + File.separator)) {
                return true;
            }
            File out = activity.getExternalFilesDir(null);
            return out != null && p.startsWith(out.getCanonicalPath() + File.separator);
        } catch (Exception e) {
            return false;
        }
    }

    // ----- the camera -----

    /** The activity left the front: the camera goes off. */
    void onPause() {
        stopCamera();
        voice.onPause();
    }

    void onDestroy() {
        voice.onDestroy();
    }

    void onPermissionResult(int request, int[] results) {
        voice.onPermissionResult(request, results);
        if (request == PHOTO_REQUEST) {
            if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
                launchCamera();
            } else {
                toast("Android didn\u2019t allow that.");
                photoTaken(false);
            }
            return;
        }
        if (request != CAMERA_REQUEST) {
            return;
        }
        permissionAsked = false;
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            startCamera();
        }
    }

    private void startCamera() {
        if (session != null) {
            return;
        }
        if (activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            if (!permissionAsked) {
                permissionAsked = true;
                activity.requestPermissions(new String[] {Manifest.permission.CAMERA}, CAMERA_REQUEST);
            }
            return;
        }
        Session s = new Session();
        s.scan = scanMode;
        session = s;
        try {
            CameraManager manager = (CameraManager) activity.getSystemService(android.content.Context.CAMERA_SERVICE);
            String id = null;
            for (String candidate : manager.getCameraIdList()) {
                CameraCharacteristics c = manager.getCameraCharacteristics(candidate);
                Integer facing = c.get(CameraCharacteristics.LENS_FACING);
                if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) {
                    id = candidate;
                    break;
                }
                if (id == null) {
                    id = candidate;
                }
            }
            if (id == null) {
                session = null;
                return;
            }
            CameraCharacteristics c = manager.getCameraCharacteristics(id);
            s.active = c.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE);
            Boolean flash = c.get(CameraCharacteristics.FLASH_INFO_AVAILABLE);
            s.hasFlash = flash != null && flash;
            Float most = c.get(CameraCharacteristics.SCALER_AVAILABLE_MAX_DIGITAL_ZOOM);
            s.maxZoom = most == null ? 1f : Math.max(1f, most);
            if (Build.VERSION.SDK_INT >= 30) {
                android.util.Range<Float> range = c.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE);
                if (range != null) {
                    s.maxZoom = Math.max(1f, range.getUpper());
                    // The scan offers the ultra wide (.5) too; the QR scanner stays at 1 and up.
                    if (s.scan) {
                        s.minZoom = Math.max(0.1f, Math.min(1f, range.getLower()));
                    }
                }
            }
            Integer sensor = c.get(CameraCharacteristics.SENSOR_ORIENTATION);
            s.sensor = sensor == null ? 90 : sensor;
            StreamConfigurationMap map = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
            // About 640 by 480 for both: the camera scales it down itself, which costs nothing and
            // is smoother than taking every other pixel of a larger one. The scan's page is taken
            // by the stills reader at full size, so the preview's size is only what is shown
            // (and where the sheet is looked for).
            long want = 640L * 480L;
            Size size = new Size(640, 480);
            long best = Long.MAX_VALUE;
            if (map != null && map.getOutputSizes(ImageFormat.YUV_420_888) != null) {
                for (Size candidate : map.getOutputSizes(ImageFormat.YUV_420_888)) {
                    // About 640 by 480, of the 4:3 shape when there is one.
                    long cost = Math.abs((long) candidate.getWidth() * candidate.getHeight() - want)
                            + (candidate.getWidth() * 3 == candidate.getHeight() * 4 ? 0 : 200000);
                    if (cost < best) {
                        best = cost;
                        size = candidate;
                    }
                }
            }
            s.thread = new HandlerThread("qr-camera");
            s.thread.start();
            Handler handler = new Handler(s.thread.getLooper());
            s.reader = ImageReader.newInstance(size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, 2);
            s.reader.setOnImageAvailableListener(r -> onImage(s, r), handler);
            if (s.scan && map != null && map.getOutputSizes(ImageFormat.JPEG) != null) {
                // The page's picture: the largest 4:3 one up to 4096 long.
                Size still = null;
                for (Size candidate : map.getOutputSizes(ImageFormat.JPEG)) {
                    boolean fits = Math.max(candidate.getWidth(), candidate.getHeight()) <= 4096
                            && candidate.getWidth() * 3 == candidate.getHeight() * 4;
                    if (fits && (still == null || candidate.getWidth() > still.getWidth())) {
                        still = candidate;
                    }
                }
                if (still != null) {
                    s.stills = ImageReader.newInstance(still.getWidth(), still.getHeight(), ImageFormat.JPEG, 2);
                    s.stills.setOnImageAvailableListener(r -> onStill(r), handler);
                }
            }
            manager.openCamera(id, new CameraDevice.StateCallback() {
                @Override
                public void onOpened(CameraDevice device) {
                    main.post(() -> opened(s, device, handler));
                }

                @Override
                public void onDisconnected(CameraDevice device) {
                    device.close();
                    main.post(() -> end(s));
                }

                @Override
                public void onError(CameraDevice device, int error) {
                    Log.w(TAG, "camera error " + error);
                    device.close();
                    main.post(() -> end(s));
                }
            }, handler);
        } catch (Exception e) {
            Log.w(TAG, "camera", e);
            end(s);
        }
    }

    private void opened(Session s, CameraDevice device, Handler handler) {
        if (s.dead) {
            device.close();
            return;
        }
        s.device = device;
        try {
            Surface surface = s.reader.getSurface();
            CaptureRequest.Builder request = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            request.addTarget(surface);
            request.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
            java.util.List<Surface> outputs = new java.util.ArrayList<>();
            outputs.add(surface);
            if (s.stills != null) {
                outputs.add(s.stills.getSurface());
            }
            device.createCaptureSession(outputs, new CameraCaptureSession.StateCallback() {
                @Override
                public void onConfigured(CameraCaptureSession capture) {
                    main.post(() -> {
                        if (s.dead) {
                            capture.close();
                            return;
                        }
                        s.capture = capture;
                        s.request = request;
                        s.handler = handler;
                        try {
                            applyLight(s);
                            capture.setRepeatingRequest(request.build(), null, handler);
                            if (s.scan) {
                                // The zooms this camera has, for the scan's zoom buttons.
                                docs.send("scan-zoom", "/scan-zoom\t" + s.minZoom + " " + s.maxZoom + "\n");
                            }
                        } catch (CameraAccessException | IllegalStateException e) {
                            Log.w(TAG, "repeating", e);
                            end(s);
                        }
                    });
                }

                @Override
                public void onConfigureFailed(CameraCaptureSession capture) {
                    main.post(() -> end(s));
                }
            }, handler);
        } catch (Exception e) {
            Log.w(TAG, "session", e);
            end(s);
        }
    }

    /** A frame: ten a second, the grey plane, turned upright, to Rust. */
    private void onImage(Session s, ImageReader reader) {
        Image image = reader.acquireLatestImage();
        if (image == null) {
            return;
        }
        try {
            long now = SystemClock.uptimeMillis();
            if (s.dead || now - s.last < (s.scan ? SCAN_FRAME_GAP_MS : FRAME_GAP_MS)) {
                return;
            }
            s.last = now;
            if (s.scan) {
                colorFrame(s, image);
                return;
            }
            int w = image.getWidth();
            int h = image.getHeight();
            Image.Plane plane = image.getPlanes()[0];
            ByteBuffer buf = plane.getBuffer();
            int stride = plane.getRowStride();
            byte[] grey = new byte[w * h];
            for (int row = 0; row < h; row++) {
                buf.position(row * stride);
                buf.get(grey, row * w, w);
            }
            int turn = (s.sensor - displayDegrees() + 360) % 360;
            // The picture must stand the way the screen does: portrait screen,
            // portrait picture. When the rotation the display reports leaves it
            // on its side, turn it a quarter more.
            android.util.DisplayMetrics dm = activity.getResources().getDisplayMetrics();
            boolean screenPortrait = dm.heightPixels >= dm.widthPixels;
            boolean picturePortrait = (turn % 180 == 0) ? h >= w : w >= h;
            if (screenPortrait != picturePortrait) {
                turn = (turn + 90) % 360;
            }
            byte[] out = grey;
            int ow = w;
            int oh = h;
            if (turn != 0) {
                out = new byte[w * h];
                for (int y = 0; y < h; y++) {
                    for (int x = 0; x < w; x++) {
                        byte v = grey[y * w + x];
                        switch (turn) {
                            case 90:
                                out[x * h + (h - 1 - y)] = v;
                                break;
                            case 180:
                                out[(h - 1 - y) * w + (w - 1 - x)] = v;
                                break;
                            default:
                                out[(w - 1 - x) * h + y] = v;
                                break;
                        }
                    }
                }
                if (turn != 180) {
                    ow = h;
                    oh = w;
                }
            }
            if (!nativeFrame(out, ow, oh)) {
                main.post(() -> end(s));
            }
        } catch (Throwable e) {
            Log.w(TAG, "frame", e);
        } finally {
            image.close();
        }
    }

    /** How far a picture from the sensor turns to stand the way the screen does. */
    private int uprightTurn(Session s, int w, int h) {
        int turn = (s.sensor - displayDegrees() + 360) % 360;
        android.util.DisplayMetrics dm = activity.getResources().getDisplayMetrics();
        boolean screenPortrait = dm.heightPixels >= dm.widthPixels;
        boolean picturePortrait = (turn % 180 == 0) ? h >= w : w >= h;
        return screenPortrait != picturePortrait ? (turn + 90) % 360 : turn;
    }

    /** A colour preview frame, upright, to Rust: converted there, from the planes in place. */
    private void colorFrame(Session s, Image image) {
        int w = image.getWidth();
        int h = image.getHeight();
        Image.Plane[] planes = image.getPlanes();
        ByteBuffer y = planes[0].getBuffer();
        ByteBuffer u = planes[1].getBuffer();
        ByteBuffer v = planes[2].getBuffer();
        int yRow = planes[0].getRowStride();
        int cRow = planes[1].getRowStride();
        int cPixel = planes[1].getPixelStride();
        int turn = uprightTurn(s, w, h);
        int took = nativeColorPlanes(y, yRow, u, v, cRow, cPixel, w, h, turn);
        if (took < 0) {
            took = javaColorFrame(y, u, v, yRow, cRow, cPixel, w, h, turn) ? 1 : 0;
        }
        if (took == 0) {
            main.post(() -> end(s));
        }
    }

    /**
     * The frame made here, when Rust could not read the planes: every pixel (every other one of a
     * frame 1200 or more wide, as Rust does), upright. False: no longer wanted.
     */
    private boolean javaColorFrame(ByteBuffer y, ByteBuffer u, ByteBuffer v, int yRow, int cRow, int cPixel,
            int w, int h, int turn) {
        int step = w >= 1200 ? 2 : 1;
        int hw = w / step;
        int hh = h / step;
        int ow = turn % 180 == 0 ? hw : hh;
        int oh = turn % 180 == 0 ? hh : hw;
        byte[] out = new byte[ow * oh * 4];
        for (int row = 0; row < hh; row++) {
            for (int col = 0; col < hw; col++) {
                int luma = y.get(row * step * yRow + col * step) & 0xff;
                int at = (row * step / 2) * cRow + (col * step / 2) * cPixel;
                int cb = (u.get(at) & 0xff) - 128;
                int cr = (v.get(at) & 0xff) - 128;
                int r = luma + ((359 * cr) >> 8);
                int g = luma - ((88 * cb + 183 * cr) >> 8);
                int b = luma + ((454 * cb) >> 8);
                int x = turn == 90 ? hh - 1 - row : turn == 180 ? hw - 1 - col : turn == 270 ? row : col;
                int yy = turn == 90 ? col : turn == 180 ? hh - 1 - row : turn == 270 ? hw - 1 - col : row;
                int i = (yy * ow + x) * 4;
                out[i] = (byte) Math.max(0, Math.min(255, r));
                out[i + 1] = (byte) Math.max(0, Math.min(255, g));
                out[i + 2] = (byte) Math.max(0, Math.min(255, b));
                out[i + 3] = (byte) 255;
            }
        }
        return nativeColorFrame(out, ow, oh);
    }

    /** The scan's shutter: one full picture, with the torch as it is. */
    private void shutter() {
        Session s = session;
        if (s == null || s.dead || s.capture == null || s.stills == null) {
            docs.send("scan-shot", "");
            return;
        }
        try {
            CaptureRequest.Builder still = s.device.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE);
            still.addTarget(s.stills.getSurface());
            still.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
            if (s.hasFlash && torch) {
                still.set(CaptureRequest.FLASH_MODE, CaptureRequest.FLASH_MODE_TORCH);
            }
            // The page is taken at the zoom the preview shows.
            applyZoom(s, still);
            // The turn goes in the picture's EXIF, which the scan applies.
            android.util.Size size = new android.util.Size(s.stills.getWidth(), s.stills.getHeight());
            still.set(CaptureRequest.JPEG_ORIENTATION, uprightTurn(s, size.getWidth(), size.getHeight()));
            s.capture.capture(still.build(), null, s.handler);
        } catch (Exception e) {
            Log.w(TAG, "shutter", e);
            docs.send("scan-shot", "");
        }
    }

    /** The full picture arrived: a file the scan reads, as the camera app's is. */
    private void onStill(ImageReader reader) {
        Image image = reader.acquireLatestImage();
        if (image == null) {
            return;
        }
        String line = "";
        try {
            ByteBuffer buf = image.getPlanes()[0].getBuffer();
            byte[] jpeg = new byte[buf.remaining()];
            buf.get(jpeg);
            File dir = new File(activity.getFilesDir(), "camera");
            //noinspection ResultOfMethodCallIgnored
            dir.mkdirs();
            File file = new File(dir, "scan-" + System.currentTimeMillis() + ".jpg");
            try (java.io.FileOutputStream os = new java.io.FileOutputStream(file)) {
                os.write(jpeg);
            }
            line = file.getAbsolutePath() + "\t" + file.getName() + "\n";
        } catch (Throwable e) {
            Log.w(TAG, "still", e);
        } finally {
            image.close();
        }
        String send = line;
        main.post(() -> docs.send("scan-shot", send));
    }

    @SuppressWarnings("deprecation")
    private int displayDegrees() {
        switch (activity.getWindowManager().getDefaultDisplay().getRotation()) {
            case Surface.ROTATION_90:
                return 90;
            case Surface.ROTATION_180:
                return 180;
            case Surface.ROTATION_270:
                return 270;
            default:
                return 0;
        }
    }

    /** The torch and the zoom on the request (not yet sent). */
    private void applyLight(Session s) {
        if (s.request == null) {
            return;
        }
        if (s.hasFlash) {
            s.request.set(CaptureRequest.FLASH_MODE, torch ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
        }
        applyZoom(s, s.request);
    }

    /** The zoom on a request, within what the camera has. */
    private void applyZoom(Session s, CaptureRequest.Builder request) {
        float z = Math.max(s.minZoom, Math.min(zoom, s.maxZoom));
        if (Build.VERSION.SDK_INT >= 30) {
            request.set(CaptureRequest.CONTROL_ZOOM_RATIO, z);
        } else if (s.active != null) {
            z = Math.max(1f, z);
            int w = Math.round(s.active.width() / z);
            int h = Math.round(s.active.height() / z);
            int x = s.active.left + (s.active.width() - w) / 2;
            int y = s.active.top + (s.active.height() - h) / 2;
            request.set(CaptureRequest.SCALER_CROP_REGION, new android.graphics.Rect(x, y, x + w, y + h));
        }
    }

    /** The torch or the zoom changed: the running camera takes it at once. */
    private void relight() {
        Session s = session;
        if (s == null || s.capture == null || s.request == null || s.dead) {
            return;
        }
        try {
            applyLight(s);
            s.capture.setRepeatingRequest(s.request.build(), null, s.handler);
        } catch (Exception e) {
            Log.w(TAG, "torch/zoom", e);
        }
    }

    private void stopCamera() {
        if (session != null) {
            end(session);
        }
    }

    /**
     * Closes one run of the camera. Called on the main thread, it closes on the camera's own
     * thread: closing the device blocks for about a tenth of a second, and on the main thread
     * that held back the frames of the page sliding away from the scanner.
     */
    private void end(Session s) {
        s.dead = true;
        if (session == s) {
            session = null;
        }
        if (s.handler != null && s.thread != null && s.thread.isAlive()) {
            s.handler.post(() -> close(s));
        } else {
            close(s);
        }
    }

    private static void close(Session s) {
        try {
            if (s.capture != null) {
                s.capture.close();
            }
            if (s.device != null) {
                s.device.close();
            }
            if (s.reader != null) {
                s.reader.close();
            }
            if (s.stills != null) {
                s.stills.close();
            }
        } catch (Exception e) {
            Log.w(TAG, "close", e);
        }
        if (s.thread != null) {
            s.thread.quitSafely();
        }
    }
}
