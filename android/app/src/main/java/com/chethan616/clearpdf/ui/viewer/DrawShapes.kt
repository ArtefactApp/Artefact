package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin
import kotlin.math.sqrt

private data class ShapeGeometry(
    val paths: List<List<Offset>>,
    val closed: Boolean = false,
    val fillable: Boolean = false,
)

internal fun drawShapeCategory(shape: DrawShape): DrawShapeCategory = when (shape) {
    DrawShape.Line, DrawShape.Arrow, DrawShape.DoubleArrow,
    DrawShape.LeftArrow, DrawShape.RightArrow, DrawShape.UpArrow, DrawShape.DownArrow, DrawShape.Chevron -> DrawShapeCategory.Arrows
    DrawShape.Process, DrawShape.Decision, DrawShape.Terminator, DrawShape.Document,
    DrawShape.InputOutput, DrawShape.Database -> DrawShapeCategory.Flowchart
    DrawShape.SpeechBubble, DrawShape.Callout -> DrawShapeCategory.Callouts
    DrawShape.Plus, DrawShape.Minus, DrawShape.Multiply, DrawShape.Divide, DrawShape.Equals -> DrawShapeCategory.Math
    else -> DrawShapeCategory.Basic
}

internal fun drawShapes(category: DrawShapeCategory): List<DrawShape> =
    DrawShape.entries.filter { drawShapeCategory(it) == category }

internal fun drawShapeOutline(shape: DrawShape, start: Offset, end: Offset): List<Offset> {
    if (shape == DrawShape.Arrow) {
        val delta = end - start
        val length = delta.getDistance().coerceAtLeast(1f)
        val head = (length * .22f).coerceAtMost(24f)
        val base = end - delta * (head / length)
        val wing = Offset(-delta.y / length * head * .55f, delta.x / length * head * .55f)
        return listOf(start, end, base + wing, end, base - wing)
    }
    return drawShapePaths(shape, start, end).flatten()
}

internal fun drawShapePaths(shape: DrawShape, start: Offset, end: Offset): List<List<Offset>> =
    shapeGeometry(shape, start, end).paths

internal fun drawShapeArgs(
    shape: DrawShape,
    start: Offset,
    end: Offset,
    page: Int,
    color: String,
    opacity: Float,
    width: Float,
    author: String?,
    fill: String? = null,
): Map<String, Any?>? {
    if (page < 0 || !start.x.isFinite() || !start.y.isFinite() || !end.x.isFinite() || !end.y.isFinite()) return null
    val geometry = shapeGeometry(shape, start, end)
    val args = mutableMapOf<String, Any?>(
        "page" to page + 1,
        "color" to color,
        "opacity" to opacity.toDouble(),
        "width" to width.toDouble(),
    )
    author?.takeIf(String::isNotBlank)?.let { args["author"] = it }
    when (shape) {
        DrawShape.Line, DrawShape.Arrow, DrawShape.DoubleArrow -> {
            if ((end - start).getDistance() < 1f) return null
            args["type"] = if (shape == DrawShape.Line) "line" else "arrow"
            args["from"] = listOf(start.x.toDouble(), start.y.toDouble())
            args["to"] = listOf(end.x.toDouble(), end.y.toDouble())
            if (shape == DrawShape.DoubleArrow) args["endings"] = listOf("OpenArrow", "OpenArrow")
        }
        DrawShape.Rectangle, DrawShape.Square, DrawShape.Circle, DrawShape.Ellipse -> {
            val rect = drawShapeRect(shape, start, end)
            if (rect[2] - rect[0] < 1f || rect[3] - rect[1] < 1f) return null
            args["type"] = if (shape == DrawShape.Rectangle || shape == DrawShape.Square) "rectangle" else "oval"
            args["rect"] = rect.map(Float::toDouble)
            fill?.let { args["fill"] = it }
        }
        else -> {
            if (geometry.paths.isEmpty() || geometry.paths.any { it.size < 2 }) return null
            val rect = drawShapeRect(shape, start, end)
            if (rect[2] - rect[0] < 1f || rect[3] - rect[1] < 1f) return null
            if (geometry.paths.size > 1) {
                args["type"] = "ink"
                args["strokes"] = geometry.paths.map { path ->
                    path.map { listOf(it.x.toDouble(), it.y.toDouble()) }
                }
            } else {
                val path = geometry.paths.single()
                if (geometry.closed) {
                    if (path.size < 4) return null
                    args["type"] = "polygon"
                    args["points"] = path.dropLast(1).map { listOf(it.x.toDouble(), it.y.toDouble()) }
                    if (geometry.fillable) fill?.let { args["fill"] = it }
                } else {
                    args["type"] = "polyline"
                    args["points"] = path.map { listOf(it.x.toDouble(), it.y.toDouble()) }
                }
            }
        }
    }
    return args
}

private fun shapeGeometry(shape: DrawShape, start: Offset, end: Offset): ShapeGeometry {
    val rect = drawShapeRect(shape, start, end)
    val left = rect[0]
    val top = rect[1]
    val right = rect[2]
    val bottom = rect[3]
    val width = right - left
    val height = bottom - top
    fun closed(points: List<Offset>) = ShapeGeometry(listOf(close(points)), closed = true, fillable = true)
    fun open(points: List<Offset>) = ShapeGeometry(listOf(points))

    return when (shape) {
        DrawShape.Line -> open(listOf(start, end))
        DrawShape.Arrow -> {
            val dx = end.x - start.x
            val dy = end.y - start.y
            val length = sqrt(dx * dx + dy * dy).coerceAtLeast(1f)
            val head = (length * 0.22f).coerceAtMost(24f)
            val base = Offset(end.x - dx / length * head, end.y - dy / length * head)
            val wing = head * 0.55f
            val perpendicular = Offset(-dy / length * wing, dx / length * wing)
            ShapeGeometry(listOf(listOf(start, end), listOf(end, base + perpendicular), listOf(end, base - perpendicular)))
        }
        DrawShape.DoubleArrow -> {
            val dx = end.x - start.x
            val dy = end.y - start.y
            val length = sqrt(dx * dx + dy * dy).coerceAtLeast(1f)
            val head = (length * 0.22f).coerceAtMost(24f)
            val wing = head * 0.55f
            val perpendicular = Offset(-dy / length * wing, dx / length * wing)
            val back = start + Offset(dx / length * head, dy / length * head)
            val forward = end - Offset(dx / length * head, dy / length * head)
            ShapeGeometry(
                listOf(
                    listOf(start, end),
                    listOf(start, back + perpendicular),
                    listOf(start, back - perpendicular),
                    listOf(end, forward + perpendicular),
                    listOf(end, forward - perpendicular),
                ),
            )
        }
        DrawShape.Rectangle, DrawShape.Square, DrawShape.Circle, DrawShape.Ellipse ->
            closed(if (shape == DrawShape.Circle || shape == DrawShape.Ellipse) ellipseOutline(left, top, right, bottom)
            else listOf(Offset(left, top), Offset(right, top), Offset(right, bottom), Offset(left, bottom)))
        DrawShape.RoundedRectangle, DrawShape.Terminator -> closed(roundedRectangle(left, top, right, bottom))
        DrawShape.Triangle -> closed(regularPolygonOutline(left, top, right, bottom, 3))
        DrawShape.RightTriangle -> closed(listOf(Offset(left, top), Offset(left, bottom), Offset(right, bottom)))
        DrawShape.Diamond -> closed(listOf(Offset((left + right) / 2f, top), Offset(right, (top + bottom) / 2f), Offset((left + right) / 2f, bottom), Offset(left, (top + bottom) / 2f)))
        DrawShape.Pentagon -> closed(regularPolygonOutline(left, top, right, bottom, 5))
        DrawShape.Hexagon -> closed(regularPolygonOutline(left, top, right, bottom, 6))
        DrawShape.Octagon -> closed(regularPolygonOutline(left, top, right, bottom, 8))
        DrawShape.Star -> closed(starOutline(left, top, right, bottom))
        DrawShape.Polygon -> closed(regularPolygonOutline(left, top, right, bottom, 5))
        DrawShape.LeftArrow -> closed(directionArrow(left, top, right, bottom, Direction.Left))
        DrawShape.RightArrow -> closed(directionArrow(left, top, right, bottom, Direction.Right))
        DrawShape.UpArrow -> closed(directionArrow(left, top, right, bottom, Direction.Up))
        DrawShape.DownArrow -> closed(directionArrow(left, top, right, bottom, Direction.Down))
        DrawShape.Chevron -> closed(listOf(
            Offset(left, top), Offset(left + width * 0.55f, top), Offset(right, (top + bottom) / 2f),
            Offset(left + width * 0.55f, bottom), Offset(left, bottom), Offset(left + width * 0.45f, (top + bottom) / 2f),
        ))
        DrawShape.Process -> closed(listOf(Offset(left, top), Offset(right, top), Offset(right, bottom), Offset(left, bottom)))
        DrawShape.Decision -> closed(listOf(Offset((left + right) / 2f, top), Offset(right, (top + bottom) / 2f), Offset((left + right) / 2f, bottom), Offset(left, (top + bottom) / 2f)))
        DrawShape.Document -> closed(listOf(
            Offset(left, top), Offset(right, top), Offset(right, bottom - height * 0.13f),
            Offset(left + width * 0.75f, bottom), Offset(left + width * 0.5f, bottom - height * 0.06f),
            Offset(left + width * 0.25f, bottom), Offset(left, bottom - height * 0.13f),
        ))
        DrawShape.InputOutput -> closed(listOf(Offset(left + width * 0.18f, top), Offset(right, top), Offset(right - width * 0.18f, bottom), Offset(left, bottom)))
        DrawShape.Database -> closed(databaseOutline(left, top, right, bottom))
        DrawShape.SpeechBubble, DrawShape.Callout -> closed(listOf(
            Offset(left, top), Offset(right, top), Offset(right, bottom - height * 0.25f),
            Offset(left + width * 0.55f, bottom - height * 0.25f), Offset(left + width * 0.4f, bottom),
            Offset(left + width * 0.38f, bottom - height * 0.25f), Offset(left, bottom - height * 0.25f),
        ))
        DrawShape.Plus -> closed(plusOutline(left, top, right, bottom))
        DrawShape.Minus -> closed(listOf(Offset(left, top + height * 0.4f), Offset(right, top + height * 0.4f), Offset(right, top + height * 0.6f), Offset(left, top + height * 0.6f)))
        DrawShape.Multiply -> ShapeGeometry(listOf(listOf(Offset(left, top), Offset(right, bottom)), listOf(Offset(right, top), Offset(left, bottom))))
        DrawShape.Divide -> ShapeGeometry(
            listOf(
                listOf(Offset(left, (top + bottom) / 2f), Offset(right, (top + bottom) / 2f)),
                listOf(Offset((left + right) / 2f, top + height * 0.12f), Offset((left + right) / 2f, top + height * 0.18f)),
                listOf(Offset((left + right) / 2f, bottom - height * 0.12f), Offset((left + right) / 2f, bottom - height * 0.18f)),
            ),
        )
        DrawShape.Equals -> ShapeGeometry(
            listOf(
                listOf(Offset(left, top + height * 0.35f), Offset(right, top + height * 0.35f)),
                listOf(Offset(left, top + height * 0.65f), Offset(right, top + height * 0.65f)),
            ),
        )
    }
}

private enum class Direction { Left, Right, Up, Down }

private fun directionArrow(left: Float, top: Float, right: Float, bottom: Float, direction: Direction): List<Offset> {
    val width = right - left
    val height = bottom - top
    return when (direction) {
        Direction.Right -> listOf(
            Offset(left, top + height * .3f), Offset(left + width * .58f, top + height * .3f),
            Offset(left + width * .58f, top), Offset(right, (top + bottom) / 2f),
            Offset(left + width * .58f, bottom), Offset(left + width * .58f, top + height * .7f),
            Offset(left, top + height * .7f),
        )
        Direction.Left -> directionArrow(left, top, right, bottom, Direction.Right).map { Offset(left + right - it.x, it.y) }
        Direction.Down -> listOf(
            Offset(left + width * .3f, top), Offset(left + width * .7f, top),
            Offset(left + width * .7f, top + height * .58f), Offset(right, top + height * .58f),
            Offset((left + right) / 2f, bottom), Offset(left, top + height * .58f),
            Offset(left + width * .3f, top + height * .58f),
        )
        Direction.Up -> listOf(
            Offset((left + right) / 2f, top), Offset(right, top + height * .42f),
            Offset(left + width * .7f, top + height * .42f), Offset(left + width * .7f, bottom),
            Offset(left + width * .3f, bottom), Offset(left + width * .3f, top + height * .42f),
            Offset(left, top + height * .42f),
        )
    }
}

private fun drawShapeRect(shape: DrawShape, start: Offset, end: Offset): List<Float> {
    var width = end.x - start.x
    var height = end.y - start.y
    if (shape == DrawShape.Square || shape == DrawShape.Circle) {
        val side = max(kotlin.math.abs(width), kotlin.math.abs(height))
        width = if (width < 0f) -side else side
        height = if (height < 0f) -side else side
    }
    return listOf(
        minOf(start.x, start.x + width),
        minOf(start.y, start.y + height),
        max(start.x, start.x + width),
        max(start.y, start.y + height),
    )
}

private fun close(points: List<Offset>): List<Offset> =
    if (points.firstOrNull() == points.lastOrNull()) points else points + points.first()

private fun ellipseOutline(left: Float, top: Float, right: Float, bottom: Float): List<Offset> =
    (0..48).map { index ->
        val angle = index * 2.0 * PI / 48.0
        Offset(
            (left + right) / 2f + (right - left) / 2f * cos(angle).toFloat(),
            (top + bottom) / 2f + (bottom - top) / 2f * sin(angle).toFloat(),
        )
    }

private fun regularPolygonOutline(left: Float, top: Float, right: Float, bottom: Float, sides: Int): List<Offset> =
    (0 until sides).map { index ->
        val angle = -PI / 2.0 + index * 2.0 * PI / sides
        Offset(
            (left + right) / 2f + (right - left) / 2f * cos(angle).toFloat(),
            (top + bottom) / 2f + (bottom - top) / 2f * sin(angle).toFloat(),
        )
    }

private fun starOutline(left: Float, top: Float, right: Float, bottom: Float): List<Offset> {
    val centerX = (left + right) / 2f
    val centerY = (top + bottom) / 2f
    val outerX = (right - left) / 2f
    val outerY = (bottom - top) / 2f
    return (0 until 10).map { index ->
        val radius = if (index % 2 == 0) 1f else .42f
        val angle = -PI / 2.0 + index * PI / 5.0
        Offset(centerX + outerX * radius * cos(angle).toFloat(), centerY + outerY * radius * sin(angle).toFloat())
    }
}

private fun roundedRectangle(left: Float, top: Float, right: Float, bottom: Float): List<Offset> {
    val radius = minOf(right - left, bottom - top) * .18f
    return buildList {
        for ((cx, cy, start) in listOf(
            Triple(right - radius, top + radius, -90.0),
            Triple(right - radius, bottom - radius, 0.0),
            Triple(left + radius, bottom - radius, 90.0),
            Triple(left + radius, top + radius, 180.0),
        )) {
            for (step in 0..4) {
                val angle = (start + step * 90.0 / 4.0) * PI / 180.0
                add(Offset(cx + radius * cos(angle).toFloat(), cy + radius * sin(angle).toFloat()))
            }
        }
    }
}

private fun databaseOutline(left: Float, top: Float, right: Float, bottom: Float): List<Offset> {
    val rx = (right - left) / 2f
    val ry = (bottom - top) * .14f
    val cx = (left + right) / 2f
    return buildList {
        addAll((0..12).map { i ->
            val angle = -PI + i * PI / 12.0
            Offset(cx + rx * cos(angle).toFloat(), top + ry + ry * sin(angle).toFloat())
        })
        add(Offset(right, bottom - ry))
        addAll((0..12).map { i ->
            val angle = i * PI / 12.0
            Offset(cx + rx * cos(angle).toFloat(), bottom - ry + ry * sin(angle).toFloat())
        })
        add(Offset(left, top + ry))
    }
}

private fun plusOutline(left: Float, top: Float, right: Float, bottom: Float): List<Offset> {
    val cx = (left + right) / 2f
    val cy = (top + bottom) / 2f
    val halfWidth = (right - left) * .16f
    val halfHeight = (bottom - top) * .16f
    return listOf(
        Offset(cx - halfWidth, top), Offset(cx + halfWidth, top), Offset(cx + halfWidth, cy - halfHeight),
        Offset(right, cy - halfHeight), Offset(right, cy + halfHeight), Offset(cx + halfWidth, cy + halfHeight),
        Offset(cx + halfWidth, bottom), Offset(cx - halfWidth, bottom), Offset(cx - halfWidth, cy + halfHeight),
        Offset(left, cy + halfHeight), Offset(left, cy - halfHeight), Offset(cx - halfWidth, cy - halfHeight),
    )
}
