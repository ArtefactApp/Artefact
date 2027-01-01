package com.chethan616.artefact.rustui;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.util.Log;

import org.json.JSONObject;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.concurrent.TimeUnit;

/**
 * Empties Recently Deleted once a day while the app is closed (the Kotlin app's TrashCleanup): a
 * file whose 30 days are over goes for good. The Rust app keeps each deleted file in
 * {@code files/Recently Deleted/<id>/} with {@code entry.json} ({@code expires}, Unix seconds) and
 * the file itself; the app does the same when it lists them (see backend/library.rs).
 */
public final class TrashCleanup extends JobService {
    private static final String TAG = "TrashCleanup";
    private static final int JOB_ID = 287;

    private Thread work;

    @Override
    public boolean onStartJob(JobParameters params) {
        work = new Thread(() -> {
            boolean ok = true;
            try {
                purge(new File(getFilesDir(), "Recently Deleted"));
            } catch (Exception e) {
                Log.w(TAG, "purge", e);
                ok = false;
            }
            jobFinished(params, !ok);
        }, "trash-cleanup");
        work.start();
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters params) {
        Thread t = work;
        if (t != null) {
            t.interrupt();
        }
        return true;
    }

    /** Deletes the entries of {@code trash} whose time is over (or that cannot be read). */
    static void purge(File trash) {
        File[] entries = trash.listFiles();
        if (entries == null) {
            return;
        }
        long now = System.currentTimeMillis() / 1000L;
        for (File e : entries) {
            if (!e.isDirectory()) {
                continue;
            }
            long expires = -1;
            try {
                String text = new String(Files.readAllBytes(new File(e, "entry.json").toPath()), StandardCharsets.UTF_8);
                expires = new JSONObject(text).optLong("expires", -1);
            } catch (Exception ignored) {
                // Unreadable: it goes, as the app's own listing lets it go.
            }
            if (expires < 0 || expires <= now) {
                delete(e);
            }
        }
    }

    private static void delete(File f) {
        File[] inside = f.listFiles();
        if (inside != null) {
            for (File c : inside) {
                delete(c);
            }
        }
        //noinspection ResultOfMethodCallIgnored
        f.delete();
    }

    /** Puts the daily job in place, once (called when the app starts). */
    static void schedule(Context context) {
        try {
            JobScheduler scheduler = context.getSystemService(JobScheduler.class);
            if (scheduler == null || scheduler.getPendingJob(JOB_ID) != null) {
                return;
            }
            scheduler.schedule(new JobInfo.Builder(JOB_ID, new ComponentName(context, TrashCleanup.class))
                    .setPeriodic(TimeUnit.DAYS.toMillis(1))
                    .setRequiresDeviceIdle(false)
                    .setPersisted(false)
                    .build());
        } catch (Exception e) {
            Log.w(TAG, "schedule", e);
        }
    }
}
