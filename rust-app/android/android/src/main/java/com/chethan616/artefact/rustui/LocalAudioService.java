package com.chethan616.artefact.rustui;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.BitmapFactory;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.IBinder;

/**
 * Voice notes go on playing with Artefact in the background (the Kotlin app's LocalAudioService):
 * a foreground service of the media playback type with a media session and Play or Pause and Stop.
 * The player itself is {@link VoiceBridge}'s; the buttons go to it, and it tells Rust.
 */
public final class LocalAudioService extends Service {
    private static final String CHANNEL = "localAudio";
    private static final int NOTIFICATION = 8;
    static final String ACTION_PLAY = "com.chethan616.artefact.audio.PLAY";
    static final String ACTION_PAUSE = "com.chethan616.artefact.audio.PAUSE";
    static final String ACTION_STOP = "com.chethan616.artefact.audio.STOP";
    static final String ACTION_PREVIOUS = "com.chethan616.artefact.audio.PREVIOUS";
    static final String ACTION_NEXT = "com.chethan616.artefact.audio.NEXT";
    static final String ACTION_LOOP = "com.chethan616.artefact.audio.LOOP";
    private static final String EXTRA_TITLE = "title";
    private static final String EXTRA_PLAYING = "playing";

    private static String lastTitle = "Voice note";
    private static boolean lastPlaying;
    /** The notification is up: the player is not paused when the activity leaves the front. */
    static volatile boolean running;
    /** The note plays again when it ends (the notification's Loop button, or the player's). */
    static volatile boolean looping;

    private MediaSession session;

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            NotificationChannel c = new NotificationChannel(CHANNEL, "Audio", NotificationManager.IMPORTANCE_LOW);
            c.setShowBadge(false);
            nm.createNotificationChannel(c);
        }
        session = new MediaSession(this, "Artefact local audio");
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                VoiceBridge.notePlayer("play");
            }

            @Override
            public void onPause() {
                VoiceBridge.notePlayer("pause");
            }

            @Override
            public void onStop() {
                VoiceBridge.notePlayer("stop");
            }

            @Override
            public void onSkipToPrevious() {
                VoiceBridge.notePlayer("previous");
            }

            @Override
            public void onSkipToNext() {
                VoiceBridge.notePlayer("next");
            }
        });
        session.setActive(true);
        running = true;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (ACTION_PLAY.equals(action)) {
            VoiceBridge.notePlayer("play");
        } else if (ACTION_PAUSE.equals(action)) {
            VoiceBridge.notePlayer("pause");
        } else if (ACTION_PREVIOUS.equals(action)) {
            VoiceBridge.notePlayer("previous");
        } else if (ACTION_NEXT.equals(action)) {
            VoiceBridge.notePlayer("next");
        } else if (ACTION_LOOP.equals(action)) {
            VoiceBridge.notePlayer("loop");
        } else if (ACTION_STOP.equals(action)) {
            VoiceBridge.notePlayer("stop");
            running = false;
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
            return START_NOT_STICKY;
        }
        String title = intent != null && intent.getStringExtra(EXTRA_TITLE) != null ? intent.getStringExtra(EXTRA_TITLE) : lastTitle;
        if (title == null || title.trim().isEmpty()) {
            title = "Voice note";
        }
        boolean playing = intent != null && intent.hasExtra(EXTRA_PLAYING) ? intent.getBooleanExtra(EXTRA_PLAYING, lastPlaying) : lastPlaying;
        lastTitle = title;
        lastPlaying = playing;
        session.setMetadata(new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, "Artefact")
                .build());
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                        | PlaybackState.ACTION_STOP | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SKIP_TO_NEXT)
                .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        PlaybackState.PLAYBACK_POSITION_UNKNOWN, 1f)
                .build());
        try {
            startForeground(NOTIFICATION, notification(title, playing), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } catch (Exception e) {
            // Not allowed from the background (Android 12+): the note pauses with the app.
            running = false;
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private PendingIntent service(String action) {
        return PendingIntent.getService(this, action.hashCode(), new Intent(this, LocalAudioService.class).setAction(action),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private Notification.Action action(int icon, String label, String action) {
        return new Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon), label, service(action)).build();
    }

    private Notification notification(String title, boolean playing) {
        PendingIntent open = PendingIntent.getActivity(this, 1,
                new Intent(this, ArtefactActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_stat_read_aloud)
                .setContentTitle(title)
                .setContentText((playing ? "Playing" : "Paused") + (looping ? " · looping" : ""))
                .setLargeIcon(BitmapFactory.decodeResource(getResources(), R.mipmap.ic_launcher))
                .setCategory(Notification.CATEGORY_TRANSPORT)
                .setColor(0xFF1683FF)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setContentIntent(open)
                .setOngoing(playing)
                .setDeleteIntent(service(ACTION_STOP))
                .addAction(action(android.R.drawable.ic_media_previous, "Previous", ACTION_PREVIOUS))
                .addAction(playing
                        ? action(android.R.drawable.ic_media_pause, "Pause", ACTION_PAUSE)
                        : action(android.R.drawable.ic_media_play, "Play", ACTION_PLAY))
                .addAction(action(android.R.drawable.ic_media_next, "Next", ACTION_NEXT))
                .addAction(action(android.R.drawable.ic_menu_rotate, looping ? "Loop on" : "Loop off", ACTION_LOOP))
                .addAction(action(android.R.drawable.ic_menu_close_clear_cancel, "Stop", ACTION_STOP))
                .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2))
                .build();
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        // Swiped away from Recents: the note stops with the app.
        VoiceBridge.notePlayer("stop");
        running = false;
        stopSelf();
        super.onTaskRemoved(rootIntent);
    }

    @Override
    public void onDestroy() {
        running = false;
        if (session != null) {
            session.release();
            session = null;
        }
        super.onDestroy();
    }

    /** Shows or updates the notification (starting the service the first time). */
    static void show(Context context, String title, boolean playing) {
        Intent i = new Intent(context, LocalAudioService.class).putExtra(EXTRA_PLAYING, playing);
        if (title != null) {
            i.putExtra(EXTRA_TITLE, title);
        }
        try {
            context.startForegroundService(i);
            running = true;
        } catch (Exception ignored) {
            // From the background the system may refuse it.
        }
    }

    static void hide(Context context) {
        if (!running) {
            return;
        }
        running = false;
        context.stopService(new Intent(context, LocalAudioService.class));
    }
}
