package com.chethan616.clearpdf.todo

import java.io.File
import java.util.concurrent.atomic.AtomicLong

/**
 * How the To-Do widget's ticks and the Quick to-do panel's changes reach the Rust app (see
 * `rust-app/app/src/widgets.rs`, `claim_ticks`): each change is a small file of its own in
 * `files/widget_ticks/`, written whole under a dot name and then renamed into place, so the app,
 * which claims each file with a rename before it reads it, never loses a change made while it reads
 * (an appended line could land between its read and its delete). The names sort in the order the
 * changes were made.
 *
 * A line is tab-separated: `list<TAB>place<TAB>done<TAB>text` (a tick), `+<TAB>list<TAB>text`,
 * `-<TAB>list<TAB>text<TAB>place` or `n<TAB>id<TAB>title`. The words are [clean]ed first, so a
 * tab, a line break or any other control character typed into an item can't split or forge a line.
 */
internal object TickBox {
    private const val DIR = "widget_ticks"

    /** The old single file, appended to before; still read until the app has taken it in. */
    private const val LEGACY = "widget_ticks.txt"

    /** The longest words a line carries (the app cuts there too). */
    const val MAX_TEXT = 2000

    private val seq = AtomicLong()

    /** [text] with no control characters or line separators (each a space), at most [MAX_TEXT] long. */
    fun clean(text: String): String {
        val out = StringBuilder(minOf(text.length, MAX_TEXT))
        var n = 0
        val it = text.codePoints().iterator()
        while (it.hasNext() && n < MAX_TEXT) {
            val c = it.nextInt()
            if (Character.isISOControl(c) || c == 0x2028 || c == 0x2029) out.append(' ') else out.appendCodePoint(c)
            n++
        }
        return out.toString()
    }

    /** The line for [parts], each part [clean]ed (the separators the reader splits on can't be in one). */
    fun line(vararg parts: String): String = parts.joinToString("\t") { clean(it) }

    /** Leaves [line] for the app. False when it couldn't be written (a full phone). */
    @Synchronized
    fun leave(filesDir: File, line: String): Boolean = runCatching {
        val dir = File(filesDir, DIR)
        if (!dir.isDirectory && !dir.mkdirs()) return false
        // ASCII digits whatever the phone's language (an Arabic locale's would sort apart)
        val name = "%013d-%06d-%d.t".format(java.util.Locale.ROOT, System.currentTimeMillis(), seq.incrementAndGet() % 1_000_000, android.os.Process.myPid())
        val part = File(dir, ".$name.tmp")
        part.writeText(line + "\n")
        if (!part.renameTo(File(dir, name))) {
            part.delete()
            return false
        }
        true
    }.getOrDefault(false)

    /** The lines left and not yet taken in by the app, oldest first. */
    fun pending(filesDir: File): List<String> {
        val legacy = runCatching { File(filesDir, LEGACY).readText() }.getOrDefault("")
        val files = File(filesDir, DIR).listFiles { f -> f.isFile && !f.name.startsWith(".") && f.name.endsWith(".t") }
            .orEmpty().sortedBy { it.name }
        val texts = listOf(legacy) + files.map { runCatching { it.readText() }.getOrDefault("") }
        // split on '\n' only, as the app does (readLines would also split on a lone '\r')
        return texts.flatMap { it.split('\n') }.filter { it.isNotEmpty() }
    }
}
