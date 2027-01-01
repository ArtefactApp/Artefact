package com.chethan616.clearpdf.ui.notes

import android.graphics.Bitmap
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.pdf.PdfDocument
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.util.lerp
import com.chethan616.artefact.rustui.R
import com.chethan616.clearpdf.ui.theme.Candy
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import java.io.File
import java.util.UUID
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

// ---- the map ---------------------------------------------------------------------------------------

/** The most ideas a map holds (a note is not a database). */
private const val MAX_NODES = 400

/** The branch colours, in the order a map's first ideas take them. */
private val BranchColors = listOf(Candy.Sky, Candy.Bubblegum, Candy.Mint, Candy.Tangerine, Candy.Grape, Candy.Lemon, Candy.Tomato, Candy.Lime)

internal fun branchColor(i: Int): Color = if (i < 0) Candy.Sky else BranchColors[i % BranchColors.size]

/**
 * One idea of a mind map: its words, the colour picked for it (-1: its branch's), whether its
 * branch is folded away, and how far it was dragged from where the map would put it (dp). The rest
 * is set by [layoutMind] each time the map changes.
 */
internal class MindNode(var text: String, val id: String = UUID.randomUUID().toString().take(12)) {
    val children = ArrayList<MindNode>()
    var color = -1
    var collapsed = false
    var dx = 0f
    var dy = 0f

    // how its words are set (#156); each default is the map's own way for the idea's depth
    /** Bold or not; null: the depth's own weight. */
    var bold: Boolean? = null
    var italic = false
    var underline = false
    var strike = false
    /** A step on the depth's size (1: as the map sets it). */
    var size = 1f
    /** The words' colour (ARGB), 0: the map's own. */
    var ink = 0
    /** A highlight behind the words (ARGB), 0: none. */
    var mark = 0
    /** -1 start, 0 centre (the map's own), 1 end. */
    var align = 0

    /** Whether the words are set some way of their own. */
    val styled: Boolean get() = bold != null || italic || underline || strike || size != 1f || ink != 0 || mark != 0 || align != 0

    // set out by layoutMind, in pixels
    var parent: MindNode? = null
    var depth = 0
    var tint = 0
    var side = 1
    var left = 0f
    var top = 0f
    var width = 0f
    var height = 0f
    var span = 0f
    var hidden = 0
    var words: StaticLayout? = null
    var wordsKey = ""

    val cx: Float get() = left + width / 2f
    val cy: Float get() = top + height / 2f
    val right: Float get() = left + width
    val bottom: Float get() = top + height

    fun find(id: String): MindNode? {
        if (this.id == id) return this
        for (c in children) c.find(id)?.let { return it }
        return null
    }

    fun count(): Int = 1 + children.sumOf { it.count() }

    /** Whether [n] is this idea or one under it. */
    fun holds(n: MindNode): Boolean = this === n || children.any { it.holds(n) }
}

/** How a map is set out (#156). [key] is how it is kept in the note. */
internal enum class MapLayout(val key: String) {
    /** The centre in the middle, ideas to both sides in turn. */
    Balanced("both"),
    /** Every idea to one side: a left-to-right logic chart. */
    Logic("right"),
    /** Top down: each idea's own ideas in a row under it. */
    Org("org"),
    /** An indented tree, each idea on a line of its own under the one before. */
    Tree("tree"),
    /** The first ideas along a line, their own ideas above and below it in turn. */
    Timeline("timeline"),
    /** The centre in the middle, the ideas around it on rings. */
    Radial("radial"),
}

/** Which way a map reads (#156): from its words (Auto), or left to right, or right to left. */
internal enum class MapDirection(val key: String) { Auto("auto"), Ltr("ltr"), Rtl("rtl") }

/** A mind map: its centre idea, how it is set out, and which way it reads. */
internal class MindDoc(val root: MindNode, var layout: MapLayout = MapLayout.Balanced, var direction: MapDirection = MapDirection.Auto) {
    /** Every idea to one side (the logic chart); kept for the older maps' "right". */
    var oneSided: Boolean
        get() = layout == MapLayout.Logic
        set(v) { layout = if (v) MapLayout.Logic else MapLayout.Balanced }

    /**
     * Whether the map reads right to left: as set, or (Auto) as its centre's words do, else its
     * ideas' first words that have a direction.
     */
    val rtl: Boolean
        get() = when (direction) {
            MapDirection.Ltr -> false
            MapDirection.Rtl -> true
            MapDirection.Auto -> firstStrongRtl(root.text) ?: run {
                fun walk(n: MindNode): Boolean? {
                    for (c in n.children) {
                        firstStrongRtl(c.text)?.let { return it }
                        walk(c)?.let { return it }
                    }
                    return null
                }
                walk(root)
            } ?: false
        }

    /** A new mind-map note holding this map. */
    fun asNote() = com.chethan616.clearpdf.notes.Note(
        UUID.randomUUID().toString(), com.chethan616.clearpdf.notes.NoteKind.Map,
        title = root.text.trim(), body = outline(), map = toJson(),
    )
}

/** Whether [s]'s first letter with a direction is right-to-left (Arabic, Hebrew…), null when none has one. */
internal fun firstStrongRtl(s: String): Boolean? {
    for (ch in s) {
        when (Character.getDirectionality(ch)) {
            Character.DIRECTIONALITY_RIGHT_TO_LEFT, Character.DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC -> return true
            Character.DIRECTIONALITY_LEFT_TO_RIGHT -> return false
        }
    }
    return null
}

private fun MindNode.json(): JSONObject = JSONObject().apply {
    put("id", id)
    put("t", text)
    if (color >= 0) put("c", color)
    if (collapsed) put("f", true)
    bold?.let { put("b", it) }
    if (italic) put("i", true)
    if (underline) put("u", true)
    if (strike) put("s", true)
    if (size != 1f) put("z", size.toDouble())
    if (ink != 0) put("tc", ink)
    if (mark != 0) put("hc", mark)
    if (align != 0) put("al", align)
    if (dx != 0f) put("dx", dx.toDouble())
    if (dy != 0f) put("dy", dy.toDouble())
    if (children.isNotEmpty()) put("k", JSONArray().apply { children.forEach { put(it.json()) } })
}

private fun JSONObject.node(budget: IntArray): MindNode = MindNode(optString("t"), optString("id").ifEmpty { UUID.randomUUID().toString().take(12) }).also { n ->
    n.color = optInt("c", -1)
    n.collapsed = optBoolean("f")
    if (has("b")) n.bold = optBoolean("b")
    n.italic = optBoolean("i")
    n.underline = optBoolean("u")
    n.strike = optBoolean("s")
    n.size = optDouble("z", 1.0).toFloat().coerceIn(0.5f, 2.5f)
    n.ink = optInt("tc", 0)
    n.mark = optInt("hc", 0)
    n.align = optInt("al", 0).coerceIn(-1, 1)
    n.dx = optDouble("dx", 0.0).toFloat()
    n.dy = optDouble("dy", 0.0).toFloat()
    optJSONArray("k")?.let { a ->
        for (i in 0 until a.length()) {
            if (budget[0]-- <= 0) break
            n.children.add(a.getJSONObject(i).node(budget))
        }
    }
}

/** The map as it is kept in its note. */
internal fun MindDoc.toJson(): String =
    JSONObject().put("v", 1).put("layout", layout.key).apply { if (direction != MapDirection.Auto) put("dir", direction.key) }
        .put("root", root.json()).toString()

/** The map's ideas as an indented outline (two spaces a level): the note's body, for search and sharing. */
internal fun MindDoc.outline(): String = buildString {
    fun walk(n: MindNode, depth: Int) {
        for (c in n.children) {
            if (c.text.isNotBlank()) {
                repeat(depth) { append("  ") }
                append(c.text.replace('\n', ' ').trim()).append('\n')
            }
            walk(c, depth + 1)
        }
    }
    walk(root, 0)
}.trimEnd()

/**
 * An OPML outline (what desktop outliners and mind-map apps export) as a map: its `outline`
 * elements nested as ideas, each named by its `text` (or `title`) attribute. One top outline is
 * the centre; several hang from a centre named by the head's `title`. Null when it has no outline.
 * Read with a small tokenizer rather than an XML parser, so a damaged file still gives what it can.
 */
internal fun mindFromOpml(xml: String): MindDoc? {
    fun unescape(s: String): String = Regex("&(#x[0-9a-fA-F]+|#\\d+|amp|lt|gt|quot|apos);").replace(s) { m ->
        val e = m.groupValues[1]
        when {
            e == "amp" -> "&"
            e == "lt" -> "<"
            e == "gt" -> ">"
            e == "quot" -> "\""
            e == "apos" -> "'"
            e.startsWith("#x") -> e.drop(2).toIntOrNull(16)?.let { String(Character.toChars(it)) } ?: m.value
            else -> e.drop(1).toIntOrNull()?.let { String(Character.toChars(it)) } ?: m.value
        }
    }
    val attr = Regex("""([A-Za-z_:][-\w:.]*)\s*=\s*(?:"([^"]*)"|'([^']*)')""")
    fun attrs(s: String): Map<String, String> = attr.findAll(s).associate { it.groupValues[1].lowercase() to unescape(it.groupValues[2].ifEmpty { it.groupValues[3] }) }
    val title = Regex("<title>(.*?)</title>", RegexOption.DOT_MATCHES_ALL).find(xml)?.groupValues?.get(1)?.let { unescape(it).trim() }.orEmpty()
    val holder = MindNode(title)
    val path = ArrayList<MindNode>().apply { add(holder) }
    var count = 0
    for (m in Regex("""<(/?)outline\b([^>]*?)(/?)>""", RegexOption.IGNORE_CASE).findAll(xml)) {
        val closing = m.groupValues[1] == "/"
        if (closing) {
            if (path.size > 1) path.removeAt(path.lastIndex)
            continue
        }
        if (++count > MAX_NODES) break
        val a = attrs(m.groupValues[2])
        val node = MindNode((a["text"] ?: a["title"] ?: "").replace('\n', ' ').trim())
        path.last().children.add(node)
        if (m.groupValues[3] != "/") path.add(node)
    }
    if (holder.children.isEmpty()) return null
    // one top outline is the centre itself
    return MindDoc(holder.children.singleOrNull() ?: holder)
}

// ---- laid out --------------------------------------------------------------------------------------

/** A map set out: every idea shown (in drawing order) with its box placed, and the room they take. */
internal class MindLayout(val doc: MindDoc, val density: Float, val nodes: List<MindNode>, val bounds: RectF, val rtl: Boolean = false) {
    /** The idea at ([x], [y]), the one drawn on top; [skip]'s branch is looked through (an idea being dragged). */
    fun hit(x: Float, y: Float, slop: Float, skip: MindNode? = null): MindNode? =
        nodes.lastOrNull { (skip == null || !skip.holds(it)) && x >= it.left - slop && x <= it.right + slop && y >= it.top - slop && y <= it.bottom + slop }

    /** The folded idea whose count badge is at ([x], [y]). */
    fun badgeAt(x: Float, y: Float): MindNode? =
        nodes.firstOrNull { it.hidden > 0 && hypot(x - badgeX(it), y - it.cy) <= 17f * density }
}

private fun badgeX(n: MindNode) = if (n.side >= 0) n.right else n.left

/** The app's own face (Plus Jakarta Sans) for the map's words, once a screen has loaded it. */
internal object MapType {
    @Volatile
    private var base: Typeface? = null

    val loaded: Boolean get() = base != null

    fun load(context: android.content.Context) {
        if (base == null) base = runCatching { androidx.core.content.res.ResourcesCompat.getFont(context, R.font.outfit) }.getOrNull()
    }

    fun face(weight: Int): Typeface = Typeface.create(base ?: Typeface.DEFAULT, weight, false)
}

private fun wordsPaint(d: Float, depth: Int) = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
    textSize = when (depth) {
        0 -> 19f
        1 -> 16f
        else -> 15f
    } * d
    typeface = MapType.face(if (depth == 0) 800 else if (depth == 1) 700 else 500)
}

/**
 * Sets [doc] out the way mind maps are drawn: the centre in the middle, its ideas branching out to
 * the right and the left in turn (or all to the right), each idea's own ideas stacked beside it and
 * centred on it. A dragged idea keeps its offset, and its branch moves with it. Words wrap past a
 * width and are measured once until they change.
 */
internal fun layoutMind(doc: MindDoc, d: Float, rootHint: String, hint: String): MindLayout {
    val paints = Array(3) { wordsPaint(d, it) }
    val shown = ArrayList<MindNode>()
    val rtl = doc.rtl
    // each idea's words read their own way (mixed Arabic and English in one idea come out right);
    // a right-to-left map's ideas start at the right
    val direction = when (doc.direction) {
        MapDirection.Ltr -> android.text.TextDirectionHeuristics.FIRSTSTRONG_LTR
        MapDirection.Rtl -> android.text.TextDirectionHeuristics.FIRSTSTRONG_RTL
        MapDirection.Auto -> if (rtl) android.text.TextDirectionHeuristics.FIRSTSTRONG_RTL else android.text.TextDirectionHeuristics.FIRSTSTRONG_LTR
    }
    fun measure(n: MindNode, parent: MindNode?, depth: Int, branch: Int) {
        n.parent = parent
        n.depth = depth
        n.tint = when {
            depth == 0 -> -1
            n.color >= 0 -> n.color
            depth == 1 -> branch
            else -> parent!!.tint
        }
        val plain = n.text.ifBlank { if (depth == 0) rootHint else hint }
        val key = "$d|$depth|${MapType.loaded}|${n.text.isBlank()}|$plain|${n.bold}|${n.italic}|${n.underline}|${n.strike}|${n.size}|${n.mark}|${n.align}|$rtl|${doc.direction}"
        if (n.words == null || n.wordsKey != key) {
            val base = paints[depth.coerceAtMost(2)]
            // the idea's own style on the depth's (#156)
            val p = if (n.bold == null && !n.italic && !n.underline && !n.strike && n.size == 1f) base else TextPaint(base).apply {
                n.bold?.let { typeface = MapType.face(if (it) 800 else 400) }
                if (n.italic) textSkewX = -0.22f
                isUnderlineText = n.underline
                isStrikeThruText = n.strike
                textSize = base.textSize * n.size
            }
            val words: CharSequence = if (n.mark == 0 || n.text.isBlank()) plain else android.text.SpannableString(plain).apply {
                setSpan(android.text.style.BackgroundColorSpan(n.mark), 0, plain.length, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            val max = (if (depth == 0) 240f else 210f) * d * n.size.coerceAtLeast(1f)
            val w = ceil(min(Layout.getDesiredWidth(words, p), max)).toInt().coerceAtLeast(1)
            n.words = StaticLayout.Builder.obtain(words, 0, words.length, p, w)
                .setAlignment(
                    when (n.align) {
                        -1 -> Layout.Alignment.ALIGN_NORMAL
                        1 -> Layout.Alignment.ALIGN_OPPOSITE
                        else -> Layout.Alignment.ALIGN_CENTER
                    },
                )
                .setTextDirection(direction)
                .setIncludePad(false)
                .setMaxLines(6)
                .setEllipsize(TextUtils.TruncateAt.END)
                .build()
            n.wordsKey = key
        }
        val padX = when (depth) {
            0 -> 26f
            1 -> 18f
            else -> 14f
        } * d
        val padY = when (depth) {
            0 -> 16f
            1 -> 11f
            else -> 9f
        } * d
        val words2 = n.words!!
        n.width = max(words2.width + padX * 2f, (if (depth == 0) 96f else 56f) * d)
        n.height = words2.height + padY * 2f
        n.hidden = if (n.collapsed) n.count() - 1 else 0
        shown.add(n)
        if (!n.collapsed) n.children.forEachIndexed { i, c -> measure(c, n, depth + 1, if (depth == 0) i else branch) }
    }
    measure(doc.root, null, 0, 0)

    val gapRoot = 24f * d
    val gap = 12f * d
    fun spans(n: MindNode): Float {
        val kids = if (n.collapsed) emptyList() else n.children
        val inner = kids.sumOf { spans(it).toDouble() }.toFloat() + (if (n.depth == 0) gapRoot else gap) * (kids.size - 1).coerceAtLeast(0)
        n.span = max(n.height, inner)
        return n.span
    }
    spans(doc.root)

    fun place(n: MindNode, side: Int, edge: Float, centreY: Float) {
        n.side = side
        val reach = (if (n.depth == 1) 64f else 40f) * d
        n.left = if (side > 0) edge + reach else edge - reach - n.width
        n.top = centreY - n.height / 2f
        if (n.collapsed || n.children.isEmpty()) return
        val total = n.children.sumOf { it.span.toDouble() }.toFloat() + gap * (n.children.size - 1)
        var y = centreY - total / 2f
        for (c in n.children) {
            place(c, side, if (side > 0) n.right else n.left, y + c.span / 2f)
            y += c.span + gap
        }
    }
    val root = doc.root
    root.side = 0
    root.left = -root.width / 2f
    root.top = -root.height / 2f
    when (doc.layout) {
        MapLayout.Balanced, MapLayout.Logic -> if (!root.collapsed) {
            for (side in intArrayOf(1, -1)) {
                val kids = root.children.filterIndexed { i, _ -> if (side > 0) doc.oneSided || i % 2 == 0 else !doc.oneSided && i % 2 == 1 }
                if (kids.isEmpty()) continue
                val total = kids.sumOf { it.span.toDouble() }.toFloat() + gapRoot * (kids.size - 1)
                var y = -total / 2f
                for (c in kids) {
                    place(c, side, if (side > 0) root.right else root.left, y + c.span / 2f)
                    y += c.span + gapRoot
                }
            }
        }
        MapLayout.Org -> layoutOrg(root, d)
        MapLayout.Tree -> layoutTree(root, d)
        MapLayout.Timeline -> layoutTimeline(root, d)
        MapLayout.Radial -> layoutRadial(root, d)
    }
    // right to left: the whole map mirrored, so its branches grow to the left (dragged offsets are
    // the screen's, so they are added after)
    if (rtl) for (n in shown) {
        n.left = -(n.left + n.width)
        n.side = -n.side
    }
    // dragged ideas, with their branches
    fun shift(n: MindNode, ox: Float, oy: Float) {
        val x = ox + n.dx * d
        val y = oy + n.dy * d
        n.left += x
        n.top += y
        if (!n.collapsed) n.children.forEach { shift(it, x, y) }
    }
    shift(root, 0f, 0f)

    val bounds = RectF(root.left, root.top, root.right, root.bottom)
    for (n in shown) {
        bounds.union(n.left, n.top, n.right, n.bottom)
        if (n.hidden > 0) bounds.union(badgeX(n) - 12f * d, n.cy - 12f * d, badgeX(n) + 12f * d, n.cy + 12f * d)
    }
    return MindLayout(doc, d, shown, bounds, rtl)
}

/** The shown ideas under [n] (its own, unless it is folded). */
private fun MindNode.shownKids(): List<MindNode> = if (collapsed) emptyList() else children

/** Top down (#156): each idea centred over the row of its own ideas. */
private fun layoutOrg(root: MindNode, d: Float) {
    val gap = 14f * d
    fun width(n: MindNode): Float {
        val kids = n.shownKids()
        val inner = kids.sumOf { width(it).toDouble() }.toFloat() + gap * (kids.size - 1).coerceAtLeast(0)
        n.span = max(n.width, inner)
        return n.span
    }
    width(root)
    fun place(n: MindNode, cx: Float, top: Float) {
        n.side = 1
        n.left = cx - n.width / 2f
        n.top = top
        val kids = n.shownKids()
        if (kids.isEmpty()) return
        val total = kids.sumOf { it.span.toDouble() }.toFloat() + gap * (kids.size - 1)
        var x = cx - total / 2f
        val below = n.bottom + (if (n.depth == 0) 56f else 40f) * d
        for (c in kids) {
            place(c, x + c.span / 2f, below)
            x += c.span + gap
        }
    }
    place(root, 0f, -root.height / 2f)
}

/** An indented tree (#156): the centre at the top, each idea on its own line, a step in from its parent. */
private fun layoutTree(root: MindNode, d: Float) {
    val step = 30f * d
    val gap = 10f * d
    var y = root.bottom + 18f * d
    fun place(n: MindNode) {
        for (c in n.shownKids()) {
            c.side = 1
            c.left = n.left + step
            c.top = y
            y = c.bottom + gap
            place(c)
        }
    }
    root.left = 0f
    place(root)
}

/**
 * A timeline (#156): the centre at the start, its ideas along a line after it, and their own ideas
 * stacked under and over the line in turn, each a step in from the one it belongs to.
 */
private fun layoutTimeline(root: MindNode, d: Float) {
    val reach = 56f * d
    val apart = 28f * d
    val off = 26f * d
    val step = 22f * d
    val gap = 10f * d
    root.left = -root.width
    var x = root.right + reach
    root.shownKids().forEachIndexed { i, stop ->
        stop.side = 1
        stop.left = x
        stop.top = -stop.height / 2f
        val down = i % 2 == 0
        var y = if (down) stop.bottom + off else stop.top - off
        var right = stop.right
        fun place(n: MindNode, indent: Float) {
            for (c in n.shownKids()) {
                c.side = 1
                c.left = stop.left + indent
                if (down) {
                    c.top = y
                    y = c.bottom + gap
                } else {
                    c.top = y - c.height
                    y = c.top - gap
                }
                right = max(right, c.right)
                place(c, indent + step)
            }
        }
        place(stop, step)
        x = right + apart
    }
}

/**
 * A radial map (#156): the centre in the middle, each ring of ideas round it, every idea given a
 * share of its parent's arc by how many ideas end under it, so a big branch has the room it needs.
 */
private fun layoutRadial(root: MindNode, d: Float) {
    fun leaves(n: MindNode): Int {
        val kids = n.shownKids()
        n.span = if (kids.isEmpty()) 1f else kids.sumOf { leaves(it) }.toFloat()
        return n.span.toInt()
    }
    leaves(root)
    // each ring far enough out for the ideas on it to sit side by side
    val ringWidth = HashMap<Int, Float>()
    fun widths(n: MindNode) {
        for (c in n.shownKids()) {
            ringWidth[c.depth] = (ringWidth[c.depth] ?: 0f) + max(c.width, c.height) + 18f * d
            widths(c)
        }
    }
    widths(root)
    val radius = HashMap<Int, Float>()
    var r = max(root.width, root.height) / 2f
    for (depth in 1..(ringWidth.keys.maxOrNull() ?: 0)) {
        r = max(r + 120f * d, (ringWidth[depth] ?: 0f) / (2f * Math.PI.toFloat()))
        radius[depth] = r
    }
    fun place(n: MindNode, from: Float, to: Float) {
        val kids = n.shownKids()
        if (kids.isEmpty()) return
        var a = from
        val each = (to - from) / n.span
        for (c in kids) {
            val share = each * c.span
            val mid = a + share / 2f
            val rr = radius[c.depth] ?: 0f
            val cx = rr * kotlin.math.cos(mid)
            val cy = rr * kotlin.math.sin(mid)
            c.side = if (cx >= 0f) 1 else -1
            c.left = cx - c.width / 2f
            c.top = cy - c.height / 2f
            place(c, a, a + share)
            a += share
        }
    }
    // the first idea at the top, the rest round clockwise
    place(root, -Math.PI.toFloat() / 2f, 3f * Math.PI.toFloat() / 2f)
}

// ---- drawn -----------------------------------------------------------------------------------------

/** A branch from ([x0], [y0]) to ([x1], [y1]): a soft S-curve that thins from [w0] to [w1]. */
private fun taper(path: Path, x0: Float, y0: Float, x1: Float, y1: Float, w0: Float, w1: Float) {
    val mx = (x0 + x1) / 2f
    taper(path, x0, y0, mx, y0, mx, y1, x1, y1, w0, w1)
}

/** A branch along the curve from ([x0], [y0]) to ([x1], [y1]) through two handles, thinning from [w0] to [w1]. */
private fun taper(path: Path, x0: Float, y0: Float, ax: Float, ay: Float, bx: Float, by: Float, x1: Float, y1: Float, w0: Float, w1: Float) {
    path.reset()
    val steps = 22
    val xs = FloatArray(steps + 1)
    val ys = FloatArray(steps + 1)
    for (i in 0..steps) {
        val t = i / steps.toFloat()
        val u = 1f - t
        xs[i] = u * u * u * x0 + 3f * u * u * t * ax + 3f * u * t * t * bx + t * t * t * x1
        ys[i] = u * u * u * y0 + 3f * u * u * t * ay + 3f * u * t * t * by + t * t * t * y1
    }
    val lx = FloatArray(steps + 1)
    val ly = FloatArray(steps + 1)
    val rx = FloatArray(steps + 1)
    val ry = FloatArray(steps + 1)
    for (i in 0..steps) {
        val a = max(i - 1, 0)
        val b = min(i + 1, steps)
        var tx = xs[b] - xs[a]
        var ty = ys[b] - ys[a]
        val len = hypot(tx, ty).coerceAtLeast(0.001f)
        tx /= len
        ty /= len
        val half = lerp(w0, w1, i / steps.toFloat()) / 2f
        lx[i] = xs[i] - ty * half
        ly[i] = ys[i] + tx * half
        rx[i] = xs[i] + ty * half
        ry[i] = ys[i] - tx * half
    }
    path.moveTo(lx[0], ly[0])
    for (i in 1..steps) path.lineTo(lx[i], ly[i])
    for (i in steps downTo 0) path.lineTo(rx[i], ry[i])
    path.close()
    path.addCircle(x1, y1, w1 / 2f, Path.Direction.CW)
}

/**
 * Draws [layout] on [canvas] (the screen, a picture or a PDF page alike): branches that thin as
 * they go out, in their branch's colour; the centre as a dark capsule, its first ideas filled with
 * their colour, the rest as cards edged with it. A folded idea carries the count of what it hides;
 * [selected] wears a ring, and [target] (where a dragged idea would go) a green one.
 */
internal fun drawMind(canvas: android.graphics.Canvas, layout: MindLayout, dark: Boolean, selected: String? = null, target: String? = null, found: Set<String> = emptySet()) {
    val d = layout.density
    val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    val badge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 11f * d
        typeface = MapType.face(800)
        textAlign = Paint.Align.CENTER
        color = android.graphics.Color.WHITE
    }
    val path = Path()
    val box = RectF()
    val shape = layout.doc.layout
    val rtl = layout.rtl
    for (n in layout.nodes) {
        val p = n.parent ?: continue
        val toRight = n.cx >= p.cx
        val (w0, w1) = when (n.depth) {
            1 -> 8f to 3f
            2 -> 3.8f to 2f
            else -> 2.6f to 1.5f
        }
        // each layout's own branches (#156): sideways S-curves, down from the parent, elbows from
        // its edge, a line from stop to stop, or straight spokes out of the middle
        val elbowX = if (rtl) p.right - min(16f * d, p.width / 2f) else p.left + min(16f * d, p.width / 2f)
        when {
            shape == MapLayout.Org -> {
                val my = (p.bottom + n.top) / 2f
                taper(path, p.cx, p.bottom, p.cx, my, n.cx, my, n.cx, n.top, w0 * d, w1 * d)
            }
            shape == MapLayout.Tree || (shape == MapLayout.Timeline && n.depth >= 2) -> {
                val below = n.cy > p.cy
                val y0 = if (below) p.bottom else p.top
                val x1 = if (rtl) n.right else n.left
                taper(path, elbowX, y0, elbowX, n.cy, elbowX, n.cy, x1, n.cy, w0 * d, w1 * d)
            }
            shape == MapLayout.Timeline -> {
                // the line runs from stop to stop: from the one before, or from the centre
                val before = p.children.getOrNull(p.children.indexOf(n) - 1)
                val from = before ?: p
                val x0 = if (rtl) from.left else from.right
                val x1 = if (rtl) n.right else n.left
                taper(path, x0, from.cy, x1, n.cy, if (before == null) w0 * d else w1 * d * 1.6f, w1 * d * 1.6f)
            }
            shape == MapLayout.Radial -> {
                val ax = p.cx + (n.cx - p.cx) / 3f
                val ay = p.cy + (n.cy - p.cy) / 3f
                val bx = p.cx + (n.cx - p.cx) * 2f / 3f
                val by = p.cy + (n.cy - p.cy) * 2f / 3f
                taper(path, p.cx, p.cy, ax, ay, bx, by, n.cx, n.cy, w0 * d, w1 * d)
            }
            else -> {
                val x0 = if (p.depth == 0) p.cx + (if (toRight) 1f else -1f) * p.width * 0.3f else if (toRight) p.right else p.left
                val x1 = if (toRight) n.left else n.right
                taper(path, x0, p.cy, x1, n.cy, w0 * d, w1 * d)
            }
        }
        fill.color = branchColor(n.tint).copy(alpha = if (dark) 0.9f else 0.82f).toArgb()
        canvas.drawPath(path, fill)
    }
    val ink = if (dark) Color(0xFFF1F3F9) else Color(0xFF181B26)
    for (n in layout.nodes) {
        val colour = branchColor(n.tint)
        box.set(n.left, n.top, n.right, n.bottom)
        val radius = min(n.height / 2f, (if (n.depth == 0) 26f else if (n.depth == 1) 18f else 13f) * d)
        fill.color = Color.Black.copy(alpha = if (dark) 0.3f else 0.08f).toArgb()
        box.offset(0f, 2.5f * d)
        canvas.drawRoundRect(box, radius, radius, fill)
        box.offset(0f, -2.5f * d)
        val words: Color
        when (n.depth) {
            0 -> {
                fill.color = (if (dark) Color(0xFFF2F4FA) else Color(0xFF1E2233)).toArgb()
                words = if (dark) Color(0xFF14152B) else Color.White
            }
            1 -> {
                fill.color = colour.toArgb()
                words = if (colour.luminance() > 0.5f) Color(0xFF1B1B1F) else Color.White
            }
            else -> {
                fill.color = (if (dark) Color(0xFF242842) else Color.White).toArgb()
                words = ink
            }
        }
        canvas.drawRoundRect(box, radius, radius, fill)
        if (n.depth >= 2) {
            stroke.strokeWidth = 1.6f * d
            stroke.color = colour.copy(alpha = 0.8f).toArgb()
            canvas.drawRoundRect(box, radius, radius, stroke)
        }
        n.words?.let { w ->
            val own = if (n.ink != 0 && n.text.isNotBlank()) Color(n.ink) else words
            w.paint.color = (if (n.text.isBlank()) words.copy(alpha = 0.5f) else own).toArgb()
            canvas.save()
            canvas.translate(n.cx - w.width / 2f, n.cy - w.height / 2f)
            w.draw(canvas)
            canvas.restore()
        }
        if (n.hidden > 0) {
            val bx = badgeX(n)
            fill.color = (if (n.depth == 0) Candy.Sky else colour).toArgb()
            canvas.drawCircle(bx, n.cy, 11f * d, fill)
            stroke.strokeWidth = 2f * d
            stroke.color = (if (dark) Color(0xFF14152B) else Color.White).toArgb()
            canvas.drawCircle(bx, n.cy, 11f * d, stroke)
            val label = if (n.hidden > 99) "99+" else n.hidden.toString()
            canvas.drawText(label, bx, n.cy - (badge.descent() + badge.ascent()) / 2f, badge)
        }
        if (n.id == selected || n.id == target || n.id in found) {
            val ring = 5f * d
            stroke.strokeWidth = 2.5f * d
            stroke.color = (if (n.id == target) Candy.Mint else if (n.id == selected) Candy.Sky else Candy.Tangerine).toArgb()
            box.inset(-ring, -ring)
            canvas.drawRoundRect(box, radius + ring, radius + ring, stroke)
        }
    }
}

/** [text] as a map: an OPML outline, or an Excalidraw drawing (#162). */
internal fun mindFromFile(text: String): MindDoc? =
    if (text.trimStart().startsWith("{")) mindFromExcalidraw(text) else mindFromOpml(text)

/**
 * An Excalidraw drawing as a map (#162): each shape's words (or a lone text) an idea, each arrow
 * from one to another a branch. The centre is the idea no arrow points to with the most leaving it
 * (else the first); ideas no arrow reaches hang from the centre; a loop is cut where it closes.
 * Deleted elements are skipped. Null when the file holds no words at all.
 */
internal fun mindFromExcalidraw(json: String): MindDoc? {
    val o = runCatching { JSONObject(json) }.getOrNull() ?: return null
    if (o.optString("type") != "excalidraw" && !o.has("elements")) return null
    val elements = o.optJSONArray("elements") ?: return null
    val all = (0 until elements.length()).mapNotNull { elements.optJSONObject(it) }.filter { !it.optBoolean("isDeleted") }
    val byId = all.associateBy { it.optString("id") }
    fun words(e: JSONObject) = (e.optString("originalText").ifEmpty { e.optString("text") }).replace('\n', ' ').trim()
    // an idea for each shape holding words, and each text standing on its own
    val ideas = LinkedHashMap<String, MindNode>()
    for (e in all) {
        when (e.optString("type")) {
            "text" -> {
                val holder = e.optString("containerId").takeIf { it.isNotEmpty() && it != "null" }
                val t = words(e)
                if (t.isEmpty()) continue
                // words inside a shape name the shape; an arrow's label is left to the arrow
                val key = holder?.takeIf { byId[it]?.optString("type") !in setOf("arrow", "line") } ?: if (holder == null) e.optString("id") else continue
                ideas[key] = MindNode(t)
            }
        }
    }
    if (ideas.isEmpty()) return null
    if (ideas.size > MAX_NODES) return null
    // arrows from idea to idea (bound to a shape, or to a text standing alone)
    val edges = ArrayList<Pair<String, String>>()
    for (e in all) {
        if (e.optString("type") != "arrow") continue
        val from = e.optJSONObject("startBinding")?.optString("elementId")?.let { id -> byId[id]?.optString("containerId")?.takeIf { it.isNotEmpty() && it != "null" } ?: id }
        val to = e.optJSONObject("endBinding")?.optString("elementId")?.let { id -> byId[id]?.optString("containerId")?.takeIf { it.isNotEmpty() && it != "null" } ?: id }
        if (from != null && to != null && from != to && from in ideas && to in ideas) edges.add(from to to)
    }
    val incoming = edges.groupingBy { it.second }.eachCount()
    val outgoing = edges.groupingBy { it.first }.eachCount()
    val rootId = ideas.keys.filter { (incoming[it] ?: 0) == 0 }.maxByOrNull { outgoing[it] ?: 0 } ?: ideas.keys.first()
    val placed = HashSet<String>().apply { add(rootId) }
    val queue = ArrayDeque<String>().apply { add(rootId) }
    while (queue.isNotEmpty()) {
        val at = queue.removeFirst()
        for ((from, to) in edges) {
            if (from != at || to in placed) continue
            placed.add(to)
            ideas.getValue(at).children.add(ideas.getValue(to))
            queue.add(to)
        }
    }
    // what no arrow reached hangs from the centre, in the drawing's order
    val root = ideas.getValue(rootId)
    for ((id, n) in ideas) if (id !in placed) root.children.add(n)
    return MindDoc(root)
}
