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
 * Read aloud's media notification (the Kotlin app's ReadAloudService): a foreground service of
 * the media playback type, so the voice goes on with Artefact in the background, with a media
 * session and Back, Play or Pause, Forward and Stop. The buttons go to {@link VoiceBridge}.
 */
public final class ReadAloudService extends Service {
    private static final String CHANNEL = "readAloud";
    private static final int NOTIFICATION = 7;
    static final String ACTION_PLAY = "com.chethan616.artefact.readaloud.PLAY";
    static final String ACTION_PAUSE = "com.chethan616.artefact.readaloud.PAUSE";
    static final String ACTION_BACK = "com.chethan616.artefact.readaloud.BACK";
    static final String ACTION_FORWARD = "com.chethan616.artefact.readaloud.FORWARD";
    static final String ACTION_STOP = "com.chethan616.artefact.readaloud.STOP";
    private static final String EXTRA_TITLE = "title";
    private static final String EXTRA_PLAYING = "playing";

    private static String lastTitle = "";
    private static boolean lastPlaying;
    private boolean canSkip = true;
    /** The notification is up: the voice is not stopped when the activity leaves the front. */
    static volatile boolean running;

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
            NotificationChannel c = new NotificationChannel(CHANNEL, "Read aloud", NotificationManager.IMPORTANCE_LOW);
            c.setShowBadge(false);
            nm.createNotificationChannel(c);
        }
        session = new MediaSession(this, "Artefact read aloud");
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                VoiceBridge.media("play");
            }

            @Override
            public void onPause() {
                VoiceBridge.media("pause");
            }

            @Override
            public void onSkipToNext() {
                VoiceBridge.media("forward");
            }

            @Override
            public void onSkipToPrevious() {
                VoiceBridge.media("back");
            }

            @Override
            public void onFastForward() {
                VoiceBridge.media("forward");
            }

            @Override
            public void onRewind() {
                VoiceBridge.media("back");
            }

            @Override
            public void onStop() {
                VoiceBridge.media("stop");
            }
        });
        session.setActive(true);
        running = true;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (action != null) {
            switch (action) {
                case ACTION_PLAY:
                    VoiceBridge.media("play");
                    break;
                case ACTION_PAUSE:
                    VoiceBridge.media("pause");
                    break;
                case ACTION_BACK:
                    VoiceBridge.media("back");
                    break;
                case ACTION_FORWARD:
                    VoiceBridge.media("forward");
                    break;
                case ACTION_STOP:
                    VoiceBridge.media("stop");
                    running = false;
                    stopForeground(STOP_FOREGROUND_REMOVE);
                    stopSelf();
                    return START_NOT_STICKY;
                default:
                    break;
            }
        }
        String title = intent != null && intent.getStringExtra(EXTRA_TITLE) != null ? intent.getStringExtra(EXTRA_TITLE) : lastTitle;
        if (title == null || title.trim().isEmpty()) {
            title = "Artefact";
        }
        boolean playing = intent != null && intent.hasExtra(EXTRA_PLAYING) ? intent.getBooleanExtra(EXTRA_PLAYING, lastPlaying) : lastPlaying;
        lastTitle = title;
        lastPlaying = playing;
        if (intent != null) {
            canSkip = intent.getBooleanExtra("canSkip", canSkip);
        }
        session.setMetadata(new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, "Read aloud")
                .build());
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                        | PlaybackState.ACTION_STOP
                        | (canSkip ? PlaybackState.ACTION_REWIND | PlaybackState.ACTION_FAST_FORWARD : 0))
                .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        PlaybackState.PLAYBACK_POSITION_UNKNOWN, 1f)
                .build());
        Notification n = notification(title, playing);
        try {
            startForeground(NOTIFICATION, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } catch (Exception e) {
            // Not allowed from the background (Android 12+): the voice stops with the app.
            running = false;
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    private PendingIntent service(String action) {
        return PendingIntent.getService(this, action.hashCode(), new Intent(this, ReadAloudService.class).setAction(action),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private Notification.Action action(int icon, String label, String action) {
        return new Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon), label, service(action)).build();
    }

    private Notification notification(String title, boolean playing) {
        PendingIntent open = PendingIntent.getActivity(this, 0,
                new Intent(this, ArtefactActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_stat_read_aloud)
                .setContentTitle(title)
                .setContentText(playing ? "Reading aloud" : "Paused")
                .setLargeIcon(BitmapFactory.decodeResource(getResources(), R.mipmap.ic_launcher))
                .setCategory(Notification.CATEGORY_TRANSPORT)
                .setColor(0xFF1683FF)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setContentIntent(open)
                .setOngoing(playing)
                .setDeleteIntent(service(ACTION_STOP));
        if (canSkip) {
            builder.addAction(action(android.R.drawable.ic_media_rew, "Back", ACTION_BACK));
        }
        builder.addAction(playing
                        ? action(android.R.drawable.ic_media_pause, "Pause", ACTION_PAUSE)
                        : action(android.R.drawable.ic_media_play, "Play", ACTION_PLAY));
        if (canSkip) {
            builder.addAction(action(android.R.drawable.ic_media_ff, "Forward", ACTION_FORWARD));
        }
        return builder.addAction(action(android.R.drawable.ic_menu_close_clear_cancel, "Stop", ACTION_STOP))
                .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken())
                        .setShowActionsInCompactView(canSkip ? new int[]{0, 1, 2} : new int[]{0, 1}))
                .build();
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        // Swiped away from Recents: the reading stops with the app.
        VoiceBridge.media("stop");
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
    static void show(Context context, String title, boolean playing, boolean canSkip) {
        Intent i = new Intent(context, ReadAloudService.class).putExtra(EXTRA_PLAYING, playing)
                .putExtra("canSkip", canSkip);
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
        running = false;
        context.stopService(new Intent(context, ReadAloudService.class));
    }
}
