package com.chethan616.artefact.rustui;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaPlayer;
import android.media.MediaRecorder;
import android.media.audiofx.NoiseSuppressor;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import android.util.Log;

import androidx.appcompat.app.AppCompatActivity;

import java.io.File;
import java.util.Locale;

/**
 * Speech, the microphone and the player for the Rust app's voice layer (see
 * {@code rust-app/app/src/voice/bridge.rs}). Commands come in through
 * {@link HostBridge}, on the main thread; what happened goes back through the
 * native methods. Everything is let go when the activity pauses or ends.
 */
final class VoiceBridge {
    private static final String TAG = "VoiceBridge";
    static final int RECORD_REQUEST = 4712;
    private static final int RATE = 16000;
    /** TTS engines refuse text longer than getMaxSpeechInputLength (4000); stay under it. */
    private static final int CHUNK = 3500;

    private static native void nativeTts(boolean ok, String voices, String defaultTag);

    /** kind: 0 started, 1 a word (UTF-16 start..end), 2 done, 3 failed. */
    private static native void nativeSpeech(long id, int kind, int start, int end);

    private static native void nativeSamples(short[] samples, int n);

    /** 1 recording, -1 it cannot. */
    private static native void nativeRec(int status);

    /** The duration in ms, or -1. */
    private static native void nativePlayOpen(int duration);

    private static native void nativePlayState(int ms, boolean playing);

    /** A button of read aloud's notification: play, pause, back, forward or stop. */
    private static native void nativeMedia(String action);

    /** The bridge of the activity that is up, for the notification's buttons. */
    private static VoiceBridge current;

    private final AppCompatActivity activity;
    private final Handler main = new Handler(Looper.getMainLooper());

    // ----- speech -----
    private TextToSpeech tts;
    private Voice defaultVoice;
    private boolean languageOverridden;
    private boolean ttsReady;
    private boolean ttsFailed;
    /** A speak that arrived before the engine was up: id, rate, lang, text. */
    private Object[] pendingSpeak;
    private long speaking;
    /** What is being said, for the notification's Pause and Play. */
    private String sayText;
    private float sayRate = 1f;
    private String sayLang;
    /** Where the word being said starts in {@link #sayText} (UTF-16). */
    private volatile int wordAt;
    /** Paused from the notification: Play goes on from {@link #wordAt}. */
    private boolean mediaPaused;
    /** The notification's title (the document's name), from Rust. */
    private String title;
    private final Runnable idle = this::onIdle;
    private final Runnable idleEnd = this::onIdleEnd;

    private void onIdle() {
        if (speaking == 0 && !mediaPaused && ReadAloudService.running) {
            ReadAloudService.show(activity, title, false);
        }
    }

    private void onIdleEnd() {
        if (speaking == 0 && ReadAloudService.running) {
            ReadAloudService.hide(activity);
        }
    }

    // ----- the microphone -----
    private AudioRecord record;
    private NoiseSuppressor suppressor;
    private Thread recThread;
    private volatile boolean recRun;
    private boolean wantRec;

    // ----- the player -----
    private MediaPlayer player;
    private boolean completed;
    /** What the player plays, for its notification. */
    private String playTitle = "Voice note";
    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            reportPlayer();
            if (player != null) {
                main.postDelayed(this, 40);
            }
        }
    };

    VoiceBridge(AppCompatActivity activity) {
        this.activity = activity;
        current = this;
    }

    /** A button of the notification (any thread). */
    static void media(String action) {
        new Handler(Looper.getMainLooper()).post(() -> {
            VoiceBridge v = current;
            if (v != null) {
                v.onMedia(action);
            }
        });
    }

    private void onMedia(String action) {
        switch (action) {
            case "pause":
                if (speaking != 0 && tts != null) {
                    mediaPaused = true;
                    tts.stop();
                    ReadAloudService.show(activity, title, false);
                }
                break;
            case "play":
                if (mediaPaused && sayText != null) {
                    mediaPaused = false;
                    speakFrom(speaking, sayRate, sayLang, sayText, Math.max(0, Math.min(wordAt, sayText.length())));
                    return;
                }
                break;
            case "stop":
                mediaPaused = false;
                pendingSpeak = null;
                if (tts != null) {
                    tts.stop();
                }
                speaking = 0;
                ReadAloudService.hide(activity);
                break;
            default:
                break;
        }
        try {
            nativeMedia(action);
        } catch (UnsatisfiedLinkError ignored) {
            // The library is not up.
        }
    }

    /** A button of the voice note's notification (any thread): play, pause or stop. */
    static void notePlayer(String action) {
        new Handler(Looper.getMainLooper()).post(() -> {
            VoiceBridge v = current;
            if (v != null) {
                v.onNotePlayer(action);
            }
        });
    }

    private void onNotePlayer(String action) {
        MediaPlayer p = player;
        if (p == null) {
            LocalAudioService.hide(activity);
            return;
        }
        try {
            switch (action) {
                case "play":
                    if (completed) {
                        p.seekTo(0);
                        completed = false;
                    }
                    p.start();
                    LocalAudioService.show(activity, playTitle, true);
                    break;
                case "pause":
                    if (p.isPlaying()) {
                        p.pause();
                    }
                    LocalAudioService.show(activity, playTitle, false);
                    break;
                case "previous":
                    // Past the first seconds: the start of this note; else the note before it (the app decides).
                    if (p.getCurrentPosition() > 3000) {
                        p.seekTo(0);
                        completed = false;
                    } else {
                        nativeMedia("audio-previous");
                    }
                    break;
                case "next":
                    nativeMedia("audio-next");
                    break;
                case "loop":
                    setLoop(!LocalAudioService.looping);
                    LocalAudioService.show(activity, playTitle, p.isPlaying());
                    break;
                default:
                    if (p.isPlaying()) {
                        p.pause();
                    }
                    LocalAudioService.hide(activity);
                    break;
            }
        } catch (IllegalStateException ignored) {
            // Released meanwhile.
        }
        reportPlayer();
    }

    /** Loop the playing note when it ends (also the notification's Loop button). */
    private void setLoop(boolean on) {
        LocalAudioService.looping = on;
        MediaPlayer p = player;
        if (p != null) {
            try {
                p.setLooping(on);
            } catch (IllegalStateException ignored) {
                // Released meanwhile.
            }
        }
    }

    void command(String what, Uri uri) {
        switch (what) {
            case "play-loop":
                setLoop("1".equals(uri.getQueryParameter("on")));
                break;
            case "tts-init":
                ttsInit();
                break;
            case "tts-speak": {
                long id = parseLong(uri.getQueryParameter("id"));
                float rate = parseFloat(uri.getQueryParameter("rate"));
                speak(id, rate, uri.getQueryParameter("lang"), uri.getQueryParameter("text"));
                break;
            }
            case "tts-stop":
                pendingSpeak = null;
                speaking = 0;
                mediaPaused = false;
                if (tts != null) {
                    tts.stop();
                }
                quiet();
                break;
            case "tts-title":
                title = uri.getQueryParameter("title");
                if (ReadAloudService.running) {
                    ReadAloudService.show(activity, title, speaking != 0 && !mediaPaused);
                }
                break;
            case "tts-end":
                main.removeCallbacks(idle);
                main.removeCallbacks(idleEnd);
                ReadAloudService.hide(activity);
                break;
            case "rec-start":
                wantRec = true;
                startRecording();
                break;
            case "rec-settings":
                // The microphone was refused before: the app's page in the phone's settings.
                activity.startActivity(new Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                        Uri.fromParts("package", activity.getPackageName(), null)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                break;
            case "rec-stop":
                wantRec = false;
                stopRecording();
                break;
            case "play-open": {
                String t = uri.getQueryParameter("title");
                playTitle = t == null || t.trim().isEmpty() ? "Voice note" : t;
                playOpen(uri.getQueryParameter("path"));
                break;
            }
            case "play-play":
                if (player != null) {
                    if (completed) {
                        player.seekTo(0);
                        completed = false;
                    }
                    player.start();
                    reportPlayer();
                    // Goes on with the app in the background, with its notification.
                    LocalAudioService.show(activity, playTitle, true);
                }
                break;
            case "play-pause":
                if (player != null && player.isPlaying()) {
                    player.pause();
                    reportPlayer();
                }
                if (LocalAudioService.running) {
                    LocalAudioService.show(activity, playTitle, false);
                }
                break;
            case "play-seek":
                if (player != null) {
                    int ms = (int) parseLong(uri.getQueryParameter("ms"));
                    player.seekTo(ms);
                    completed = false;
                    reportPlayer();
                }
                break;
            case "play-close":
                releasePlayer();
                LocalAudioService.hide(activity);
                break;
            default:
                Log.w(TAG, "unknown command " + what);
        }
    }

    private static long parseLong(String s) {
        try {
            return Long.parseLong(s);
        } catch (Exception e) {
            return 0;
        }
    }

    private static float parseFloat(String s) {
        try {
            return Float.parseFloat(s);
        } catch (Exception e) {
            return 1f;
        }
    }

    // ----- speech -----

    private void ttsInit() {
        if (tts != null || ttsFailed) {
            return;
        }
        tts = new TextToSpeech(activity.getApplicationContext(), status -> main.post(() -> {
            if (status != TextToSpeech.SUCCESS || tts == null) {
                ttsFailed = true;
                nativeTts(false, "", "");
                return;
            }
            tts.setOnUtteranceProgressListener(new Progress());
            // Remember the engine's own choice before any explicit language override.
            try {
                defaultVoice = tts.getDefaultVoice();
                if (defaultVoice == null) {
                    defaultVoice = tts.getVoice();
                }
            } catch (RuntimeException e) {
                Log.w(TAG, "Default voice unavailable", e);
            }
            StringBuilder voices = new StringBuilder();
            try {
                for (Voice v : tts.getVoices()) {
                    voices.append(v.getName()).append('\t').append(v.getName()).append('\t')
                            .append(v.getLocale().toLanguageTag()).append('\n');
                }
            } catch (Exception e) {
                Log.w(TAG, "voices", e);
            }
            ttsReady = true;
            nativeTts(true, voices.toString(),
                    defaultVoice == null ? "" : defaultVoice.getLocale().toLanguageTag());
            if (pendingSpeak != null) {
                Object[] p = pendingSpeak;
                pendingSpeak = null;
                speak((Long) p[0], (Float) p[1], (String) p[2], (String) p[3]);
            }
        }));
    }

    private void speak(long id, float rate, String lang, String text) {
        mediaPaused = false;
        speakFrom(id, rate, lang, text, 0);
    }

    /** Nothing is being said: the notification shows Paused, and goes after a minute of quiet. */
    private void quiet() {
        main.removeCallbacks(idle);
        main.removeCallbacks(idleEnd);
        if (ReadAloudService.running) {
            main.postDelayed(idle, 1500);
            main.postDelayed(idleEnd, 60000);
        }
    }

    /** Says {@code text} from {@code from} (UTF-16); the words are reported in the whole text's offsets. */
    private void speakFrom(long id, float rate, String lang, String text, int from) {
        if (text == null || text.trim().isEmpty()) {
            nativeSpeech(id, 2, 0, 0);
            return;
        }
        if (!ttsReady) {
            if (ttsFailed) {
                nativeSpeech(id, 3, 0, 0);
            } else {
                pendingSpeak = new Object[] {id, rate, lang, text};
            }
            return;
        }
        boolean explicit = lang != null && !lang.isEmpty();
        if (explicit && tts.setLanguage(Locale.forLanguageTag(lang)) >= TextToSpeech.LANG_AVAILABLE) {
            languageOverridden = true;
        } else if (languageOverridden) {
            // Switching back to System default must also undo the last setLanguage.
            if (defaultVoice == null || tts.setVoice(defaultVoice) != TextToSpeech.SUCCESS) {
                tts.shutdown();
                tts = null;
                ttsReady = false;
                defaultVoice = null;
                languageOverridden = false;
                pendingSpeak = new Object[] {id, rate, lang, text};
                ttsInit();
                return;
            }
            languageOverridden = false;
        }
        tts.setSpeechRate(Math.max(0.25f, Math.min(4f, rate)));
        speaking = id;
        sayText = text;
        sayRate = rate;
        sayLang = lang;
        wordAt = from;
        main.removeCallbacks(idle);
        main.removeCallbacks(idleEnd);
        ReadAloudService.show(activity, title, true);
        int base = from;
        int chunk = 0;
        boolean first = true;
        while (base < text.length()) {
            int end = Math.min(text.length(), base + CHUNK);
            if (end < text.length()) {
                // Break after a sentence end or a space, not inside a word.
                int cut = -1;
                for (int i = end; i > base + CHUNK / 2; i--) {
                    char c = text.charAt(i - 1);
                    if (c == '.' || c == '!' || c == '?' || c == '\n') {
                        cut = i;
                        break;
                    }
                }
                if (cut < 0) {
                    for (int i = end; i > base + CHUNK / 2; i--) {
                        if (Character.isWhitespace(text.charAt(i - 1))) {
                            cut = i;
                            break;
                        }
                    }
                }
                if (cut > 0) {
                    end = cut;
                }
                if (end > base && Character.isHighSurrogate(text.charAt(end - 1))) {
                    end--;
                }
            }
            boolean last = end >= text.length();
            String uid = id + ":" + base + ":" + (last ? 1 : 0);
            int result = tts.speak(text.substring(base, end), first ? TextToSpeech.QUEUE_FLUSH : TextToSpeech.QUEUE_ADD,
                    new Bundle(), uid);
            if (result != TextToSpeech.SUCCESS) {
                nativeSpeech(id, 3, 0, 0);
                return;
            }
            first = false;
            base = end;
            chunk++;
        }
    }

    /** Utterance ids are {@code id:base:last}; {@code base} is where the chunk starts in the text. */
    private final class Progress extends UtteranceProgressListener {
        @Override
        public void onStart(String uid) {
            String[] p = uid.split(":");
            if (p.length == 3 && "0".equals(p[1])) {
                nativeSpeech(parseLong(p[0]), 0, 0, 0);
            }
        }

        @Override
        public void onRangeStart(String uid, int start, int end, int frame) {
            String[] p = uid.split(":");
            if (p.length == 3) {
                int base = (int) parseLong(p[1]);
                wordAt = base + start;
                nativeSpeech(parseLong(p[0]), 1, base + start, base + end);
            }
        }

        @Override
        public void onDone(String uid) {
            String[] p = uid.split(":");
            if (p.length == 3 && "1".equals(p[2])) {
                long id = parseLong(p[0]);
                main.post(() -> {
                    if (speaking == id && !mediaPaused) {
                        speaking = 0;
                        quiet();
                    }
                });
                nativeSpeech(id, 2, 0, 0);
            }
        }

        @Override
        @SuppressWarnings("deprecation")
        public void onError(String uid) {
            String[] p = uid.split(":");
            if (p.length == 3) {
                nativeSpeech(parseLong(p[0]), 3, 0, 0);
            }
        }
    }

    // ----- the microphone -----

    private void startRecording() {
        if (record != null) {
            return;
        }
        // Status -4: under 60 MB free where the recording goes (Kotlin startVoice).
        if (activity.getCacheDir().getUsableSpace() < 60L * 1024 * 1024) {
            wantRec = false;
            nativeRec(-4);
            return;
        }
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            if (activity.shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)) {
                // Refused before: the app explains (status -3), as Kotlin's MicRationaleDialog.
                wantRec = false;
                nativeRec(-3);
                return;
            }
            activity.requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, RECORD_REQUEST);
            return;
        }
        try {
            int min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
            int size = Math.max(min, RATE / 2 * 2);
            AudioRecord r = new AudioRecord(MediaRecorder.AudioSource.MIC, RATE, AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT, size);
            if (r.getState() != AudioRecord.STATE_INITIALIZED) {
                r.release();
                nativeRec(-1);
                return;
            }
            record = r;
            // The phone's noise suppressor, when it has one (Kotlin VoiceRecorder).
            if (NoiseSuppressor.isAvailable()) {
                try {
                    suppressor = NoiseSuppressor.create(r.getAudioSessionId());
                    if (suppressor != null) {
                        suppressor.setEnabled(true);
                    }
                } catch (RuntimeException ignored) {
                    // Recording goes on without it.
                }
            }
            recRun = true;
            r.startRecording();
            recThread = new Thread(() -> {
                short[] buf = new short[RATE / 10];
                while (recRun) {
                    int n = r.read(buf, 0, buf.length);
                    if (n > 0) {
                        nativeSamples(buf, n);
                    } else if (n < 0) {
                        break;
                    }
                }
            }, "voice-record");
            recThread.start();
            nativeRec(1);
        } catch (Exception e) {
            Log.w(TAG, "record", e);
            stopRecording();
            nativeRec(-1);
        }
    }

    private void stopRecording() {
        recRun = false;
        Thread t = recThread;
        recThread = null;
        AudioRecord r = record;
        record = null;
        if (suppressor != null) {
            suppressor.release();
            suppressor = null;
        }
        if (t != null) {
            try {
                t.join(400);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
        if (r != null) {
            try {
                r.stop();
            } catch (Exception ignored) {
                // Not started.
            }
            r.release();
        }
    }

    // ----- the player -----

    private void playOpen(String path) {
        releasePlayer();
        try {
            File dir = new File(activity.getFilesDir(), "voice").getCanonicalFile();
            File file = path == null ? null : new File(path).getCanonicalFile();
            if (file == null || !file.isFile() || !file.getPath().startsWith(dir.getPath() + File.separator)) {
                nativePlayOpen(-1);
                return;
            }
            MediaPlayer p = new MediaPlayer();
            p.setDataSource(file.getPath());
            p.prepare();
            p.setOnCompletionListener(m -> {
                completed = true;
                nativePlayState(m.getDuration(), false);
                if (LocalAudioService.running) {
                    LocalAudioService.show(activity, playTitle, false);
                }
            });
            p.setLooping(LocalAudioService.looping);
            player = p;
            completed = false;
            nativePlayOpen(p.getDuration());
            main.post(tick);
        } catch (Exception e) {
            Log.w(TAG, "play", e);
            releasePlayer();
            nativePlayOpen(-1);
        }
    }

    private void reportPlayer() {
        MediaPlayer p = player;
        if (p == null || completed) {
            return;
        }
        try {
            nativePlayState(p.getCurrentPosition(), p.isPlaying());
        } catch (IllegalStateException ignored) {
            // Released meanwhile.
        }
    }

    private void releasePlayer() {
        main.removeCallbacks(tick);
        MediaPlayer p = player;
        player = null;
        if (p != null) {
            try {
                p.release();
            } catch (Exception ignored) {
                // Gone already.
            }
        }
    }

    // ----- the activity -----

    void onPermissionResult(int request, int[] results) {
        if (request != RECORD_REQUEST) {
            return;
        }
        if (wantRec && results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            startRecording();
        } else if (wantRec) {
            // Status -2: the person said no to the microphone.
            wantRec = false;
            nativeRec(-2);
        }
    }

    /** The activity left the front: the microphone and the voice go quiet, the player pauses. */
    void onPause() {
        if (record != null) {
            stopRecording();
            wantRec = false;
            nativeRec(-1);
        }
        pendingSpeak = null;
        if (ReadAloudService.running) {
            // Read aloud goes on in the background, with its notification.
        } else if (tts != null && speaking != 0) {
            tts.stop();
            nativeSpeech(speaking, 2, 0, 0);
            speaking = 0;
        }
        if (player != null && !LocalAudioService.running) {
            try {
                if (player.isPlaying()) {
                    player.pause();
                }
            } catch (IllegalStateException ignored) {
                // Released meanwhile.
            }
            reportPlayer();
        }
    }

    void onDestroy() {
        stopRecording();
        releasePlayer();
        LocalAudioService.hide(activity);
        if (current == this) {
            current = null;
        }
        main.removeCallbacks(idle);
        main.removeCallbacks(idleEnd);
        ReadAloudService.hide(activity);
        if (tts != null) {
            tts.stop();
            tts.shutdown();
            tts = null;
        }
        ttsReady = false;
    }
}
