package com.chethan616.clearpdf.ui.viewer

import android.content.Context
import android.util.AtomicFile
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.security.MessageDigest

internal data class DrawDraftPoint(val x: Float, val y: Float)

internal data class DrawDraftStroke(
    val page: Int,
    val color: Int,
    val opacity: Float,
    val width: Float,
    val points: List<DrawDraftPoint>,
)

internal fun InkStroke.toDraft() = DrawDraftStroke(
    page = page,
    color = color.toArgbInt(),
    opacity = opacity,
    width = width,
    points = points.map { DrawDraftPoint(it.x, it.y) },
)

internal fun DrawDraftStroke.toInkStroke(): InkStroke = InkStroke(page, Color(color), opacity, width).also { stroke ->
    stroke.points.addAll(points.map { Offset(it.x, it.y) })
}

/** Crash-safe storage for unfinished vectors, separate for each source document. */
internal class DrawDraftStore(context: Context, identity: String) {
    private val directory = File(context.filesDir, "draw-drafts")
    private val file: File
    private val atomic: AtomicFile

    init {
        val digest = MessageDigest.getInstance("SHA-256").digest(identity.toByteArray(Charsets.UTF_8))
        val key = digest.joinToString("") { "%02x".format(it.toInt() and 0xFF) }
        file = File(directory, "$key.json")
        atomic = AtomicFile(file)
    }

    @Synchronized
    @Throws(IOException::class, JSONException::class)
    fun load(): List<DrawDraftStroke> {
        if (!file.isFile && !File(file.path + ".bak").isFile) return emptyList()
        if (file.isFile && file.length() > MAX_DRAFT_BYTES) throw IOException("Drawing draft is too large")
        val root = atomic.openRead().bufferedReader(Charsets.UTF_8).use { JSONObject(it.readText()) }
        if (root.optInt("version") != FORMAT_VERSION) throw IOException("Unsupported drawing draft version")
        val strokes = root.getJSONArray("strokes")
        if (strokes.length() > MAX_STROKES) throw IOException("Drawing draft has too many strokes")
        var pointCount = 0
        return (0 until strokes.length()).map { strokeIndex ->
            val stroke = strokes.getJSONObject(strokeIndex)
            val points = stroke.getJSONArray("points")
            pointCount += points.length()
            if (pointCount > MAX_POINTS) throw IOException("Drawing draft has too many points")
            val page = stroke.getInt("page")
            val opacity = stroke.getDouble("opacity").toFloat()
            val width = stroke.getDouble("width").toFloat()
            if (page < 0 || !opacity.isFinite() || opacity !in 0f..1f || !width.isFinite() || width !in 0.1f..100f) {
                throw IOException("Drawing draft contains invalid stroke data")
            }
            DrawDraftStroke(
                page = page,
                color = stroke.getLong("color").toInt(),
                opacity = opacity,
                width = width,
                points = (0 until points.length()).map { pointIndex ->
                    val pair = points.getJSONArray(pointIndex)
                    val x = pair.getDouble(0).toFloat()
                    val y = pair.getDouble(1).toFloat()
                    if (!x.isFinite() || !y.isFinite()) throw IOException("Drawing draft contains invalid points")
                    DrawDraftPoint(x, y)
                },
            )
        }
    }

    @Synchronized
    @Throws(IOException::class, JSONException::class)
    fun save(strokes: List<DrawDraftStroke>) {
        if (strokes.isEmpty()) {
            atomic.delete()
            return
        }
        if (strokes.size > MAX_STROKES || strokes.sumOf { it.points.size.toLong() } > MAX_POINTS) {
            throw IOException("Drawing draft exceeds its storage limit")
        }
        directory.mkdirs()
        val root = JSONObject().apply {
            put("version", FORMAT_VERSION)
            put("strokes", JSONArray().apply {
                strokes.forEach { stroke ->
                    put(JSONObject().apply {
                        put("page", stroke.page)
                        put("color", stroke.color.toLong())
                        put("opacity", stroke.opacity.toDouble())
                        put("width", stroke.width.toDouble())
                        put("points", JSONArray().apply {
                            stroke.points.forEach { put(JSONArray().put(it.x.toDouble()).put(it.y.toDouble())) }
                        })
                    })
                }
            })
        }
        val output = atomic.startWrite()
        try {
            output.write(root.toString().toByteArray(Charsets.UTF_8))
            atomic.finishWrite(output)
        } catch (error: Throwable) {
            atomic.failWrite(output)
            throw error
        }
    }

    private companion object {
        const val FORMAT_VERSION = 1
        const val MAX_DRAFT_BYTES = 64L * 1024L * 1024L
        const val MAX_STROKES = 20_000
        const val MAX_POINTS = 2_000_000
    }
}
