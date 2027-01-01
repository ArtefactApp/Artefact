package com.chethan616.artefact.rustui;

import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.media.MediaMuxer;

import java.io.File;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;

/**
 * A voice note as other apps expect one (the Kotlin app's AudioExport.kt): the recording, 16-bit
 * PCM in a WAV file as the recorder writes it, encoded as AAC in an MPEG-4 file (.m4a) by the
 * phone's own encoder. A minute of speech comes to about half a megabyte where the WAV is five.
 */
final class AudioExport {
    private AudioExport() {}

    private static int le16(byte[] b, int at) {
        return (b[at] & 0xFF) | ((b[at + 1] & 0xFF) << 8);
    }

    private static int le32(byte[] b, int at) {
        return le16(b, at) | (le16(b, at + 2) << 16);
    }

    /** Whether {@code file} starts like a WAV file. */
    static boolean isWav(File file) {
        try (RandomAccessFile f = new RandomAccessFile(file, "r")) {
            if (f.length() < 12) {
                return false;
            }
            byte[] head = new byte[12];
            f.readFully(head);
            return new String(head, 0, 4, StandardCharsets.US_ASCII).equals("RIFF")
                    && new String(head, 8, 4, StandardCharsets.US_ASCII).equals("WAVE");
        } catch (Exception e) {
            return false;
        }
    }

    /**
     * Encodes {@code wav} into {@code out}. False when it is not such a file or the phone can't
     * encode it (then {@code out} is gone): the caller keeps the WAV. Blocking; call it off the
     * main thread.
     */
    static boolean wavToM4a(File wav, File out) {
        boolean ok = false;
        try {
            ok = encode(wav, out);
        } catch (Exception e) {
            ok = false;
        }
        if (!ok) {
            //noinspection ResultOfMethodCallIgnored
            out.delete();
        }
        return ok;
    }

    private static boolean encode(File wav, File out) throws Exception {
        try (RandomAccessFile f = new RandomAccessFile(wav, "r")) {
            byte[] head = new byte[12];
            f.readFully(head);
            if (!new String(head, 0, 4, StandardCharsets.US_ASCII).equals("RIFF")
                    || !new String(head, 8, 4, StandardCharsets.US_ASCII).equals("WAVE")) {
                return false;
            }
            int rate = 0;
            int channels = 0;
            int bits = 0;
            long dataAt = -1;
            long dataLen = 0;
            byte[] chunk = new byte[8];
            while (f.getFilePointer() + 8 <= f.length()) {
                f.readFully(chunk);
                String id = new String(chunk, 0, 4, StandardCharsets.US_ASCII);
                long size = le32(chunk, 4) & 0xFFFFFFFFL;
                if (id.equals("fmt ")) {
                    if (size < 16) {
                        return false;
                    }
                    byte[] b = new byte[16];
                    f.readFully(b);
                    // 1: plain PCM
                    if (le16(b, 0) != 1) {
                        return false;
                    }
                    channels = le16(b, 2);
                    rate = le32(b, 4);
                    bits = le16(b, 14);
                    f.seek(f.getFilePointer() + size - 16 + (size & 1));
                } else if (id.equals("data")) {
                    dataAt = f.getFilePointer();
                    // A recording cut short states more than it holds.
                    dataLen = Math.min(size, f.length() - dataAt);
                    break;
                } else {
                    f.seek(f.getFilePointer() + size + (size & 1));
                }
            }
            if (dataAt < 0 || dataLen <= 0 || bits != 16 || channels < 1 || channels > 2 || rate < 8000 || rate > 96000) {
                return false;
            }

            int frame = channels * 2;
            long bytesPerSecond = (long) rate * frame;
            MediaFormat format = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, rate, channels);
            format.setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC);
            format.setInteger(MediaFormat.KEY_BIT_RATE, channels == 1 ? 72_000 : 128_000);
            format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16 * 1024);
            MediaCodec codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC);
            MediaMuxer muxer = null;
            boolean started = false;
            try {
                codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
                codec.start();
                muxer = new MediaMuxer(out.getAbsolutePath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
                MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
                byte[] buffer = new byte[8 * 1024];
                int track = -1;
                long read = 0;
                boolean inputDone = false;
                boolean outputDone = false;
                // A stuck encoder must not hang the export.
                int idle = 0;
                f.seek(dataAt);
                while (!outputDone && idle < 2000) {
                    idle++;
                    if (!inputDone) {
                        int i = codec.dequeueInputBuffer(10_000);
                        if (i >= 0) {
                            idle = 0;
                            ByteBuffer input = codec.getInputBuffer(i);
                            if (input == null) {
                                return false;
                            }
                            input.clear();
                            // Whole frames only.
                            int want = (int) (Math.min((long) Math.min(buffer.length, input.remaining()), dataLen - read) / frame) * frame;
                            int n = want > 0 ? f.read(buffer, 0, want) : -1;
                            long time = read * 1_000_000L / bytesPerSecond;
                            if (n <= 0) {
                                codec.queueInputBuffer(i, 0, 0, time, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                                inputDone = true;
                            } else {
                                input.put(buffer, 0, n);
                                codec.queueInputBuffer(i, 0, n, time, 0);
                                read += n;
                            }
                        }
                    }
                    int o = codec.dequeueOutputBuffer(info, 10_000);
                    if (o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                        idle = 0;
                        track = muxer.addTrack(codec.getOutputFormat());
                        muxer.start();
                        started = true;
                    } else if (o >= 0) {
                        idle = 0;
                        ByteBuffer output = codec.getOutputBuffer(o);
                        // The codec's own setup data goes into the track's format, not the samples.
                        if ((info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0) {
                            info.size = 0;
                        }
                        if (output != null && info.size > 0 && started) {
                            output.position(info.offset);
                            output.limit(info.offset + info.size);
                            muxer.writeSampleData(track, output, info);
                        }
                        if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                            outputDone = true;
                        }
                        codec.releaseOutputBuffer(o, false);
                    }
                }
                return started && outputDone;
            } finally {
                try {
                    codec.stop();
                } catch (Exception ignored) {
                    // Not started.
                }
                codec.release();
                if (started) {
                    try {
                        muxer.stop();
                    } catch (Exception ignored) {
                        // Nothing written.
                    }
                }
                if (muxer != null) {
                    try {
                        muxer.release();
                    } catch (Exception ignored) {
                        // Already gone.
                    }
                }
            }
        }
    }
}
