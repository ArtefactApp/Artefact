package com.chethan616.clearpdf.ui.sketch

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min

data class SketchPoint(val x: Float, val y: Float)

data class SketchRect(val left: Float, val top: Float, val right: Float, val bottom: Float) {
    val width get() = right - left
    val height get() = bottom - top

    fun normalized() = SketchRect(min(left, right), min(top, bottom), max(left, right), max(top, bottom))
}

data class SketchStroke(
    val points: List<SketchPoint>,
    val color: Int,
    val width: Float,
)

data class SketchDocument(
    val id: String,
    val name: String,
    val strokes: List<SketchStroke> = emptyList(),
    val updatedAt: Long = System.currentTimeMillis(),
)

data class SketchViewport(val panX: Float, val panY: Float, val zoom: Float)
data class SketchListing(val documents: List<SketchDocument>, val unreadableFiles: Int)

internal fun SketchRect.contains(point: SketchPoint): Boolean {
    val rect = normalized()
    return point.x in rect.left..rect.right && point.y in rect.top..rect.bottom
}

internal fun SketchDocument.moveSelection(bounds: SketchRect, delta: SketchPoint): SketchDocument {
    if (!delta.x.isFinite() || !delta.y.isFinite() || delta.x == 0f && delta.y == 0f) return this
    val rect = bounds.normalized()
    val moved = strokes.map { stroke ->
        val points = stroke.points
        val intersects = points.isNotEmpty() &&
            points.minOf { it.x } <= rect.right && points.maxOf { it.x } >= rect.left &&
            points.minOf { it.y } <= rect.bottom && points.maxOf { it.y } >= rect.top
        if (intersects) stroke.copy(points = points.map { SketchPoint(it.x + delta.x, it.y + delta.y) }) else stroke
    }
    return if (moved == strokes) this else copy(strokes = moved, updatedAt = System.currentTimeMillis())
}

/** World/screen conversions are independent of display density and are safe to persist with vectors. */
object SketchCoordinates {
    fun screenToWorld(point: SketchPoint, viewport: SketchViewport) = SketchPoint(
        (point.x - viewport.panX) / viewport.zoom,
        (point.y - viewport.panY) / viewport.zoom,
    )

    fun worldToScreen(point: SketchPoint, viewport: SketchViewport) = SketchPoint(
        point.x * viewport.zoom + viewport.panX,
        point.y * viewport.zoom + viewport.panY,
    )

    fun transform(
        viewport: SketchViewport,
        previousCentroid: SketchPoint,
        currentCentroid: SketchPoint,
        scaleFactor: Float,
    ): SketchViewport {
        val zoom = (viewport.zoom * scaleFactor).coerceIn(0.15f, 8f)
        val anchor = screenToWorld(previousCentroid, viewport)
        return SketchViewport(
            currentCentroid.x - anchor.x * zoom,
            currentCentroid.y - anchor.y * zoom,
            zoom,
        )
    }
}

class SketchStore(context: Context) {
    private val directory = File(context.filesDir, "sketches").apply { mkdirs() }

    fun list(): SketchListing = synchronized(STORE_LOCK) {
        listFiles()
    }

    private fun listFiles(): SketchListing {
        val candidates = directory.listFiles()
        .orEmpty()
        .filter { it.name.endsWith(".json") || it.name.endsWith(".json.bak") }
            .map { File(directory, it.name.removeSuffix(".bak")) }
            .distinctBy { it.name }
        val documents = mutableListOf<SketchDocument>()
        var unreadableFiles = 0
        candidates.forEach { file ->
            try {
                documents += read(file)
            } catch (_: IOException) {
                unreadableFiles++
            } catch (_: JSONException) {
                unreadableFiles++
            }
        }
        return SketchListing(documents.distinctBy { it.id }.sortedByDescending { it.updatedAt }, unreadableFiles)
    }

    fun load(id: String): SketchDocument? = synchronized(STORE_LOCK) {
        val file = fileFor(id)
        if (file.isFile || File(file.path + ".bak").isFile) read(file) else null
    }

    fun create(): SketchDocument = SketchDocument(
        UUID.randomUUID().toString(),
        "Sketch ${java.text.SimpleDateFormat("MMM d, HH:mm", java.util.Locale.getDefault()).format(java.util.Date())}",
    ).also(::save)

    fun save(document: SketchDocument) = synchronized(STORE_LOCK) {
        directory.mkdirs()
        val target = fileFor(document.id)
        val atomic = android.util.AtomicFile(target)
        val output = atomic.startWrite()
        try {
            output.write(document.toJson().toString().toByteArray(Charsets.UTF_8))
            atomic.finishWrite(output)
        } catch (error: Throwable) {
            atomic.failWrite(output)
            throw error
        }
    }

    private fun fileFor(id: String): File {
        require(id.matches(Regex("[A-Za-z0-9-]+"))) { "Invalid sketch id" }
        return File(directory, "$id.json")
    }

    private fun read(candidate: File): SketchDocument {
        val file = File(directory, candidate.name.removeSuffix(".bak"))
        if (file.length() > MAX_SKETCH_FILE_BYTES) throw IOException("Sketch file exceeds the supported size")
        val input = android.util.AtomicFile(file).openRead()
        val json = JSONObject(input.bufferedReader(Charsets.UTF_8).use { it.readText() })
        if (json.optInt("version", 1) != 1) throw JSONException("Unsupported sketch file version")
        val id = json.getString("id")
        if (id != file.name.removeSuffix(".json")) throw JSONException("Sketch id does not match its file")
        val strokes = json.optJSONArray("strokes") ?: JSONArray()
        if (strokes.length() > MAX_SKETCH_STROKES) throw JSONException("Sketch contains too many strokes")
        var pointCount = 0
        return SketchDocument(
            id = id,
            name = json.optString("name").ifBlank { "Sketch" },
            strokes = (0 until strokes.length()).map { index ->
                val stroke = strokes.getJSONObject(index)
                val points = stroke.getJSONArray("points")
                pointCount += points.length()
                if (pointCount > MAX_SKETCH_POINTS) throw JSONException("Sketch contains too many points")
                val parsedPoints = (0 until points.length()).map { point ->
                    val pair = points.getJSONArray(point)
                    if (pair.length() != 2) throw JSONException("Sketch point must contain two coordinates")
                    val x = pair.getDouble(0).toFloat()
                    val y = pair.getDouble(1).toFloat()
                    if (!x.isFinite() || !y.isFinite()) throw JSONException("Sketch point is not finite")
                    SketchPoint(x, y)
                }
                val width = stroke.optDouble("width", 4.0).toFloat()
                if (!width.isFinite() || width <= 0f) throw JSONException("Sketch stroke width is invalid")
                SketchStroke(
                    points = parsedPoints,
                    color = stroke.optLong("color", 0xff202124L).toInt(),
                    width = width.coerceAtLeast(0.5f),
                )
            },
            updatedAt = json.optLong("updatedAt"),
        )
    }

    private fun SketchDocument.toJson() = JSONObject().apply {
        put("version", 1)
        put("id", id)
        put("name", name)
        put("updatedAt", System.currentTimeMillis())
        put("strokes", JSONArray().apply {
            strokes.forEach { stroke ->
                put(JSONObject().apply {
                    put("color", stroke.color.toLong())
                    put("width", stroke.width.toDouble())
                    put("points", JSONArray().apply {
                        stroke.points.forEach { put(JSONArray().put(it.x.toDouble()).put(it.y.toDouble())) }
                    })
                })
            }
        })
    }

    private companion object {
        val STORE_LOCK = Any()
        const val MAX_SKETCH_FILE_BYTES = 32L * 1024 * 1024
        const val MAX_SKETCH_STROKES = 100_000
        const val MAX_SKETCH_POINTS = 1_000_000
    }
}

internal fun SketchDocument.eraseAt(path: List<SketchPoint>, radius: Float): SketchDocument {
    if (path.isEmpty()) return this
    val kept = strokes.filterNot { stroke ->
        val reach = radius + stroke.width / 2f
        stroke.points.any { point -> path.any { distance(point, it) <= reach } } ||
            stroke.points.zipWithNext().any { (a, b) -> path.any { distanceToSegment(it, a, b) <= reach } }
    }
    return if (kept.size == strokes.size) this else copy(strokes = kept, updatedAt = System.currentTimeMillis())
}

internal fun SketchDocument.snapshot(bounds: SketchRect): Bitmap? {
    val rect = bounds.normalized()
    if (rect.width < 1f || rect.height < 1f) return null
    val scale = min(1500f / rect.width, 1500f / rect.height)
    val width = (rect.width * scale).toInt().coerceIn(1, 1500)
    val height = (rect.height * scale).toInt().coerceIn(1, 1500)
    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.scale(scale, scale)
    canvas.translate(-rect.left, -rect.top)
    canvas.clipRect(RectF(rect.left, rect.top, rect.right, rect.bottom))
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    strokes.forEach { stroke ->
        if (stroke.points.isEmpty()) return@forEach
        paint.color = stroke.color
        paint.strokeWidth = stroke.width
        val path = Path().apply {
            moveTo(stroke.points.first().x, stroke.points.first().y)
            stroke.points.drop(1).forEach { lineTo(it.x, it.y) }
        }
        if (stroke.points.size == 1) {
            paint.style = Paint.Style.FILL
            canvas.drawCircle(stroke.points.single().x, stroke.points.single().y, stroke.width / 2f, paint)
            paint.style = Paint.Style.STROKE
        } else canvas.drawPath(path, paint)
    }
    return bitmap
}

private fun distance(a: SketchPoint, b: SketchPoint) = hypot(a.x - b.x, a.y - b.y)

private fun distanceToSegment(p: SketchPoint, a: SketchPoint, b: SketchPoint): Float {
    val dx = b.x - a.x
    val dy = b.y - a.y
    val length = dx * dx + dy * dy
    if (length == 0f) return distance(p, a)
    val t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / length
    val clamped = t.coerceIn(0f, 1f)
    return hypot(p.x - (a.x + clamped * dx), p.y - (a.y + clamped * dy))
}
