package com.chethan616.clearpdf.preview

import android.content.Context
import com.chethan616.clearpdf.ui.ThemeChoice
import java.io.File

/**
 * What the Rust UI app keeps for Quick Preview in its files folder: the marker file that exists
 * while the card is switched off, and `prefs.txt`'s `theme=` line (system, light or dark).
 */
internal fun quickPreviewOn(context: Context): Boolean = !File(context.filesDir, "quick_preview_off").exists()

internal fun previewTheme(context: Context): ThemeChoice {
    val line = runCatching { File(context.filesDir, "prefs.txt").readLines().firstOrNull { it.startsWith("theme=") } }.getOrNull()
    return when (line?.substringAfter('=')?.trim()) {
        "light" -> ThemeChoice.Light
        "dark" -> ThemeChoice.Dark
        else -> ThemeChoice.System
    }
}
