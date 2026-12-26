package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import com.chethan616.clearpdf.core.CommentInfo

/** Whether a closed lasso polygon intersects an annotation rectangle in page-point coordinates. */
internal fun lassoIntersectsRect(polygon: List<Offset>, rect: List<Float>): Boolean {
    if (polygon.size < 3 || rect.size < 4) return false
    if (polygon.any { !it.x.isFinite() || !it.y.isFinite() } || rect.take(4).any { !it.isFinite() }) return false

    val left = minOf(rect[0], rect[2])
    val top = minOf(rect[1], rect[3])
    val right = maxOf(rect[0], rect[2])
    val bottom = maxOf(rect[1], rect[3])
    val corners = listOf(Offset(left, top), Offset(right, top), Offset(right, bottom), Offset(left, bottom))

    if (corners.any { it.inPolygon(polygon) }) return true
    if (polygon.any { it.x in left..right && it.y in top..bottom }) return true

    val rectEdges = corners.indices.map { corners[it] to corners[(it + 1) % corners.size] }
    return polygon.indices.any { index ->
        val a = polygon[index]
        val b = polygon[(index + 1) % polygon.size]
        rectEdges.any { (c, d) -> segmentsIntersect(a, b, c, d) }
    }
}

/** An annotation identity that can be re-resolved after the engine refreshes its list. */
data class AnnotationRef(
    val page: UInt,
    val index: UInt,
    val subtype: String,
    val name: String?,
    val contents: String?,
    val author: String?,
    val rect: List<Float>,
)

internal fun CommentInfo.annotationRef() = AnnotationRef(
    page = page,
    index = index,
    subtype = subtype,
    name = name,
    contents = contents,
    author = author,
    rect = rect.toList(),
)

/** Resolve by the PDF's stable annotation name first, then by a unique content fingerprint. */
internal fun resolveAnnotation(comments: List<CommentInfo>, ref: AnnotationRef): CommentInfo? {
    val onPage = comments.filter { it.page == ref.page }
    ref.name?.takeIf { it.isNotBlank() }?.let { name ->
        val named = onPage.filter { it.name == name }
        if (named.size == 1) return named.single()
        if (named.isNotEmpty()) return null
    }

    fun sameFingerprint(comment: CommentInfo) =
        comment.subtype == ref.subtype && comment.contents == ref.contents && comment.author == ref.author

    onPage.firstOrNull {
        it.index == ref.index && sameFingerprint(it) && it.rect == ref.rect
    }?.let { return it }

    return onPage.filter(::sameFingerprint).singleOrNull()
}

/** All intersected comments on the gesture's page, in their document-list order. */
internal fun selectAnnotations(
    comments: List<CommentInfo>,
    page: Int,
    polygon: List<Offset>,
): List<AnnotationRef> = comments.asSequence()
    .filter { it.page.toInt() == page && it.rect.size >= 4 && lassoIntersectsRect(polygon, it.rect) }
    .map(CommentInfo::annotationRef)
    .toList()

/** The page-point delta between two samples on one page; screen pixels never enter group edits. */
internal fun lassoPageDelta(start: PagePoint, end: PagePoint): Offset? {
    if (start.page != end.page) return null
    val dx = end.x - start.x
    val dy = end.y - start.y
    return Offset(dx, dy).takeIf { it.x.isFinite() && it.y.isFinite() }
}

@Stable
class AnnotationLassoState {
    val selected = mutableStateListOf<AnnotationRef>()
    val path = mutableStateListOf<Offset>()
    var page by mutableIntStateOf(-1)
    var dragOffset by mutableStateOf(Offset.Zero)
    var resizeScale by mutableStateOf(Offset(1f, 1f))
    var busy by mutableStateOf(false)
    var clipboard by mutableStateOf<List<CommentInfo>>(emptyList())
}

internal fun lassoBounds(comments: List<CommentInfo>): Rect? {
    val rects = comments.mapNotNull { comment ->
        comment.rect.takeIf { it.size >= 4 && it.take(4).all(Float::isFinite) }?.let { rect ->
            Rect(
                minOf(rect[0], rect[2]),
                minOf(rect[1], rect[3]),
                maxOf(rect[0], rect[2]),
                maxOf(rect[1], rect[3]),
            )
        }
    }
    if (rects.isEmpty()) return null
    return Rect(
        rects.minOf(Rect::left),
        rects.minOf(Rect::top),
        rects.maxOf(Rect::right),
        rects.maxOf(Rect::bottom),
    ).takeIf { it.width > 0f && it.height > 0f }
}

internal fun scaleLassoRect(rect: List<Float>, bounds: Rect, scale: Offset): List<Float>? {
    if (rect.size < 4 || !scale.x.isFinite() || !scale.y.isFinite() || scale.x <= 0f || scale.y <= 0f) return null
    val coordinates = listOf(
        bounds.left + (rect[0] - bounds.left) * scale.x,
        bounds.top + (rect[1] - bounds.top) * scale.y,
        bounds.left + (rect[2] - bounds.left) * scale.x,
        bounds.top + (rect[3] - bounds.top) * scale.y,
    )
    return coordinates.takeIf { it.all(Float::isFinite) && it[2] > it[0] && it[3] > it[1] }
}

private fun Offset.inPolygon(polygon: List<Offset>): Boolean {
    var inside = false
    for (index in polygon.indices) {
        val a = polygon[index]
        val b = polygon[(index + 1) % polygon.size]
        if (onSegment(this, a, b)) return true
        if ((a.y > y) != (b.y > y) && x < (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x) inside = !inside
    }
    return inside
}

private fun segmentsIntersect(a: Offset, b: Offset, c: Offset, d: Offset): Boolean {
    val abC = orientation(a, b, c)
    val abD = orientation(a, b, d)
    val cdA = orientation(c, d, a)
    val cdB = orientation(c, d, b)
    if (abC != abD && cdA != cdB && abC != 0 && abD != 0 && cdA != 0 && cdB != 0) return true
    return (abC == 0 && onSegment(c, a, b)) ||
        (abD == 0 && onSegment(d, a, b)) ||
        (cdA == 0 && onSegment(a, c, d)) ||
        (cdB == 0 && onSegment(b, c, d))
}

private fun orientation(a: Offset, b: Offset, point: Offset): Int {
    val abX = (b.x - a.x).toDouble()
    val abY = (b.y - a.y).toDouble()
    val apX = (point.x - a.x).toDouble()
    val apY = (point.y - a.y).toDouble()
    val cross = abX * apY - abY * apX
    val tolerance = 1e-7 * maxOf(1.0, kotlin.math.abs(abX * apY) + kotlin.math.abs(abY * apX))
    return when {
        cross > tolerance -> 1
        cross < -tolerance -> -1
        else -> 0
    }
}

private fun onSegment(point: Offset, a: Offset, b: Offset): Boolean {
    val epsilon = 0.0001f
    return orientation(a, b, point) == 0 &&
        point.x >= minOf(a.x, b.x) - epsilon && point.x <= maxOf(a.x, b.x) + epsilon &&
        point.y >= minOf(a.y, b.y) - epsilon && point.y <= maxOf(a.y, b.y) + epsilon
}
