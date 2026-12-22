package com.chethan616.clearpdf.ui.home

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridItemInfo
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlin.math.abs
import kotlin.math.roundToInt

/** A card's own size on the desk, as the user set it: across the whole row or not, and its least height. */
data class CardSize(val wide: Boolean = false, val minHeightDp: Int = 0)

/**
 * The size a card is given when the fingers let go of it at [width] x [height] (px): across the whole
 * row once it is a quarter wider than a lane ([lane] px), and at least the height it was left at,
 * in 8 dp steps. Null: back to the card's own size.
 */
internal fun cardSizeAfterResize(width: Float, height: Float, lane: Float, density: Float): CardSize? {
    val wide = width > lane * WideAt
    val h = ((height / density / 8f).roundToInt() * 8).coerceAtLeast(MinCardDp)
    return if (!wide && h <= MinCardDp) null else CardSize(wide, h)
}

private const val MinCardDp = 96

/** [sizes] without those of cards that are gone: a note's, a folder's or a document's, by what still exists. */
internal fun keptCardSizes(sizes: Map<String, CardSize>, notes: Set<String>, folders: Set<String>, docs: Set<String>): Map<String, CardSize> =
    sizes.filterKeys { k ->
        when {
            k.startsWith("n-") || k.startsWith("p-") -> k.drop(2) in notes
            k.startsWith("f-") -> k.drop(2) in folders
            k.startsWith("d-") -> k.drop(2) in docs
            else -> true // the desk's own cards (Files, Recent…) are never deleted
        }
    }

/** How much wider than a lane a card is stretched before it takes the whole row (live and once let go). */
const val WideAt = 1.25f

/** The edges a finger at [p] takes hold of on a card at [r]: within [reach] of each edge, outside or in. */
internal fun resizeEdges(p: Offset, r: Rect, reach: Float): Int {
    if (p.x < r.left - reach || p.x > r.right + reach || p.y < r.top - reach || p.y > r.bottom + reach) return 0
    var e = 0
    if (abs(p.x - r.left) <= reach) e = e or EdgeLeft
    if (abs(p.x - r.right) <= reach) e = e or EdgeRight
    if (abs(p.y - r.top) <= reach) e = e or EdgeTop
    if (abs(p.y - r.bottom) <= reach) e = e or EdgeBottom
    return e
}

internal const val EdgeLeft = 1
internal const val EdgeRight = 2
internal const val EdgeTop = 4
internal const val EdgeBottom = 8

/** [r] with the held [edges] moved by [d], kept within [min] and [max] size. */
internal fun dragEdges(r: Rect, edges: Int, d: Offset, min: Size, max: Size): Rect {
    var l = r.left; var t = r.top; var rt = r.right; var b = r.bottom
    if (edges and EdgeLeft != 0) l = (l + d.x).coerceIn(rt - max.width, rt - min.width)
    if (edges and EdgeRight != 0) rt = (rt + d.x).coerceIn(l + min.width, l + max.width)
    if (edges and EdgeTop != 0) t = (t + d.y).coerceIn(b - max.height, b - min.height)
    if (edges and EdgeBottom != 0) b = (b + d.y).coerceIn(t + min.height, t + max.height)
    return Rect(l, t, rt, b)
}

/**
 * One card being resized, as a widget on a phone's home screen: [framed] is the card showing its
 * resize frame (after a two-finger stretch); [liveKey] the card under the fingers right now, laid out live
 * at [live] while the other cards make room; once let go, [settlingKey] moves from
 * where the fingers left it ([from]) into its new place.
 */
@Stable
class DeskResize {
    var framed by mutableStateOf<String?>(null)
    var liveKey by mutableStateOf<String?>(null)
        private set
    var live by mutableStateOf(Rect.Zero)
    var start = Rect.Zero
        private set
    var settlingKey by mutableStateOf<String?>(null)
    var from = Rect.Zero
    val settle = Animatable(1f)

    fun begin(key: String, rect: Rect) {
        liveKey = key
        start = rect
        live = rect
    }

    fun end() { liveKey = null }

    /**
     * Where the card under the fingers shows, given its place in the grid ([slot]): there, at the
     * live size, as a widget grows from where it sits. A card in the right half grows to the left,
     * so it never runs off the screen ([middle]: the grid's middle).
     */
    fun drawnAt(slot: Rect, middle: Float): Rect {
        val left = if (slot.left >= middle) slot.right - live.width else slot.left
        return Rect(left, slot.top, left + live.width, slot.top + live.height)
    }
}

/** [r] kept between [left] and [right]: a dragged edge stops there, a pinched card slides back in. */
internal fun keepAcross(r: Rect, left: Float, right: Float, edges: Int): Rect = when {
    edges != 0 -> Rect(maxOf(r.left, left), r.top, minOf(r.right, right), r.bottom)
    r.left < left -> r.translate(left - r.left, 0f)
    r.right > right -> r.translate(right - r.right, 0f)
    else -> r
}

private fun LazyStaggeredGridItemInfo.rect() =
    Rect(offset.x.toFloat(), offset.y.toFloat(), (offset.x + size.width).toFloat(), (offset.y + size.height).toFloat())

/**
 * The desk's resizing touches, seen before the cards': a framed card's edge or corner dragged with one
 * finger, or any card stretched or pinched with two (each axis follows the fingers' own spread). The
 * card follows live; on letting go [onCommit] gets its key and the size it was left at, and it is framed. A touch away
 * from the framed card takes the frame away and is otherwise left alone, as is every one-finger touch
 * that is not on a frame's edge: scrolling, tapping, long press and carrying cards work as before.
 */
internal fun Modifier.deskResizing(
    grid: LazyStaggeredGridState,
    r: DeskResize,
    resizable: () -> Set<String>,
    bounds: () -> Pair<Size, Size>,
    onStart: () -> Unit,
    onCommit: (String, Rect) -> Unit,
): Modifier = pointerInput(Unit) {
    val reach = 24.dp.toPx()
    // the cards' own margin: a resized card never leaves the screen
    val side = 16.dp.toPx()
    awaitEachGesture {
        val right = grid.layoutInfo.viewportSize.width - side
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val items = grid.layoutInfo.visibleItemsInfo
        // one finger on the framed card's edge: that edge (or corner) follows it
        val framed = r.framed?.let { k -> items.firstOrNull { it.key == k } }
        val edges = framed?.let { resizeEdges(down.position, it.rect(), reach) } ?: 0
        if (framed != null && edges == 0 && !framed.rect().contains(down.position)) r.framed = null
        if (edges != 0) {
            down.consume()
            r.begin(framed!!.key as String, framed.rect())
            onStart()
            var last = down.position
            var second = false
            while (true) {
                val ev = awaitPointerEvent(PointerEventPass.Initial)
                val c = ev.changes.firstOrNull { it.id == down.id } ?: break
                if (!c.pressed) break
                // a second finger: a stretch that began on the frame, not an edge dragged
                second = ev.changes.count { it.pressed } > 1
                if (second) {
                    ev.changes.forEach { it.consume() }
                    break
                }
                val (min, max) = bounds()
                r.live = keepAcross(dragEdges(r.live, edges, c.position - last, min, max), side, right, edges)
                last = c.position
                ev.changes.forEach { it.consume() }
            }
            if (!second) {
                commit(grid, r, framed.key as String, onCommit)
                return@awaitEachGesture
            }
        }
        // two fingers on a card: it stretches and shrinks between them
        val card = (if (edges != 0) framed else items.firstOrNull { it.rect().contains(down.position) && it.key in resizable() })
            ?: return@awaitEachGesture
        var spread0: Offset? = null
        var mid0 = Offset.Zero
        while (true) {
            val ev = awaitPointerEvent(PointerEventPass.Initial)
            val held = ev.changes.filter { it.pressed }
            if (held.isEmpty()) break
            if (held.size < 2) {
                if (spread0 != null) ev.changes.forEach { it.consume() }
                continue
            }
            val a = held[0].position
            val b = held[1].position
            val spread = Offset(abs(a.x - b.x), abs(a.y - b.y))
            val mid = (a + b) / 2f
            if (spread0 == null) {
                // the first finger carries the card by now: it is moved, not resized
                if (edges == 0 && card.key !in resizable()) return@awaitEachGesture
                spread0 = spread
                mid0 = mid
                // from an edge drag it is already under way, at the size that left it
                r.begin(card.key as String, if (edges != 0) r.live else card.rect())
                if (edges == 0) onStart()
            }
            val s0 = spread0
            // fingers side by side stretch the width only, one above the other the height; diagonal: both
            val sx = if (s0.x > reach * 2) spread.x / s0.x else 1f
            val sy = if (s0.y > reach * 2) spread.y / s0.y else 1f
            val st = r.start
            val (min, max) = bounds()
            val w = (st.width * sx).coerceIn(min.width, max.width)
            val h = (st.height * sy).coerceIn(min.height, max.height)
            // the point between the fingers keeps its place on the card, as the card grows about it
            val fx = (mid0.x - st.left) / st.width
            val fy = (mid0.y - st.top) / st.height
            r.live = keepAcross(Rect(Offset(mid.x - fx * w, mid.y - fy * h), Size(w, h)), side, right, 0)
            ev.changes.forEach { it.consume() }
        }
        if (spread0 != null || edges != 0) commit(grid, r, card.key as String, onCommit)
    }
}

/** Let go: the card's size, and where it shows now, so it glides from there into its new place. */
private fun commit(grid: LazyStaggeredGridState, r: DeskResize, key: String, onCommit: (String, Rect) -> Unit) {
    val slot = grid.layoutInfo.visibleItemsInfo.firstOrNull { it.key == key }?.rect()
    r.framed = key
    onCommit(key, slot?.let { r.drawnAt(it, grid.layoutInfo.viewportSize.width / 2f) } ?: r.live)
}

/**
 * A card as it is resized. Under the fingers it is laid out for real at the live size (its text and
 * rows re-flow) and drawn in its own place (see [DeskResize.drawnAt]), while that place in the grid grows and shrinks with
 * it (the desk gives it a whole row past [WideAt] lanes), so the other cards make room as it goes.
 * Let go, it glides from where the fingers left it into its place. Framed, it shows its resize frame.
 */
fun Modifier.resized(r: DeskResize, key: String, grid: LazyStaggeredGridState, edge: Color): Modifier = this
    .zIndex(if (r.liveKey == key || r.settlingKey == key || r.framed == key) 2f else 0f)
    .graphicsLayer {
        val live = r.liveKey == key
        if (!live && r.settlingKey != key) return@graphicsLayer
        val info = grid.layoutInfo.visibleItemsInfo.firstOrNull { it.key == key } ?: return@graphicsLayer
        val to = info.rect()
        if (live) {
            // it grows from its own place, which moves as the others make room
            translationX = r.drawnAt(to, grid.layoutInfo.viewportSize.width / 2f).left - to.left
            return@graphicsLayer
        }
        val now = lerp(r.from, to, r.settle.value)
        transformOrigin = TransformOrigin(0f, 0f)
        translationX = now.left - to.left
        translationY = now.top - to.top
        scaleX = now.width / to.width
        scaleY = now.height / to.height
    }
    .layout { measurable, constraints ->
        if (r.liveKey != key) {
            val p = measurable.measure(constraints)
            return@layout layout(p.width, p.height) { p.place(0, 0) }
        }
        val now = r.live
        val p = measurable.measure(Constraints.fixed(now.width.roundToInt(), now.height.roundToInt()))
        // the grid sees the live height (and the lane or row it is given): the others move to make room
        val h = now.height.roundToInt().coerceIn(constraints.minHeight, constraints.maxHeight)
        layout(if (constraints.hasBoundedWidth) constraints.maxWidth else p.width, h) { p.place(0, 0) }
    }
    .then(if (r.framed == key || r.liveKey == key) Modifier.resizeFrame(edge) else Modifier)

/**
 * The resize frame: the card's outline and a small grip at the middle of each edge. A wide card's sides
 * sit near the screen's edges, where Android takes a swipe as Back: there the grips are kept for the card.
 */
private fun Modifier.resizeFrame(edge: Color): Modifier = this
    .systemGestureExclusion { c -> sideGrip(c.size.width, c.size.height, 0f) }
    .systemGestureExclusion { c -> sideGrip(c.size.width, c.size.height, c.size.width.toFloat()) }
    .drawWithContent {
    drawContent()
    val outline = CardShape.createOutline(size, layoutDirection, this)
    drawOutline(outline, edge, style = Stroke(2.dp.toPx()))
    val long = 28.dp.toPx()
    val thick = 6.dp.toPx()
    val round = CornerRadius(thick / 2f)
    val w = size.width
    val h = size.height
    drawRoundRect(edge, Offset(-thick / 2f, h / 2f - long / 2f), Size(thick, long), round)
    drawRoundRect(edge, Offset(w - thick / 2f, h / 2f - long / 2f), Size(thick, long), round)
    drawRoundRect(edge, Offset(w / 2f - long / 2f, -thick / 2f), Size(long, thick), round)
    drawRoundRect(edge, Offset(w / 2f - long / 2f, h - thick / 2f), Size(long, thick), round)
}

// shortcut: Android honours at most 200 dp of Back exclusion per screen edge, so only the middle of each
// side is kept; a corner grabbed right at the screen's edge can still go Back.
private fun sideGrip(w: Int, h: Int, x: Float): Rect {
    val dp = android.content.res.Resources.getSystem().displayMetrics.density
    val half = minOf(h / 2f, 96 * dp)
    val reach = 32 * dp
    return Rect(x - reach, h / 2f - half, x + reach, h / 2f + half)
}
