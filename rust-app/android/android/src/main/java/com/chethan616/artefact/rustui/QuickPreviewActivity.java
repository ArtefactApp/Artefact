package com.chethan616.artefact.rustui;

import android.content.ComponentName;
import android.content.ContentValues;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.system.Os;
import android.util.Log;
import android.webkit.MimeTypeMap;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Quick Preview: a file another app opens with Artefact shows first in a
 * floating card (drawn by the native library, {@code screens/quick_preview}),
 * and Open hands it to {@link ArtefactActivity}. The card is the library's
 * own picture of the file's first look; this activity only brings the file in
 * (a copy in the cache), tells the library about it, and does what the card
 * asks of the platform: end, expand, Share, Save to Downloads, Open with.
 *
 * <p>The card asks through the library's open-link channel with addresses
 * that start with {@code https://artefact.preview/}.
 */
public class QuickPreviewActivity extends ArtefactActivity {
    private static final String TAG = "QuickPreview";
    private static final String BRIDGE = "https://artefact.preview/";
    /** The file the card shows: a copy in the cache, with the name it came with. */
    private File copy;
    private String name;
    /** Share or Open with is in front: leaving for it does not end the card. */
    private boolean away;

    /** This process already ran the library's event loop, which runs once per process. */
    private static boolean ran;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        if (ran) {
            // Android handed this preview to a process the last card used (it
            // was not gone yet): start it again in a fresh one and end this one.
            Intent again = new Intent(getIntent())
                    .setComponent(new ComponentName(this, QuickPreviewActivity.class))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            super.onCreate(savedInstanceState);
            finish();
            overridePendingTransition(0, 0);
            startActivity(again);
            android.os.Process.killProcess(android.os.Process.myPid());
            return;
        }
        ran = true;
        Uri uri = uriOf(getIntent());
        boolean off = new File(getFilesDir(), "quick_preview_off").exists();
        if (uri != null) {
            name = displayName(uri);
            copy = copyToCache(uri, name);
        }
        if (uri != null && copy != null && off) {
            // Quick Preview is switched off: straight to the full app.
            expand(false);
        } else if (copy != null) {
            try {
                Os.setenv("ARTEFACT_PREVIEW", copy.getPath(), true);
                Os.setenv("ARTEFACT_PREVIEW_NAME", name, true);
            } catch (Exception e) {
                Log.w(TAG, "setenv", e);
            }
        }
        super.onCreate(savedInstanceState);
        if (uri == null || copy == null) {
            // Nothing to show.
            finishQuietly();
        }
    }

    /**
     * The library's event loop can be made once per process (winit), so the card runs in a
     * process of its own (":preview" in the manifest) and that process ends with the card: the
     * next preview starts fresh instead of finding a used event loop and drawing nothing.
     */
    /** The card is gone: end the process now, so the next preview starts in a fresh one. */
    @Override
    public void finish() {
        super.finish();
        new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(
                () -> android.os.Process.killProcess(android.os.Process.myPid()), 350);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        android.os.Process.killProcess(android.os.Process.myPid());
    }

    /** The file a VIEW or SEND intent carries. */
    private static Uri uriOf(Intent intent) {
        if (intent == null) {
            return null;
        }
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            Object stream = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            return stream instanceof Uri ? (Uri) stream : null;
        }
        return intent.getData();
    }

    /** The name the file came with, with an extension. */
    private String displayName(Uri uri) {
        String name = null;
        if ("content".equals(uri.getScheme())) {
            try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst()) {
                    name = c.getString(0);
                }
            } catch (Exception ignored) {
                // Falls back to the path.
            }
        }
        if (name == null || name.isEmpty()) {
            name = uri.getLastPathSegment();
        }
        if (name == null || name.isEmpty()) {
            name = "File";
        }
        name = name.replaceAll("[\\\\/:*?\"<>|]", " ").trim();
        if (!name.contains(".")) {
            String ext = MimeTypeMap.getSingleton().getExtensionFromMimeType(getContentResolver().getType(uri));
            if (ext != null) {
                name = name + "." + ext;
            }
        }
        return name;
    }

    /** Copies the file into the cache, so the library can read it by path. */
    private File copyToCache(Uri uri, String fileName) {
        File dir = new File(getCacheDir(), "preview");
        if (!dir.exists() && !dir.mkdirs()) {
            return null;
        }
        // One file at a time: the previous ones are not wanted any more.
        File[] old = dir.listFiles();
        if (old != null) {
            for (File f : old) {
                //noinspection ResultOfMethodCallIgnored
                f.delete();
            }
        }
        File out = new File(dir, fileName);
        try (InputStream in = getContentResolver().openInputStream(uri); OutputStream o = new FileOutputStream(out)) {
            if (in == null) {
                return null;
            }
            byte[] buffer = new byte[64 * 1024];
            int n;
            while ((n = in.read(buffer)) > 0) {
                o.write(buffer, 0, n);
            }
            return out;
        } catch (IOException | SecurityException e) {
            Log.w(TAG, "copy", e);
            return null;
        }
    }

    // What the card asks of the platform.

    @Override
    public String glassOpenUrl(String url) {
        if (url == null || !url.startsWith(BRIDGE)) {
            return super.glassOpenUrl(url);
        }
        String what = url.substring(BRIDGE.length());
        runOnUiThread(() -> {
            switch (what) {
                case "expand":
                    expand(true);
                    break;
                case "share":
                    share();
                    break;
                case "save":
                    saveToDownloads();
                    break;
                case "with":
                    openWith();
                    break;
                default:
                    break;
            }
        });
        return null;
    }

    /** The card closed itself: the library asks the activity to go to the back; here that ends it. */
    @Override
    public String glassMoveToBack() {
        runOnUiThread(this::finishQuietly);
        return null;
    }

    /** Hands the file to the app's own activity and ends the card. */
    private void expand(boolean animated) {
        if (copy == null) {
            return;
        }
        Intent open = new Intent(this, ArtefactActivity.class)
                .putExtra("RUST_GLASS_ARTEFACT_OPEN", copy.getPath())
                .putExtra("RUST_GLASS_ARTEFACT_OPEN_NAME", name)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(open);
        finishQuietly();
    }

    private void finishQuietly() {
        finish();
        overridePendingTransition(0, 0);
    }

    private String mime() {
        Uri uri = uriOf(getIntent());
        String type = uri != null ? getContentResolver().getType(uri) : null;
        if (type == null) {
            String ext = MimeTypeMap.getFileExtensionFromUrl(name == null ? "" : name.replace(" ", "_"));
            type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext == null ? "" : ext.toLowerCase());
        }
        return type == null ? "*/*" : type;
    }

    private void chooser(Intent target, String title) {
        Intent chooser = Intent.createChooser(target, title);
        if (Build.VERSION.SDK_INT >= 24) {
            // Not offered back to ourselves.
            chooser.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, new ComponentName[] {
                new ComponentName(this, QuickPreviewActivity.class),
                new ComponentName(this, ArtefactActivity.class),
            });
        }
        away = true;
        startActivity(chooser);
    }

    private void share() {
        Uri uri = uriOf(getIntent());
        if (uri == null) {
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND)
                .setType(mime())
                .putExtra(Intent.EXTRA_STREAM, uri)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        chooser(send, null);
    }

    private void openWith() {
        Uri uri = uriOf(getIntent());
        if (uri == null) {
            return;
        }
        Intent view = new Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, mime())
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        chooser(view, null);
    }

    private void saveToDownloads() {
        if (copy == null) {
            return;
        }
        boolean ok = false;
        if (Build.VERSION.SDK_INT >= 29) {
            ContentValues values = new ContentValues();
            values.put(MediaStore.Downloads.DISPLAY_NAME, name);
            values.put(MediaStore.Downloads.MIME_TYPE, mime());
            Uri target = getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
            if (target != null) {
                try (InputStream in = new FileInputStream(copy); OutputStream out = getContentResolver().openOutputStream(target)) {
                    if (out != null) {
                        byte[] buffer = new byte[64 * 1024];
                        int n;
                        while ((n = in.read(buffer)) > 0) {
                            out.write(buffer, 0, n);
                        }
                        ok = true;
                    }
                } catch (IOException e) {
                    Log.w(TAG, "save", e);
                }
            }
        }
        Toast.makeText(this, ok ? "Saved to Downloads" : "The file couldn't be written.", Toast.LENGTH_SHORT).show();
    }

    @Override
    protected void onStart() {
        super.onStart();
        away = false;
    }

    /** Leaving for another app ends the card, except for Share or Open with. */
    @Override
    protected void onStop() {
        super.onStop();
        if (!away && !isChangingConfigurations() && !isFinishing()) {
            finishQuietly();
        }
    }
}
