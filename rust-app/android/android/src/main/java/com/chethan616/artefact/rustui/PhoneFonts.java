package com.chethan616.artefact.rustui;

import android.content.Context;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.fonts.Font;
import android.graphics.fonts.FontFamily;
import android.graphics.fonts.FontStyle;
import android.graphics.fonts.SystemFonts;
import android.graphics.text.TextRunShaper;
import android.os.Build;
import android.os.LocaleList;

import java.io.File;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The phone's own fonts, for text written into PDFs in scripts the engine has no face of its own
 * for: Devanagari, Bengali, Tamil, Chinese, Korean, etc. (GitHub issue 142). Android picks them as
 * it would to show the text; the engine shapes the text with them and draws their outlines into
 * the page, so the PDF looks the same everywhere.
 */
public final class PhoneFonts {
    private PhoneFonts() {
    }

    /** The app's folder of fonts (the engine may read fonts there and in the phone's font folders). */
    public static File appFolder(Context context) {
        File dir = new File(context.getFilesDir(), "fonts");
        //noinspection ResultOfMethodCallIgnored
        dir.mkdirs();
        return dir;
    }

    /** The font folders the engine is allowed to read font files from. */
    public static String[] allowedDirs(Context context) {
        return new String[]{
                "/system/fonts",
                "/product/fonts",
                "/system_ext/fonts",
                "/vendor/fonts",
                "/data/fonts",
                appFolder(context).getAbsolutePath()
        };
    }

    /**
     * Whether the engine might need a phone font for code point {@code cp}: past what its standard
     * fonts and Inter draw (Latin, Greek and Cyrillic, with their punctuation).
     */
    public static boolean beyondBundled(int cp) {
        return cp >= 0x0590
                && (cp < 0x1E00 || cp > 0x1FFF)
                && (cp < 0x2000 || cp > 0x206F)
                && (cp < 0x20A0 || cp > 0x20CF)
                && (cp < 0xFE00 || cp > 0xFE0F)
                && cp != 0xFEFF;
    }

    /**
     * The font files that draw {@code text}'s characters beyond the engine's own fonts, encoded
     * as {@code "path\tindex"} in the order Android uses them. Empty when none are needed.
     * Call off the main thread (the first call on Android 10 and 11 scans available fonts).
     */
    public static String[] forText(String text) {
        if (text == null || text.isEmpty()) {
            return new String[0];
        }
        int[] needed = text.codePoints().filter(PhoneFonts::beyondBundled).distinct().toArray();
        if (needed.length == 0) {
            return new String[0];
        }
        Map<String, String> out = new LinkedHashMap<>();
        String s = new String(needed, 0, needed.length);
        if (Build.VERSION.SDK_INT >= 31) {
            try {
                Paint paint = new Paint();
                paint.setTextSize(48f);
                paint.setTextLocales(LocaleList.getDefault());
                var glyphs = TextRunShaper.shapeTextRun(s, 0, s.length(), 0, s.length(), 0f, 0f, false, paint);
                for (int i = 0; i < glyphs.glyphCount(); i++) {
                    add(out, glyphs.getFont(i));
                }
            } catch (Throwable ignored) {
                // Fall back to SystemFonts scan below.
            }
        }
        if (out.isEmpty()) {
            for (int cp : needed) {
                String ch = new String(Character.toChars(cp));
                for (Candidate c : Candidates.LIST) {
                    try {
                        if (c.paint.hasGlyph(ch)) {
                            add(out, c.font);
                            break;
                        }
                    } catch (Throwable ignored) {
                        // Skip unusable face.
                    }
                }
            }
        }
        return out.values().toArray(new String[0]);
    }

    private static void add(Map<String, String> out, Font font) {
        if (font == null) {
            return;
        }
        File file = font.getFile();
        if (file == null) {
            return;
        }
        // Colour emoji are pictures, with no outlines to draw.
        if (file.getName().toLowerCase(java.util.Locale.ROOT).contains("emoji")) {
            return;
        }
        String key = file.getAbsolutePath() + "#" + font.getTtcIndex();
        out.putIfAbsent(key, file.getAbsolutePath() + "\t" + font.getTtcIndex());
    }

    private static final class Candidate {
        final Font font;
        final Paint paint;
        final boolean serif;

        Candidate(Font font, Paint paint, boolean serif) {
            this.font = font;
            this.paint = paint;
            this.serif = serif;
        }
    }

    /** Lazy holder for Android 10 and 11 regular upright fonts, sans before serif. */
    private static final class Candidates {
        static final List<Candidate> LIST = load();

        private static List<Candidate> load() {
            List<Candidate> out = new ArrayList<>();
            Set<Font> all;
            try {
                all = SystemFonts.getAvailableFonts();
            } catch (Throwable ignored) {
                return Collections.emptyList();
            }
            for (Font f : all) {
                File file = f.getFile();
                if (file == null) {
                    continue;
                }
                if (f.getStyle().getWeight() != FontStyle.FONT_WEIGHT_NORMAL
                        || f.getStyle().getSlant() != FontStyle.FONT_SLANT_UPRIGHT) {
                    continue;
                }
                String name = file.getName();
                if (name.toLowerCase(java.util.Locale.ROOT).contains("emoji")) {
                    continue;
                }
                try {
                    Paint p = new Paint();
                    p.setTypeface(new Typeface.CustomFallbackBuilder(new FontFamily.Builder(f).build()).build());
                    out.add(new Candidate(f, p, name.contains("Serif")));
                } catch (Throwable ignored) {
                    // Skip fonts Android refuses to wrap.
                }
            }
            out.sort(Comparator.comparing(c -> c.serif));
            return out;
        }
    }
}
