package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin
import kotlin.math.sqrt

internal fun drawShapeOutline(shape: DrawShape, start: Offset, end: Offset): List<Offset> {
    val rect = drawShapeRect(shape, start, end)
    val left = minOf(rect[0], rect[2])
    val top = minOf(rect[1], rect[3])
    val right = maxOf(rect[0], rect[2])
    val bottom = maxOf(rect[1], rect[3])
    return when (shape) {
        DrawShape.Line -> listOf(start, end)
        DrawShape.Arrow -> {
            val dx = end.x - start.x
            val dy = end.y - start.y
            val length = sqrt(dx * dx + dy * dy).coerceAtLeast(1f)
            val head = (length * 0.22f).coerceAtMost(24f)
            val base = Offset(end.x - dx / length * head, end.y - dy / length * head)
            val wing = head * 0.55f
            val px = -dy / length * wing
            val py = dx / length * wing
            listOf(start, end, Offset(base.x + px, base.y + py), end, Offset(base.x - px, base.y - py))
        }
        DrawShape.Rectangle, DrawShape.Square ->
            listOf(Offset(left, top), Offset(right, top), Offset(right, bottom), Offset(left, bottom), Offset(left, top))
        DrawShape.Circle, DrawShape.Ellipse -> ellipseOutline(left, top, right, bottom)
        DrawShape.Triangle -> regularPolygonOutline(left, top, right, bottom, 3)
        DrawShape.Polygon -> regularPolygonOutline(left, top, right, bottom, 5)
    }
}

internal fun drawShapeArgs(
    shape: DrawShape,
    start: Offset,
    end: Offset,
    page: Int,
    color: String,
    opacity: Float,
    width: Float,
    author: String?,
): Map<String, Any?>? {
    if (page < 0 || !start.x.isFinite() || !start.y.isFinite() || !end.x.isFinite() || !end.y.isFinite()) return null
    val args = mutableMapOf<String, Any?>(
        "page" to page + 1,
        "color" to color,
        "opacity" to opacity.toDouble(),
        "width" to width.toDouble(),
    )
    author?.takeIf(String::isNotBlank)?.let { args["author"] = it }
    when (shape) {
        DrawShape.Line, DrawShape.Arrow -> {
            if ((end - start).getDistance() < 1f) return null
            args["type"] = if (shape == DrawShape.Arrow) "arrow" else "line"
            args["from"] = listOf(start.x.toDouble(), start.y.toDouble())
            args["to"] = listOf(end.x.toDouble(), end.y.toDouble())
        }
        DrawShape.Rectangle, DrawShape.Square, DrawShape.Circle, DrawShape.Ellipse -> {
            val rect = drawShapeRect(shape, start, end)
            if (rect[2] - rect[0] < 1f || rect[3] - rect[1] < 1f) return null
            args["type"] = if (shape == DrawShape.Rectangle || shape == DrawShape.Square) "rectangle" else "oval"
            args["rect"] = rect.map(Float::toDouble)
        }
        DrawShape.Triangle, DrawShape.Polygon -> {
            val rect = drawShapeRect(shape, start, end)
            if (rect[2] - rect[0] < 1f || rect[3] - rect[1] < 1f) return null
            args["type"] = "polygon"
            args["points"] = drawShapeOutline(shape, start, end).dropLast(1)
                .map { listOf(it.x.toDouble(), it.y.toDouble()) }
        }
    }
    return args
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
        maxOf(start.x, start.x + width),
        maxOf(start.y, start.y + height),
    )
}

private fun ellipseOutline(left: Float, top: Float, right: Float, bottom: Float): List<Offset> =
    (0..48).map { index ->
        val angle = index * 2.0 * PI / 48.0
        Offset(
            (left + right) / 2f + (right - left) / 2f * cos(angle).toFloat(),
            (top + bottom) / 2f + (bottom - top) / 2f * sin(angle).toFloat(),
        )
    }

private fun regularPolygonOutline(left: Float, top: Float, right: Float, bottom: Float, sides: Int): List<Offset> =
    (0..sides).map { index ->
        val angle = -PI / 2.0 + index * 2.0 * PI / sides
        Offset(
            (left + right) / 2f + (right - left) / 2f * cos(angle).toFloat(),
            (top + bottom) / 2f + (bottom - top) / 2f * sin(angle).toFloat(),
        )
    }
