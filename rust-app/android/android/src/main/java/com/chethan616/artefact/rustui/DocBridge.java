package com.chethan616.artefact.rustui;

import android.view.DragEvent;
import android.view.DragAndDropPermissions;
import android.content.ClipDescription;
import android.content.ClipData;
import android.content.ComponentName;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.util.Log;
import android.webkit.MimeTypeMap;
import android.widget.Toast;

import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.content.FileProvider;
import androidx.core.content.IntentCompat;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Documents in and out of the app: files other apps share or open with Artefact, the system
 * file picker, and handing a document on (share, open with, Downloads, print). Files that go out
 * are staged by Rust in {@code files/share/}; files that come in are copied into
 * {@code files/Documents/} (digital IDs into {@code files/ids/}) and their paths go to Rust
 * through {@link #nativeFiles}.
 */
final class DocBridge {
    private static final String TAG = "DocBridge";

    /** Files that came in: {@code purpose} is {@code open} or {@code id}; {@code lines} one {@code path\tname} per line. */
    static native void nativeFiles(String purpose, String lines);

    /** The types Artefact opens (the share target's and the picker's). */
    static final String[] DOC_TYPES = {
        "application/pdf", "image/jpeg", "image/png",
        "application/msword",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/vnd.oasis.opendocument.text", "application/rtf", "text/rtf",
        "application/vnd.ms-powerpoint",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "application/vnd.ms-excel",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "application/vnd.oasis.opendocument.spreadsheet",
        "text/csv", "text/comma-separated-values", "text/plain", "text/markdown",
    };
    /**
     * The most a document coming in may be (a provider that never stops sending must not fill the
     * phone). Generous for scanned books; the folder scan keeps its own, smaller, limit.
     */
    static final long MAX_IN = 1024L * 1024 * 1024;

    /** Digital IDs: .p12 and .pfx have no type most file managers know. */
    private static final String[] ID_TYPES = {"application/x-pkcs12", "application/pkcs12", "application/octet-stream"};

    private final AppCompatActivity activity;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ActivityResultLauncher<String[]> picker;
    /** What the picker that is open is for. */
    private String picking = "open";

    private final ActivityResultLauncher<Uri> treePicker;
    /** Save as: the system's "create document" screen (any type, so a plain activity result). */
    private final ActivityResultLauncher<Intent> creator;
    /** The staged file Save as writes, while its screen is open. */
    private File saving;

    DocBridge(AppCompatActivity activity) {
        this.activity = activity;
        treePicker = activity.registerForActivityResult(new ActivityResultContracts.OpenDocumentTree(), this::treePicked);
        picker = activity.registerForActivityResult(new ActivityResultContracts.OpenMultipleDocuments(), this::picked);
        creator = activity.registerForActivityResult(new ActivityResultContracts.StartActivityForResult(), r -> {
            File file = saving;
            saving = null;
            Uri target = r.getData() == null ? null : r.getData().getData();
            if (file == null || target == null || r.getResultCode() != android.app.Activity.RESULT_OK) {
                return;
            }
            writer.execute(() -> {
                try (InputStream in = new FileInputStream(file);
                     OutputStream out = activity.getContentResolver().openOutputStream(target, "wt")) {
                    if (out == null) {
                        throw new IllegalStateException("no stream");
                    }
                    byte[] buf = new byte[65536];
                    for (int n; (n = in.read(buf)) > 0; ) {
                        out.write(buf, 0, n);
                    }
                    toast("Saved as " + safe(displayName(target)));
                } catch (Exception e) {
                    Log.w(TAG, "save as", e);
                    toast("Couldn’t save the file there.");
                }
            });
        });
    }

    /**
     * The update from the Kotlin app, once: its working copies are tied to the documents they came
     * from ({@code pairs}: {@code path TAB uri} lines), and the documents of its Recent with no copy
     * left ({@code uris}, one per line) are copied in again with the access Android kept for the
     * package. Those go to Rust as {@code kotlin-recent}. Nothing is shown.
     */
    void kotlinImport(String pairs, String uris) {
        new Thread(() -> {
            if (pairs != null) {
                for (String line : pairs.split("\n")) {
                    int tab = line.indexOf('\t');
                    if (tab > 0) {
                        try {
                            remember(new File(line.substring(0, tab)), Uri.parse(line.substring(tab + 1)));
                        } catch (Exception e) {
                            Log.w(TAG, "kotlin tie", e);
                        }
                    }
                }
            }
            List<Uri> list = new ArrayList<>();
            if (uris != null) {
                for (String u : uris.split("\n")) {
                    if (!u.trim().isEmpty()) {
                        list.add(Uri.parse(u.trim()));
                    }
                }
            }
            if (list.isEmpty()) {
                return;
            }
            StringBuilder lines = new StringBuilder();
            for (String[] g : copyIn(trusted(list), docsDir())) {
                lines.append(g[0]).append('\t').append(g[1]).append('\n');
            }
            send("kotlin-recent", lines.toString());
        }, "kotlin-import").start();
    }

    /** Save as: the system lets the person choose where and under what name. */
    void saveAs(String path, String name, String mime) {
        File file = shared(path);
        if (file == null) {
            Log.w(TAG, "save as: not a shared file: " + path);
            toast("The file couldn’t be read.");
            return;
        }
        String display = name == null || name.isEmpty() ? file.getName() : safe(name);
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(mimeOf(display, mime))
                .putExtra(Intent.EXTRA_TITLE, display);
        saving = file;
        try {
            creator.launch(intent);
        } catch (Exception e) {
            saving = null;
            Log.w(TAG, "save as", e);
            toast("No app on this phone can do that.");
        }
    }

    // ----- coming in -----

    /** The documents an intent carries (shared, or opened with Artefact), else empty. */
    static List<Uri> uris(Intent intent) {
        List<Uri> out = new ArrayList<>();
        if (intent == null || intent.getAction() == null) {
            return out;
        }
        try {
            switch (intent.getAction()) {
                case Intent.ACTION_VIEW:
                    if (intent.getData() != null) {
                        out.add(intent.getData());
                    }
                    break;
                case Intent.ACTION_SEND: {
                    Uri u = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri.class);
                    if (u != null) {
                        out.add(u);
                    }
                    break;
                }
                case Intent.ACTION_SEND_MULTIPLE: {
                    ArrayList<Uri> list = IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri.class);
                    if (list != null) {
                        out.addAll(list);
                    }
                    break;
                }
                default:
                    break;
            }
        } catch (Exception e) {
            Log.w(TAG, "uris", e);
        }
        return out;
    }

    /**
     * What another app hands over, kept to what can safely be read on its behalf: content addresses of
     * other apps. A {@code file://} address is read with the app's own rights (it has no storage
     * permission, so it could only reach the app's own private files: its notes, IDs, settings), and
     * one of the app's own providers would hand back the app's own files; both are dropped.
     */
    private List<Uri> trusted(List<Uri> in) {
        List<Uri> out = new ArrayList<>();
        String own = activity.getPackageName();
        for (Uri u : in) {
            String authority = u == null ? null : u.getAuthority();
            if (u == null || !"content".equals(u.getScheme()) || authority == null
                    || authority.equals(own) || authority.startsWith(own + ".")) {
                Log.w(TAG, "not taken in: " + u);
                continue;
            }
            out.add(u);
        }
        return out;
    }

    /**
     * At the start: copies what the intent carries into the app and puts the first file on the
     * intent as {@code RUST_GLASS_ARTEFACT_OPEN}, which the library hands to Rust. Must run before
     * {@code super.onCreate}.
     */
    void prepareStart(Intent intent) {
        rememberHandOff(intent);
        if (intent == null || intent.hasExtra("RUST_GLASS_ARTEFACT_OPEN")) {
            return;
        }
        List<Uri> uris = trusted(uris(intent));
        if (uris.isEmpty()) {
            return;
        }
        List<String[]> got = copyIn(uris, docsDir());
        if (!got.isEmpty()) {
            intent.putExtra("RUST_GLASS_ARTEFACT_OPEN", got.get(0)[0]);
            intent.putExtra("RUST_GLASS_ARTEFACT_OPEN_NAME", got.get(0)[1]);
        }
    }

    /** An intent while the app runs (the activity is singleTask): the file opens in the running app. */
    void newIntent(Intent intent) {
        if (intent == null) {
            return;
        }
        rememberHandOff(intent);
        String path = intent.getStringExtra("RUST_GLASS_ARTEFACT_OPEN");
        if (path != null && !path.isEmpty()) {
            String name = intent.getStringExtra("RUST_GLASS_ARTEFACT_OPEN_NAME");
            send("open", path + "\t" + (name == null ? new File(path).getName() : name) + "\n");
            return;
        }
        List<Uri> uris = trusted(uris(intent));
        if (uris.isEmpty()) {
            return;
        }
        new Thread(() -> report("open", copyIn(uris, docsDir())), "open-with").start();
    }

    /**
     * Files dragged here from another app (split screen, a pop-up window): copied in and opened.
     * The permission to read them lasts until the copy is done.
     */
    boolean drag(DragEvent event) {
        ClipData clip = event.getClipData();
        if (event.getAction() == DragEvent.ACTION_DRAG_STARTED) {
            // Only what has a file behind it; a dragged word is not ours.
            ClipDescription what = event.getClipDescription();
            return what != null && event.getLocalState() == null && !what.hasMimeType("text/plain");
        }
        if (event.getAction() != DragEvent.ACTION_DROP || clip == null) {
            return true;
        }
        List<Uri> uris = new ArrayList<>();
        for (int i = 0; i < clip.getItemCount(); i++) {
            Uri uri = clip.getItemAt(i).getUri();
            if (uri != null && "content".equals(uri.getScheme())) {
                uris.add(uri);
            }
        }
        if (uris.isEmpty()) {
            return false;
        }
        DragAndDropPermissions held = activity.requestDragAndDropPermissions(event);
        new Thread(() -> {
            report("open", copyIn(uris, docsDir()));
            if (held != null) {
                held.release();
            }
        }, "drop").start();
        return true;
    }

    /**
     * The system file picker: {@code purpose} {@code open} (documents, into the library), {@code id}
     * (a digital ID) or any other tag (copied into {@code files/picked/}); {@code types} MIME types
     * separated by commas, or none for the purpose's own.
     */
    void pick(String purpose, String types) {
        picking = purpose == null || purpose.isEmpty() ? "open" : purpose;
        String[] mimes = types != null && !types.trim().isEmpty() ? types.split(",")
                : "id".equals(picking) ? ID_TYPES : DOC_TYPES;
        try {
            picker.launch(mimes);
        } catch (android.content.ActivityNotFoundException e) {
            // No document provider answers (a phone with the Files app taken out).
            Log.w(TAG, "pick", e);
            toast("No app on this phone can do that.");
            send(picking, "");
        } catch (SecurityException e) {
            Log.w(TAG, "pick", e);
            toast("Android didn\u2019t allow that.");
            send(picking, "");
        } catch (Exception e) {
            Log.w(TAG, "pick", e);
            toast("No app on this phone can do that.");
            send(picking, "");
        }
    }

    /**
     * Pictures the photo picker came back with, for {@code purpose}: copied into
     * {@code files/picked/} and handed to Rust as files are (none: cancelled).
     */
    void deliver(String purpose, List<Uri> uris) {
        if (uris == null || uris.isEmpty()) {
            send(purpose, "");
            return;
        }
        File dir = new File(activity.getFilesDir(), "picked");
        new Thread(() -> report(purpose, copyIn(uris, dir)), "pick-photos").start();
    }

    private void picked(List<Uri> uris) {
        String purpose = picking;
        if (uris == null || uris.isEmpty()) {
            send(purpose, "");
            return;
        }
        File dir = "id".equals(purpose) ? new File(activity.getFilesDir(), "ids")
                : "tab-private".equals(purpose) ? new File(activity.getCacheDir(), "artefact-incognito")
                : "open".equals(purpose) || "tab".equals(purpose) || "add-files".equals(purpose) ? docsDir() : new File(activity.getFilesDir(), "picked");
        new Thread(() -> report(purpose, copyIn(uris, dir)), "pick-file").start();
    }

    private void report(String purpose, List<String[]> got) {
        StringBuilder lines = new StringBuilder();
        for (String[] g : got) {
            lines.append(g[0]).append('\t').append(g[1]).append('\n');
        }
        if (got.isEmpty()) {
            toast("The file couldn’t be read.");
        }
        send(purpose, lines.toString());
    }

    /** Hands Rust the lines for {@code purpose} (also HostBridge's answers: the camera, the lock prompt). */
    void send(String purpose, String lines) {
        try {
            nativeFiles(purpose, lines);
        } catch (UnsatisfiedLinkError notYet) {
            Log.w(TAG, "the library is not up");
        }
    }

    private File docsDir() {
        return new File(activity.getFilesDir(), "Documents");
    }

    /** Copies each document into {@code dir} (the same file again is not copied twice): {path, name} each. */
    private List<String[]> copyIn(List<Uri> uris, File dir) {
        List<String[]> out = new ArrayList<>();
        //noinspection ResultOfMethodCallIgnored
        dir.mkdirs();
        for (Uri uri : uris) {
            try {
                String name = safe(displayName(uri));
                long size = size(uri);
                File target = new File(dir, name);
                // A Markdown file opened again takes the original's words, not the old copy's.
                boolean again = uri.toString().equals(sources().getString(target.getAbsolutePath(), null));
                if (!again) {
                    if (target.isFile() && size >= 0 && target.length() == size) {
                        remember(target, uri);
                        out.add(new String[] {target.getAbsolutePath(), name});
                        continue;
                    }
                    target = free(dir, name);
                }
                if (size > MAX_IN) {
                    Log.w(TAG, "too large: " + size);
                    continue;
                }
                File part = new File(dir, "." + target.getName() + ".part");
                boolean whole = true;
                try (InputStream in = activity.getContentResolver().openInputStream(uri);
                     OutputStream o = new FileOutputStream(part)) {
                    if (in == null) {
                        continue;
                    }
                    byte[] buf = new byte[65536];
                    long total = 0;
                    for (int n; (n = in.read(buf)) > 0; ) {
                        total += n;
                        if (total > MAX_IN) {
                            // More than it said, or more than any document: not kept.
                            whole = false;
                            break;
                        }
                        o.write(buf, 0, n);
                    }
                }
                if (!whole) {
                    //noinspection ResultOfMethodCallIgnored
                    part.delete();
                    Log.w(TAG, "too large: " + uri);
                    continue;
                }
                if (!part.renameTo(target)) {
                    //noinspection ResultOfMethodCallIgnored
                    part.delete();
                    continue;
                }
                remember(target, uri);
                out.add(new String[] {target.getAbsolutePath(), target.getName()});
            } catch (Exception e) {
                Log.w(TAG, "copy " + uri, e);
            }
        }
        return out;
    }

    // ----- folders of the phone -----

    private static final int FOLDER_DEPTH = 4;
    private static final int FOLDER_FILES = 200;
    private static final long FOLDER_FILE_BYTES = 50L * 1024 * 1024;
    private static final String FOLDER_KINDS =
            ".pdf .doc .docx .odt .rtf .ppt .pptx .xls .xlsx .ods .csv .txt .md .markdown .jpg .jpeg .png ";

    void pickFolder() {
        try {
            treePicker.launch(null);
        } catch (Exception e) {
            Log.w(TAG, "pick folder", e);
            toast("No app on this phone can do that.");
        }
    }

    private void treePicked(Uri tree) {
        if (tree == null) {
            return;
        }
        try {
            activity.getContentResolver().takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } catch (SecurityException e) {
            Log.w(TAG, "keep folder", e);
        }
        // Copying a folder takes a while: say that it has begun.
        toast("Adding " + folderName(tree) + "\u2026");
        scanFolders();
    }

    private List<Uri> trees() {
        List<Uri> out = new ArrayList<>();
        for (android.content.UriPermission p : activity.getContentResolver().getPersistedUriPermissions()) {
            if (p.isReadPermission() && android.provider.DocumentsContract.isTreeUri(p.getUri())) {
                out.add(p.getUri());
            }
        }
        return out;
    }

    private String folderName(Uri tree) {
        String id = android.provider.DocumentsContract.getTreeDocumentId(tree);
        String name = displayName(android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, id));
        return safe(name);
    }

    void removeFolder(String name) {
        for (Uri tree : trees()) {
            if (folderName(tree).equals(name)) {
                try {
                    activity.getContentResolver().releasePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION);
                } catch (SecurityException e) {
                    Log.w(TAG, "drop folder", e);
                }
            }
        }
        scanFolders();
    }

    /**
     * Copies the documents of every added folder into {@code files/device/<folder>/} and tells Rust
     * what is there, a line {@code path TAB folder} each. Copies gone from their folder are deleted.
     */
    void scanFolders() {
        new Thread(() -> {
            synchronized (DocBridge.this) {
                File root = new File(activity.getFilesDir(), "device");
                StringBuilder lines = new StringBuilder();
                java.util.Set<File> kept = new java.util.HashSet<>();
                for (Uri tree : trees()) {
                    try {
                        String folder = folderName(tree);
                        File dir = new File(root, folder);
                        //noinspection ResultOfMethodCallIgnored
                        dir.mkdirs();
                        walk(tree, android.provider.DocumentsContract.getTreeDocumentId(tree), dir, folder, 0, kept, lines);
                    } catch (Exception e) {
                        Log.w(TAG, "scan " + tree, e);
                    }
                }
                File[] dirs = root.listFiles();
                if (dirs != null) {
                    for (File dir : dirs) {
                        File[] files = dir.listFiles();
                        int left = 0;
                        if (files != null) {
                            for (File f : files) {
                                if (kept.contains(f)) {
                                    left++;
                                } else if (!f.delete()) {
                                    left++;
                                }
                            }
                        }
                        if (left == 0) {
                            //noinspection ResultOfMethodCallIgnored
                            dir.delete();
                        }
                    }
                }
                send("device-folders", lines.toString());
            }
        }, "scan-folders").start();
    }

    private void walk(Uri tree, String parent, File dir, String folder, int depth, java.util.Set<File> kept,
            StringBuilder lines) {
        Uri children = android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, parent);
        String[] columns = {
            android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            android.provider.DocumentsContract.Document.COLUMN_MIME_TYPE,
            android.provider.DocumentsContract.Document.COLUMN_SIZE,
            android.provider.DocumentsContract.Document.COLUMN_LAST_MODIFIED,
        };
        try (android.database.Cursor c = activity.getContentResolver().query(children, columns, null, null, null)) {
            while (c != null && c.moveToNext() && kept.size() < FOLDER_FILES) {
                String id = c.getString(0);
                String name = safe(c.getString(1));
                if (android.provider.DocumentsContract.Document.MIME_TYPE_DIR.equals(c.getString(2))) {
                    if (depth < FOLDER_DEPTH && !name.startsWith(".")) {
                        walk(tree, id, dir, folder, depth + 1, kept, lines);
                    }
                    continue;
                }
                int dot = name.lastIndexOf('.');
                long size = c.getLong(3);
                if (dot < 0 || size > FOLDER_FILE_BYTES
                        || !FOLDER_KINDS.contains(name.substring(dot).toLowerCase(java.util.Locale.ROOT) + " ")) {
                    continue;
                }
                long modified = c.getLong(4);
                File target = new File(dir, name);
                if (kept.contains(target)) {
                    continue;
                }
                if (!target.isFile() || target.length() != size || (modified > 0 && target.lastModified() < modified)) {
                    File part = new File(dir, "." + name + ".part");
                    Uri doc = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, id);
                    try (InputStream in = activity.getContentResolver().openInputStream(doc);
                         OutputStream o = new FileOutputStream(part)) {
                        if (in == null) {
                            continue;
                        }
                        byte[] buf = new byte[65536];
                        for (int n; (n = in.read(buf)) > 0; ) {
                            o.write(buf, 0, n);
                        }
                    } catch (Exception e) {
                        Log.w(TAG, "copy " + name, e);
                        continue;
                    }
                    if (!part.renameTo(target)) {
                        continue;
                    }
                    if (modified > 0) {
                        //noinspection ResultOfMethodCallIgnored
                        target.setLastModified(modified);
                    }
                }
                kept.add(target);
                lines.append(target.getAbsolutePath()).append('\t').append(folder).append('\n');
            }
        }
    }

    // ----- writing a Markdown file back -----

    private SharedPreferences sources() {
        return activity.getSharedPreferences("sources", Context.MODE_PRIVATE);
    }

    private static boolean markdown(File file) {
        String n = file.getName().toLowerCase(java.util.Locale.ROOT);
        return n.endsWith(".md") || n.endsWith(".markdown");
    }

    /**
     * Ties the app's copy to the document another app lent it, so saving the copy writes the
     * document back (as the Kotlin app's {@code writeBack}): Markdown always (its editor saves
     * back), any other document only when the lender lets the app write to it. A read-only
     * lender (a chat app, the media picker) keeps its file; the changes stay in Artefact's copy.
     */
    private void remember(File copy, Uri source) {
        if (!"content".equals(source.getScheme())) {
            return;
        }
        boolean md = markdown(copy);
        try {
            activity.getContentResolver().takePersistableUriPermission(source,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        } catch (SecurityException notOffered) {
            // The grant lasts as long as the activity; saving back works until then.
        }
        if (!md && !canWrite(source)) {
            sources().edit().remove(copy.getAbsolutePath()).apply();
            return;
        }
        sources().edit().putString(copy.getAbsolutePath(), source.toString())
                .putLong("written:" + copy.getAbsolutePath(), copy.lastModified()).apply();
    }

    /** Whether the app may write to {@code uri} (Kotlin {@code DocumentFiles.canWrite}). */
    private boolean canWrite(Uri uri) {
        try {
            if (android.provider.DocumentsContract.isDocumentUri(activity, uri)) {
                try (Cursor c = activity.getContentResolver().query(uri,
                        new String[] {android.provider.DocumentsContract.Document.COLUMN_FLAGS}, null, null, null)) {
                    if (c != null && c.moveToFirst() && !c.isNull(0)
                            && (c.getInt(0) & android.provider.DocumentsContract.Document.FLAG_SUPPORTS_WRITE) == 0) {
                        return false;
                    }
                }
            }
            for (android.content.UriPermission p : activity.getContentResolver().getPersistedUriPermissions()) {
                if (p.getUri().equals(uri) && p.isWritePermission()) {
                    return true;
                }
            }
            ParcelFileDescriptor fd = activity.getContentResolver().openFileDescriptor(uri, "wa");
            if (fd != null) {
                fd.close();
                return true;
            }
        } catch (Exception ignored) {
            // Not writable.
        }
        return false;
    }

    /** Quick Preview hands over its copy and the address it was made from. */
    private void rememberHandOff(Intent intent) {
        if (intent == null) {
            return;
        }
        String copy = intent.getStringExtra("RUST_GLASS_ARTEFACT_OPEN");
        String source = intent.getStringExtra("RUST_GLASS_ARTEFACT_SOURCE");
        if (copy != null && source != null) {
            remember(new File(copy), Uri.parse(source));
        }
    }

    private final ExecutorService writer = Executors.newSingleThreadExecutor();

    /** The saved copy at {@code path} into the document it came from, when Android allows it. */
    void saveBack(String path) {
        if (path == null) {
            return;
        }
        String source = sources().getString(path, null);
        if (source == null) {
            return;
        }
        writer.execute(() -> writeBack(path, source, true));
    }

    /**
     * Writes the copy over its lender's document. When that is refused, the copy is no longer tied
     * to it (so opening the document again never replaces the changes kept in the copy) and the
     * person is told where the changes are, once.
     */
    private void writeBack(String path, String source, boolean say) {
        File copy = new File(path);
        if (!copy.isFile()) {
            sources().edit().remove(path).remove("written:" + path).apply();
            return;
        }
        long stamp = copy.lastModified();
        try (InputStream in = new FileInputStream(copy);
             OutputStream out = activity.getContentResolver().openOutputStream(Uri.parse(source), "wt")) {
            if (out == null) {
                throw new IllegalStateException("no stream");
            }
            byte[] buf = new byte[65536];
            for (int n; (n = in.read(buf)) > 0; ) {
                out.write(buf, 0, n);
            }
            sources().edit().putLong("written:" + path, stamp).apply();
        } catch (Exception e) {
            Log.w(TAG, "save back", e);
            sources().edit().remove(path).remove("written:" + path).apply();
            if (say) {
                toast("Saved in Artefact. The original file couldn’t be changed.");
            }
        }
    }

    /**
     * The app is stopping: every lent document whose copy changed since it was last written back
     * goes back now (the saves made as the app left may land a moment after this is called).
     */
    void sweepBack() {
        writer.execute(() -> {
            try {
                Thread.sleep(1500);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            for (java.util.Map.Entry<String, ?> e : sources().getAll().entrySet()) {
                String path = e.getKey();
                if (path.startsWith("written:") || !(e.getValue() instanceof String)) {
                    continue;
                }
                File copy = new File(path);
                long written = sources().getLong("written:" + path, 0);
                if (copy.isFile() && copy.lastModified() > written) {
                    writeBack(path, (String) e.getValue(), false);
                }
            }
        });
    }

    private String displayName(Uri uri) {
        if ("content".equals(uri.getScheme())) {
            try (Cursor c = activity.getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst() && !c.isNull(0)) {
                    return c.getString(0);
                }
            } catch (Exception ignored) {
                // The path's last part.
            }
        }
        String last = uri.getLastPathSegment();
        if (last == null || last.isEmpty()) {
            last = "Document";
        }
        if (last.indexOf('.') < 0) {
            String type = activity.getContentResolver().getType(uri);
            String ext = type == null ? null : MimeTypeMap.getSingleton().getExtensionFromMimeType(type);
            if (ext != null) {
                last = last + "." + ext;
            }
        }
        return last;
    }

    private long size(Uri uri) {
        if (!"content".equals(uri.getScheme())) {
            return -1;
        }
        try (Cursor c = activity.getContentResolver().query(uri, new String[] {OpenableColumns.SIZE}, null, null, null)) {
            if (c != null && c.moveToFirst() && !c.isNull(0)) {
                return c.getLong(0);
            }
        } catch (Exception ignored) {
            // Unknown.
        }
        return -1;
    }

    private static String safe(String name) {
        String s = (name == null ? "" : name).replaceAll("[\\\\/:*?\"<>|\\x00-\\x1f\\x7f\\u2028\\u2029]", " ").trim();
        // No hidden names, and never "." or "..": every leading dot goes.
        while (s.startsWith(".")) {
            s = s.substring(1).trim();
        }
        // A name longer than the file system allows (255 bytes) would fail the copy: the stem is cut,
        // a whole character at a time, the extension kept.
        java.nio.charset.Charset utf8 = java.nio.charset.StandardCharsets.UTF_8;
        if (s.getBytes(utf8).length > 200) {
            int dot = s.lastIndexOf('.');
            String ext = dot > 0 && s.length() - dot <= 10 ? s.substring(dot) : "";
            String stem = s.substring(0, s.length() - ext.length());
            while (!stem.isEmpty() && (stem + ext).getBytes(utf8).length > 200) {
                stem = stem.substring(0, stem.offsetByCodePoints(stem.length(), -1));
            }
            s = stem.trim() + ext;
        }
        return s.isEmpty() ? "Document" : s;
    }

    /** {@code name}, or {@code name (2)} and so on when it is taken. */
    private static File free(File dir, String name) {
        File f = new File(dir, name);
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        String ext = dot > 0 ? name.substring(dot) : "";
        for (int n = 2; f.exists() && n < 1000; n++) {
            f = new File(dir, stem + " (" + n + ")" + ext);
        }
        return f;
    }

    // ----- going out -----

    /** The file, when it is in files/share/ and exists. */
    File shared(String path) {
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

    static String mimeOf(String name, String given) {
        if (given != null && !given.isEmpty()) {
            return given;
        }
        int dot = name.lastIndexOf('.');
        String ext = dot >= 0 ? name.substring(dot + 1).toLowerCase() : "";
        if (ext.equals("md")) {
            return "text/markdown";
        }
        String m = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return m == null ? "application/octet-stream" : m;
    }

    private Uri provided(File file) {
        return FileProvider.getUriForFile(activity, activity.getPackageName() + ".share", file);
    }

    private ComponentName[] ourselves() {
        String pkg = activity.getPackageName();
        return new ComponentName[] {
            new ComponentName(pkg, ArtefactActivity.class.getName()),
            new ComponentName(pkg, "com.chethan616.clearpdf.preview.QuickPreviewActivity"),
        };
    }

    /** Open with: the apps that view this type, Artefact left out. */
    void openWith(String path, String mime) {
        File file = shared(path);
        if (file == null) {
            Log.w(TAG, "with: not a shared file: " + path);
            return;
        }
        Uri uri = provided(file);
        Intent view = new Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, mimeOf(file.getName(), mime))
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        view.setClipData(ClipData.newRawUri(file.getName(), uri));
        Intent chooser = Intent.createChooser(view, null);
        chooser.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, ourselves());
        try {
            activity.startActivity(chooser);
        } catch (Exception e) {
            toast("No app here opens this file.");
        }
    }

    /** Downloads through MediaStore (no permission from Android 10 on), under a free name. */
    void download(String path, String name, String mime) {
        File file = shared(path);
        if (file == null) {
            Log.w(TAG, "download: not a shared file: " + path);
            toast("Couldn’t save to Downloads.");
            return;
        }
        String display = name == null || name.isEmpty() ? file.getName() : safe(name);
        String type = mimeOf(display, mime);
        new Thread(() -> {
            Uri target = null;
            File source = file;
            String shown = display;
            String shownType = type;
            File encoded = null;
            // A voice note leaves as .m4a: its WAV recording is encoded first (AudioExport), or
            // saved as the .wav it is when this phone can't encode it.
            if (display.toLowerCase(java.util.Locale.ROOT).endsWith(".m4a") && AudioExport.isWav(file)) {
                File m4a = new File(activity.getCacheDir(), "export-" + System.nanoTime() + ".m4a");
                if (AudioExport.wavToM4a(file, m4a)) {
                    encoded = m4a;
                    source = m4a;
                } else {
                    shown = display.substring(0, display.length() - 4) + ".wav";
                    shownType = "audio/wav";
                    toast("This phone can’t make an .m4a: the recording is saved as a WAV.");
                }
            }
            try {
                ContentValues values = new ContentValues();
                values.put(MediaStore.MediaColumns.DISPLAY_NAME, shown);
                values.put(MediaStore.MediaColumns.MIME_TYPE, shownType);
                values.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS);
                values.put(MediaStore.MediaColumns.IS_PENDING, 1);
                target = activity.getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
                if (target == null) {
                    throw new IllegalStateException("no row");
                }
                try (InputStream in = new FileInputStream(source);
                     OutputStream out = activity.getContentResolver().openOutputStream(target)) {
                    byte[] buf = new byte[65536];
                    for (int n; (n = in.read(buf)) > 0; ) {
                        out.write(buf, 0, n);
                    }
                }
                values.clear();
                values.put(MediaStore.MediaColumns.IS_PENDING, 0);
                activity.getContentResolver().update(target, values, null, null);
            } catch (Exception e) {
                Log.w(TAG, "download", e);
                if (target != null) {
                    try {
                        activity.getContentResolver().delete(target, null, null);
                    } catch (Exception ignored) {
                        // Left pending; the system cleans it up.
                    }
                }
                toast("Couldn’t save to Downloads.");
            } finally {
                if (encoded != null) {
                    //noinspection ResultOfMethodCallIgnored
                    encoded.delete();
                }
            }
        }, "download").start();
    }

    /** The system's print dialog with the PDF. */
    void print(String path, String name) {
        File file = shared(path);
        if (file == null) {
            Log.w(TAG, "print: not a shared file: " + path);
            return;
        }
        PrintManager pm = activity.getSystemService(PrintManager.class);
        if (pm == null) {
            toast("Printing isn’t available on this device.");
            return;
        }
        String job = name == null || name.isEmpty() ? file.getName() : name;
        pm.print(job, new PrintDocumentAdapter() {
            @Override
            public void onLayout(PrintAttributes old, PrintAttributes now, CancellationSignal cancel,
                                 LayoutResultCallback callback, Bundle extras) {
                if (cancel != null && cancel.isCanceled()) {
                    callback.onLayoutCancelled();
                    return;
                }
                callback.onLayoutFinished(new PrintDocumentInfo.Builder(job)
                        .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), old == null || !old.equals(now));
            }

            @Override
            public void onWrite(PageRange[] pages, ParcelFileDescriptor destination, CancellationSignal cancel,
                                WriteResultCallback callback) {
                try (InputStream in = new FileInputStream(file);
                     OutputStream out = new FileOutputStream(destination.getFileDescriptor())) {
                    byte[] buf = new byte[65536];
                    for (int n; (n = in.read(buf)) > 0; ) {
                        if (cancel != null && cancel.isCanceled()) {
                            callback.onWriteCancelled();
                            return;
                        }
                        out.write(buf, 0, n);
                    }
                    callback.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
                } catch (Exception e) {
                    callback.onWriteFailed(e.getMessage());
                }
            }
        }, null);
    }

    private void toast(String text) {
        main.post(() -> Toast.makeText(activity, text, Toast.LENGTH_SHORT).show());
    }
}
