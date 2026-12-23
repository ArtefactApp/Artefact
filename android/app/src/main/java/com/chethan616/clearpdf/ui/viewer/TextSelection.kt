package com.chethan616.clearpdf.ui.viewer

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.chethan616.clearpdf.core.TextRange
import com.chethan616.clearpdf.engine.Engine
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The selected text on one page, its rectangles (points), and the glyphs its two handles sit on, with
 * whether each is read right to left (its outer edge is then the other side).
 */
data class Selection(
    val range: TextRange,
    val rects: List<FloatArray>,
    val startRect: FloatArray?,
    val endRect: FloatArray?,
    val startRtl: Boolean = false,
    val endRtl: Boolean = false,
)

/** A handle being dragged: which one was taken, and the glyph boundary at the other, which stays put. */
data class HandleGrab(val start: Boolean, val fixed: UInt) {
    companion object {
        /** The text from the boundary before glyph [fixed] up to and with glyph [g], on whichever side it is. */
        fun upTo(page: UInt, fixed: UInt, g: UInt) = if (g < fixed) TextRange(page, g, fixed) else TextRange(page, fixed, g + 1u)

        /**
         * Whether the handle drawn as the start one ([start]) or the end one is at the start of [range]
         * now: they trade places when the one in [grab] is dragged past the other.
         */
        fun atStart(start: Boolean, range: TextRange, grab: HandleGrab?): Boolean {
            if (grab == null) return start
            val grabbedAtStart = range.start < grab.fixed
            return if (start == grab.start) grabbedAtStart else !grabbedAtStart
        }

        fun readsRightToLeft(text: String) = text.any {
            val d = Character.getDirectionality(it)
            d == Character.DIRECTIONALITY_RIGHT_TO_LEFT || d == Character.DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC
        }
    }
}

/**
 * Text selection: a long press selects the word under the finger, the handles at either end
 * extend it glyph by glyph, and a mouse drag selects the text it crosses. A selection stays on one page, as a phone screen shows one page's
 * text at a time.
 */
@Stable
class TextSelectionState(private val engine: Engine, private val doc: ULong, private val scope: CoroutineScope) {
    var selection by mutableStateOf<Selection?>(null)
        private set

    /** The handle being dragged, if one is. */
    var grab by mutableStateOf<HandleGrab?>(null)
        private set

    /** Where a handle is being dragged (screen), for the magnifier over it; null when none is. */
    var magnifierAt by mutableStateOf<androidx.compose.ui.geometry.Offset?>(null)

    /** The glyph the selection started from, which stays put while the other handle moves. */
    private var anchor = 0

    /** Select the word at [p]; false when there is no text there. */
    suspend fun selectWordAt(p: PagePoint, slopPoints: Float): Boolean {
        val range = withContext(engine.commands) { engine.session.wordAt(doc, p.page.toUInt(), p.x, p.y, slopPoints) } ?: return false
        anchor = range.start.toInt()
        show(range)
        return true
    }

    // the latest mouse drag waiting to be shown, and the work showing one (one at a time)
    private var span: Pair<PagePoint, PagePoint>? = null
    private var spanJob: Job? = null

    /**
     * A mouse drag from [from] to [to] on one page: the text between them, as a desktop selects.
     * Moves arrive faster than the engine answers, so only the latest is shown.
     */
    fun selectSpan(from: PagePoint, to: PagePoint) {
        span = from to to
        if (spanJob?.isActive == true) return
        spanJob = scope.launch {
            while (true) {
                val (a, b) = span ?: break
                span = null
                val page = a.page.toUInt()
                val (ga, gb) = withContext(engine.commands) {
                    engine.session.nearestGlyph(doc, page, a.x, a.y) to engine.session.nearestGlyph(doc, page, b.x, b.y)
                }
                if (ga == null || gb == null) continue
                anchor = ga.toInt()
                show(TextRange(page, minOf(ga, gb), maxOf(ga, gb) + 1u))
            }
        }
    }

    /** Select all the text of [page]. */
    fun selectPage(page: Int) {
        scope.launch {
            val n = withContext(engine.commands) { engine.session.glyphCount(doc, page.toUInt()) }
            if (n == 0u) return@launch
            anchor = 0
            show(TextRange(page.toUInt(), 0u, n))
        }
    }

    /** A handle is taken: [start] says which one. */
    fun grabHandle(start: Boolean) {
        val range = selection?.range ?: return
        grab = HandleGrab(start, if (start) range.end else range.start)
    }

    /** The handle was let go. */
    fun releaseHandle() {
        grab = null
        magnifierAt = null
    }

    /** The taken handle moved to [p] on the selection's page; it may pass the other one. */
    fun dragHandle(p: PagePoint) {
        val sel = selection ?: return
        val fixed = grab?.fixed ?: return
        if (p.page.toUInt() != sel.range.page) return
        scope.launch {
            val g = withContext(engine.commands) { engine.session.nearestGlyph(doc, sel.range.page, p.x, p.y) } ?: return@launch
            anchor = fixed.toInt()
            show(HandleGrab.upTo(sel.range.page, fixed, g))
        }
    }

    private suspend fun show(range: TextRange) {
        selection = withContext(engine.commands) {
            val last = if (range.end > range.start) range.end - 1u else range.start
            fun rect(g: UInt) = engine.session.glyphRect(doc, range.page, g).takeIf { it.size == 4 }?.toFloatArray()
            fun rtl(g: UInt) = HandleGrab.readsRightToLeft(engine.session.textOf(doc, TextRange(range.page, g, g + 1u)))
            val rects = engine.session.textRects(doc, range).chunked(4).filter { it.size == 4 }.map { it.toFloatArray() }
            Selection(range, rects, rect(range.start), rect(last), rtl(range.start), rtl(last))
        }
    }

    suspend fun text(): String? {
        val sel = selection ?: return null
        return withContext(engine.commands) { engine.session.textOf(doc, sel.range) }
    }

    fun clear() {
        selection = null
    }
}
