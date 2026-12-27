package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableFloatStateOf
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

/** Whether any InkList centerline intersects the lasso, including the rendered stroke width. */
internal fun lassoIntersectsInkStrokes(
    polygon: List<Offset>,
    strokes: List<List<Float>>,
    width: Float?,
): Boolean {
    if (polygon.size < 3 || polygon.any { !it.x.isFinite() || !it.y.isFinite() }) return false
    val radius = width?.takeIf { it.isFinite() && it > 0f }?.div(2f) ?: 0f
    val radiusSquared = radius.toDouble() * radius

    for (coordinates in strokes) {
        val points = ArrayList<Offset>(coordinates.size / 2)
        var index = 0
        while (index + 1 < coordinates.size) {
            val x = coordinates[index]
            val y = coordinates[index + 1]
            if (x.isFinite() && y.isFinite()) points += Offset(x, y)
            index += 2
        }
        if (points.isEmpty()) continue
        if (points.any { it.inPolygon(polygon) }) return true

        if (points.size == 1) {
            if (radius > 0f && polygon.indices.any { edge ->
                    distanceSquaredToSegment(points[0], polygon[edge], polygon[(edge + 1) % polygon.size]) <= radiusSquared
                }
            ) return true
            continue
        }

        for (strokeIndex in 0 until points.lastIndex) {
            val a = points[strokeIndex]
            val b = points[strokeIndex + 1]
            for (edge in polygon.indices) {
                val c = polygon[edge]
                val d = polygon[(edge + 1) % polygon.size]
                if (segmentsIntersect(a, b, c, d)) return true
                if (
                    radius > 0f &&
                    minOf(
                        distanceSquaredToSegment(a, c, d),
                        distanceSquaredToSegment(b, c, d),
                        distanceSquaredToSegment(c, a, b),
                        distanceSquaredToSegment(d, a, b),
                    ) <= radiusSquared
                ) return true
            }
        }
    }
    return false
}

internal fun lassoIntersectsPolyline(
    polygon: List<Offset>,
    coordinates: List<Float>,
    width: Float?,
    closed: Boolean = false,
): Boolean {
    val points = coordinatePoints(coordinates)
    if (closed && points.size >= 3 && polygonsIntersect(polygon, points)) return true
    return lassoIntersectsInkStrokes(polygon, listOf(coordinates), width)
}

internal fun lassoIntersectsQuads(polygon: List<Offset>, quads: List<Float>): Boolean {
    if (polygon.size < 3 || polygon.any { !it.x.isFinite() || !it.y.isFinite() }) return false
    var offset = 0
    while (offset + 7 < quads.size) {
        val values = quads.subList(offset, offset + 8)
        if (values.all(Float::isFinite)) {
            val quad = listOf(
                Offset(values[0], values[1]),
                Offset(values[2], values[3]),
                Offset(values[6], values[7]),
                Offset(values[4], values[5]),
            )
            if (polygonsIntersect(polygon, quad)) return true
        }
        offset += 8
    }
    return false
}

internal fun lassoIntersectsEllipse(polygon: List<Offset>, rect: List<Float>, width: Float?): Boolean {
    val coordinates = ellipseCoordinates(rect) ?: return false
    return lassoIntersectsInkStrokes(polygon, listOf(coordinates), width)
}

internal fun annotationContainsPoint(point: Offset, comment: CommentInfo, tolerance: Float = 0f): Boolean {
    if (!point.x.isFinite() || !point.y.isFinite() || !tolerance.isFinite()) return false
    when {
        comment.subtype == "Ink" && comment.inkStrokes.any { it.size >= 2 } ->
            return comment.inkStrokes.any { stroke -> strokeContainsPoint(point, stroke, comment.width, tolerance) }
        comment.quads.size >= 8 -> {
            var offset = 0
            while (offset + 7 < comment.quads.size) {
                val q = comment.quads.subList(offset, offset + 8)
                if (q.all(Float::isFinite)) {
                    val quad = listOf(Offset(q[0], q[1]), Offset(q[2], q[3]), Offset(q[6], q[7]), Offset(q[4], q[5]))
                    if (point.inPolygon(quad)) return true
                }
                offset += 8
            }
            return false
        }
        comment.points.size >= 2 && (comment.subtype == "Line" || comment.subtype == "PolyLine" || comment.subtype == "Polygon") -> {
            val points = coordinatePoints(comment.points)
            if (comment.subtype == "Polygon" && points.size >= 3 && point.inPolygon(points)) return true
            return strokeContainsPoint(point, comment.points, comment.width, tolerance)
        }
        comment.subtype == "Circle" -> {
            val ellipse = ellipseCoordinates(comment.rect) ?: return false
            return strokeContainsPoint(point, ellipse, comment.width, tolerance)
        }
        else -> {
            if (comment.rect.size < 4 || comment.rect.take(4).any { !it.isFinite() }) return false
            val radius = tolerance.coerceAtLeast(0f)
            return point.x in (minOf(comment.rect[0], comment.rect[2]) - radius)..(maxOf(comment.rect[0], comment.rect[2]) + radius) &&
                point.y in (minOf(comment.rect[1], comment.rect[3]) - radius)..(maxOf(comment.rect[1], comment.rect[3]) + radius)
        }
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
    .filter {
        it.page.toInt() == page && it.rect.size >= 4 &&
            when {
                it.subtype == "Ink" && it.inkStrokes.any { stroke -> stroke.size >= 2 } ->
                    lassoIntersectsInkStrokes(polygon, it.inkStrokes, it.width)
                it.quads.size >= 8 -> lassoIntersectsQuads(polygon, it.quads)
                it.points.size >= 2 && (it.subtype == "Line" || it.subtype == "PolyLine" || it.subtype == "Polygon") ->
                    lassoIntersectsPolyline(polygon, it.points, it.width, closed = it.subtype == "Polygon")
                it.subtype == "Circle" -> lassoIntersectsEllipse(polygon, it.rect, it.width)
                else -> lassoIntersectsRect(polygon, it.rect)
            }
    }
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
    val selectionPath = mutableStateListOf<Offset>()
    var selectionPathAlpha by mutableFloatStateOf(0f)
    var selectionPathGeneration by mutableIntStateOf(0)
    var page by mutableIntStateOf(-1)
    var dragOffset by mutableStateOf(Offset.Zero)
    var resizeScale by mutableStateOf(Offset(1f, 1f))
    var busy by mutableStateOf(false)
    var clipboard by mutableStateOf<List<CommentInfo>>(emptyList())

    internal fun showSelectionPath(points: List<Offset>) {
        selectionPath.clear()
        selectionPath.addAll(points)
        selectionPathAlpha = 1f
        selectionPathGeneration++
    }

    internal fun clearSelectionPath() {
        selectionPath.clear()
        selectionPathAlpha = 0f
        selectionPathGeneration++
    }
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

internal fun lassoBoundsContainPoint(
    point: Offset,
    comments: List<CommentInfo>,
    tolerance: Float = 0f,
): Boolean {
    if (!point.x.isFinite() || !point.y.isFinite() || !tolerance.isFinite()) return false
    val bounds = lassoBounds(comments) ?: return false
    val radius = tolerance.coerceAtLeast(0f)
    return point.x in (bounds.left - radius)..(bounds.right + radius) &&
        point.y in (bounds.top - radius)..(bounds.bottom + radius)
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

internal fun scaleLassoPoints(points: List<Float>, bounds: Rect, scale: Offset): List<Float>? {
    if (points.size < 2 || points.size % 2 != 0 || points.any { !it.isFinite() } ||
        !scale.x.isFinite() || !scale.y.isFinite() || scale.x <= 0f || scale.y <= 0f
    ) return null
    val scaled = points.mapIndexed { index, coordinate ->
        val origin = if (index % 2 == 0) bounds.left else bounds.top
        origin + (coordinate - origin) * if (index % 2 == 0) scale.x else scale.y
    }
    return scaled.takeIf { it.all(Float::isFinite) }
}

internal fun rotateLassoPoints(points: List<Float>, bounds: Rect, degrees: Float): List<Float>? {
    if (points.size < 2 || points.size % 2 != 0 || points.any { !it.isFinite() } ||
        !degrees.isFinite() || degrees % 90f != 0f
    ) return null
    val cx = bounds.left + bounds.width / 2f
    val cy = bounds.top + bounds.height / 2f
    val radians = Math.toRadians(degrees.toDouble())
    val cos = kotlin.math.cos(radians).toFloat()
    val sin = kotlin.math.sin(radians).toFloat()
    val rotated = points.mapIndexed { index, coordinate ->
        if (index % 2 == 0) {
            val x = coordinate - cx
            val y = points[index + 1] - cy
            cx + x * cos - y * sin
        } else {
            val x = points[index - 1] - cx
            val y = coordinate - cy
            cy + x * sin + y * cos
        }
    }
    return rotated.takeIf { it.all(Float::isFinite) }
}

internal fun moveLassoPath(path: List<Offset>, delta: Offset): List<Offset> =
    path.map { Offset(it.x + delta.x, it.y + delta.y) }

internal fun scaleLassoPath(path: List<Offset>, bounds: Rect, scale: Offset): List<Offset> =
    path.map {
        Offset(
            bounds.left + (it.x - bounds.left) * scale.x,
            bounds.top + (it.y - bounds.top) * scale.y,
        )
    }

internal fun rotateLassoPath(path: List<Offset>, bounds: Rect, degrees: Float): List<Offset> {
    val points = path.flatMap { listOf(it.x, it.y) }
    val rotated = rotateLassoPoints(points, bounds, degrees) ?: return path
    return rotated.chunked(2).map { Offset(it[0], it[1]) }
}

private fun coordinatePoints(coordinates: List<Float>): List<Offset> = buildList {
    var index = 0
    while (index + 1 < coordinates.size) {
        val x = coordinates[index]
        val y = coordinates[index + 1]
        if (x.isFinite() && y.isFinite()) add(Offset(x, y))
        index += 2
    }
}

private fun ellipseCoordinates(rect: List<Float>): List<Float>? {
    if (rect.size < 4 || rect.take(4).any { !it.isFinite() }) return null
    val left = minOf(rect[0], rect[2])
    val top = minOf(rect[1], rect[3])
    val width = maxOf(rect[0], rect[2]) - left
    val height = maxOf(rect[1], rect[3]) - top
    if (width <= 0f || height <= 0f) return null
    val centerX = left + width / 2f
    val centerY = top + height / 2f
    return buildList {
        for (step in 0..64) {
            val angle = 2.0 * Math.PI * step / 64.0
            add(centerX + width / 2f * kotlin.math.cos(angle).toFloat())
            add(centerY + height / 2f * kotlin.math.sin(angle).toFloat())
        }
    }
}

private fun strokeContainsPoint(point: Offset, coordinates: List<Float>, width: Float?, tolerance: Float): Boolean {
    val radius = tolerance.coerceAtLeast(0f) + (width?.takeIf { it.isFinite() && it > 0f }?.div(2f) ?: 0f)
    val radiusSquared = radius.toDouble() * radius
    val points = coordinatePoints(coordinates)
    if (points.isEmpty()) return false
    if (points.size == 1) return distanceSquaredToSegment(point, points[0], points[0]) <= radiusSquared
    return (0 until points.lastIndex).any { index ->
        distanceSquaredToSegment(point, points[index], points[index + 1]) <= radiusSquared
    }
}

private fun polygonsIntersect(first: List<Offset>, second: List<Offset>): Boolean {
    if (first.size < 3 || second.size < 3) return false
    if (first.any { it.inPolygon(second) } || second.any { it.inPolygon(first) }) return true
    return first.indices.any { index ->
        val a = first[index]
        val b = first[(index + 1) % first.size]
        second.indices.any { other ->
            segmentsIntersect(a, b, second[other], second[(other + 1) % second.size])
        }
    }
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

private fun distanceSquaredToSegment(point: Offset, a: Offset, b: Offset): Double {
    val dx = (b.x - a.x).toDouble()
    val dy = (b.y - a.y).toDouble()
    val lengthSquared = dx * dx + dy * dy
    val amount = if (lengthSquared == 0.0) 0.0 else (
        (((point.x - a.x) * dx + (point.y - a.y) * dy) / lengthSquared).coerceIn(0.0, 1.0)
    )
    val x = a.x + amount * dx
    val y = a.y + amount * dy
    val offsetX = point.x - x
    val offsetY = point.y - y
    return offsetX * offsetX + offsetY * offsetY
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
