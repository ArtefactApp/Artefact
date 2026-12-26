package com.chethan616.clearpdf.ui.viewer

/**
 * A family Artefact ships, as the assets the PDF editor loads into a page before setting a
 * paragraph in it: the app's own faces, so a phone needs nothing installed. The name is the
 * family's own, so the panel reads like a document's font list.
 */
class EditorFont(val family: String, val regular: String, val bold: String? = null) {
    /** The asset this family is loaded from, the heavier member when [bold] is asked for. */
    fun asset(bold: Boolean): String = if (bold) this.bold ?: regular else regular
}

/**
 * Every family the app can set text in beyond the engine's three standards: Cairo (Arabic and
 * Latin), the metric-compatible stand-ins for Arial, Times New Roman and Calibri (Arimo, Tinos,
 * Carlito), and the faces the documents themselves are drawn with.
 */
object EditorFonts {
    val faces = listOf(
        EditorFont("Cairo", "fonts/Cairo-Regular.ttf", "fonts/Cairo-Bold.ttf"),
        EditorFont("Arimo", "fonts/Arimo-Regular.ttf", "fonts/Arimo-Bold.ttf"),
        EditorFont("Tinos", "fonts/Tinos-Regular.ttf", "fonts/Tinos-Bold.ttf"),
        EditorFont("Carlito", "fonts/Carlito-Regular.ttf", "fonts/Carlito-Bold.ttf"),
        EditorFont("Inter", "fonts/Inter-Regular.ttf"),
        EditorFont("Source Sans 3", "fonts/SourceSans3-Regular.ttf"),
        EditorFont("Source Serif 4", "fonts/SourceSerif4-Regular.ttf"),
        EditorFont("JetBrains Mono", "fonts/JetBrainsMono-Regular.ttf"),
        EditorFont("Dancing Script", "fonts/DancingScript.ttf"),
    )

    /**
     * The family a paragraph is most likely set in. The PDF's own font name decides it where that
     * name survives ("Arial-BoldMT", "Calibri"): the aliases cover the families whose stand-ins the
     * app ships. Where a producer has anonymised the name (PowerPoint writes "BCDEEE+10"), the
     * script decides instead: Arabic text has exactly one candidate here, Cairo, since it is the
     * only Arabic face the app carries. Latin text with no recognisable name stays on the
     * paragraph's own font rather than being re-set in a face that would change its look.
     */
    fun detect(fontName: String, text: String): EditorFont? {
        val key = fontName.substringAfterLast('+').lowercase().filter { it.isLetterOrDigit() }
        val family = when {
            key.contains("cairo") -> "Cairo"
            key.contains("arimo") || key.contains("arial") || key.contains("helvetica") || key.contains("liberationsans") -> "Arimo"
            key.contains("tinos") || key.contains("times") || key.contains("liberationserif") -> "Tinos"
            key.contains("carlito") || key.contains("calibri") -> "Carlito"
            key.contains("inter") -> "Inter"
            key.contains("sourcesans") -> "Source Sans 3"
            key.contains("sourceserif") -> "Source Serif 4"
            key.contains("jetbrains") -> "JetBrains Mono"
            key.contains("dancingscript") -> "Dancing Script"
            hasArabicScript(text) -> "Cairo"
            else -> return null
        }
        return faces.firstOrNull { it.family == family }
    }

    /** Whether [text] is written in Arabic letters, which only Cairo can shape here. */
    fun hasArabicScript(text: String): Boolean = text.any { c ->
        val v = c.code
        v in 0x0600..0x06FF || v in 0x0750..0x077F || v in 0x08A0..0x08FF || v in 0xFB50..0xFDFF || v in 0xFE70..0xFEFF
    }
}
