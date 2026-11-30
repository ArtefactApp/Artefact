package com.chethan616.clearpdf.engine

/**
 * The kinds of file Artefact opens: PDFs, word-processor documents read by the Word engine
 * (.docx, .doc, .odt, .rtf), presentations read by the slides engine (.pptx) and workbooks read
 * by the sheets engine (.xlsx, .xlsb, .ods, .csv). The engine tells them apart by their bytes; these lists are for the
 * system's pickers, file lists and names, which go by type and extension.
 */
object DocumentTypes {
    const val PDF = "application/pdf"

    /** Word documents, as pickers and other apps type them. */
    val WORD = arrayOf(
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
        "application/vnd.ms-word.document.macroEnabled.12",
        "application/msword",
        "application/vnd.oasis.opendocument.text",
        "application/rtf",
        "text/rtf",
    )

    /** Presentations. */
    val SLIDES = arrayOf(
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
        "application/vnd.openxmlformats-officedocument.presentationml.template",
        "application/vnd.ms-powerpoint.presentation.macroEnabled.12",
        // PowerPoint 97-2003: its slides' text (Artefact's own reader)
        "application/vnd.ms-powerpoint",
    )

    /** Plain text and Markdown, read by the Word engine. */
    val TEXT = arrayOf("text/plain", "text/markdown", "text/x-markdown")

    /**
     * What the Open picker offers: everything the app opens, and files typed only as generic
     * binary or XML, the way Android stores an .opml it doesn't know (the app reads them by name
     * and says so when one isn't something it opens).
     */
    val PICKABLE get() = OPENABLE + arrayOf("application/octet-stream", "text/xml", "application/xml")

    /** Everything the app opens. */
    val OPENABLE = arrayOf(PDF) + WORD + SLIDES + TEXT

    private val WORD_EXTENSIONS = setOf("docx", "docm", "dotx", "dotm", "doc", "dot", "odt", "ott", "rtf")
    private val SLIDE_EXTENSIONS = setOf("pptx", "pptm", "ppsx", "ppsm", "potx", "potm", "ppt", "pps", "pot")
    private val TEXT_EXTENSIONS = setOf("txt", "md", "markdown")

    /** The kinds a file list can be narrowed to (Files ▸ ⋯). */
    enum class Kind(val label: Int, val icon: androidx.compose.ui.graphics.vector.ImageVector, val short: Int = label) {
        All(com.chethan616.clearpdf.R.string.files_kind_all, com.chethan616.clearpdf.ui.LucideIcons.Files),
        Pdf(com.chethan616.clearpdf.R.string.files_kind_pdf, com.chethan616.clearpdf.ui.LucideIcons.FileText, com.chethan616.clearpdf.R.string.kind_short_pdf),
        Word(com.chethan616.clearpdf.R.string.files_kind_word, com.chethan616.clearpdf.ui.LucideIcons.FilePenLine, com.chethan616.clearpdf.R.string.kind_short_word),
        Slides(com.chethan616.clearpdf.R.string.files_kind_slides, com.chethan616.clearpdf.ui.LucideIcons.Presentation, com.chethan616.clearpdf.R.string.kind_short_slides),
        Text(com.chethan616.clearpdf.R.string.files_kind_text, com.chethan616.clearpdf.ui.LucideIcons.Type, com.chethan616.clearpdf.R.string.kind_short_text),
    }

    /** The kind a file named [name] is. */
    fun kindOf(name: String): Kind = when (extension(name)) {
        in WORD_EXTENSIONS -> Kind.Word
        in SLIDE_EXTENSIONS -> Kind.Slides
        in TEXT_EXTENSIONS -> Kind.Text
        else -> Kind.Pdf
    }

    private fun extension(name: String) = name.substringAfterLast('.', "").lowercase()

    fun isWordName(name: String) = extension(name) in WORD_EXTENSIONS

    /** A name that keeps its own extension: an office document's (anything else is a PDF). */
    fun keepsExtension(name: String) = isOfficeName(name)

    /** An office document's name (Word, slides or text): it keeps its own extension. */
    fun isOfficeName(name: String) = extension(name).let { it in WORD_EXTENSIONS || it in SLIDE_EXTENSIONS || it in TEXT_EXTENSIONS }

    /** Whether a file of type [mime] named [name] is one the viewer opens. */
    fun isOpenable(mime: String?, name: String) =
        mime == PDF || mime in WORD || mime in SLIDES || mime in TEXT || extension(name) == "pdf" || keepsExtension(name)

    /** A file name without its extension, as documents are titled (`Report.docx` → `Report`). */
    fun title(name: String): String =
        if (keepsExtension(name)) name.substringBeforeLast('.') else name.removeSuffix(".pdf").removeSuffix(".PDF")

    /** The type to hand another app a file named [name] as. */
    fun mimeOf(name: String): String = when (extension(name)) {
        "docx" -> WORD[0]
        "dotx" -> WORD[1]
        "docm" -> WORD[2]
        "doc", "dot" -> "application/msword"
        "odt", "ott" -> "application/vnd.oasis.opendocument.text"
        "rtf" -> "application/rtf"
        "pptx", "pptm" -> SLIDES[0]
        "ppsx", "ppsm" -> SLIDES[1]
        "potx", "potm" -> SLIDES[2]
        "ppt", "pps", "pot" -> "application/vnd.ms-powerpoint"
        "txt" -> "text/plain"
        "md", "markdown" -> "text/markdown"
        else -> PDF
    }
}
