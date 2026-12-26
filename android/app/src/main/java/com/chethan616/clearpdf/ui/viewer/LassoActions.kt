package com.chethan616.clearpdf.ui.viewer

import com.chethan616.clearpdf.core.CommentInfo
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.engine.userMessage
import com.chethan616.clearpdf.ui.AppViewModel
import com.chethan616.clearpdf.ui.OpenDocument
import com.chethan616.clearpdf.text
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.util.Locale

internal fun resolvedLassoSelection(doc: OpenDocument): List<CommentInfo> {
    return doc.lasso.selected.mapNotNull { resolveAnnotation(doc.comments, it) }
}

internal fun isLassoClipboardSupported(comment: CommentInfo): Boolean {
    if (comment.fillSign || comment.replyTo != null || comment.state != null || comment.rect.size < 4) return false
    return when (comment.subtype) {
        "Text", "Square", "Circle" -> true
        "FreeText" -> !comment.kind.contains("callout", ignoreCase = true)
        "Polygon", "PolyLine" -> comment.points.size >= 4 && comment.points.size % 2 == 0 && comment.points.all(Float::isFinite)
        "Ink" -> comment.inkStrokes.isNotEmpty() && comment.inkStrokes.all {
            it.size >= 4 && it.size % 2 == 0 && it.all(Float::isFinite)
        }
        "Line" -> comment.points.size == 4 && comment.points.all(Float::isFinite)
        else -> false
    }
}

internal fun copyLassoSelection(doc: OpenDocument): Int {
    val selected = resolvedLassoSelection(doc)
    val supported = selected.filter(::isLassoClipboardSupported)
    doc.lasso.clipboard = supported
        .map { it.copy(rect = it.rect.toList()) }
    return selected.size - supported.size
}

internal fun isLassoCuttable(doc: OpenDocument, selected: List<CommentInfo>): Boolean =
    selected.isNotEmpty() && selected.all { comment ->
        !comment.locked && isLassoClipboardSupported(comment) &&
            comment.name?.let { name -> doc.comments.none { it.replyTo == name } } != false
    }

internal fun cutLassoSelection(scope: CoroutineScope, vm: AppViewModel, doc: OpenDocument) {
    val selected = resolvedLassoSelection(doc)
    val supported = selected.filter(::isLassoClipboardSupported)
    if (supported.size != selected.size || !isLassoCuttable(doc, supported)) return
    doc.lasso.clipboard = supported.map { it.copy(rect = it.rect.toList()) }
    deleteLassoComments(scope, vm, doc, supported.map(CommentInfo::annotationRef))
}

internal fun deleteLassoSelection(scope: CoroutineScope, vm: AppViewModel, doc: OpenDocument) {
    val selected = resolvedLassoSelection(doc)
    if (selected.any { it.locked }) {
        vm.tell(text(R.string.lasso_locked))
        return
    }
    deleteLassoComments(scope, vm, doc, selected.map(CommentInfo::annotationRef))
}

private fun deleteLassoComments(
    scope: CoroutineScope,
    vm: AppViewModel,
    doc: OpenDocument,
    refs: List<AnnotationRef>,
) {
    if (doc.lasso.busy || refs.isEmpty()) return
    doc.lasso.busy = true
    scope.launch {
        try {
            refreshLassoDocument(doc)
            val comments = refs.mapNotNull { ref -> resolveAnnotation(doc.comments, ref) }
            for ((page, pageComments) in comments.groupBy(CommentInfo::page)) {
                doc.engine.tool(
                    "comment_delete",
                    mapOf(
                        "doc" to doc.id,
                        "page" to page.toInt() + 1,
                        "indices" to pageComments.map { it.index.toInt() + 1 }.distinct().sortedDescending(),
                    ),
                )
            }
            refreshLassoDocument(doc)
            doc.lasso.selected.removeAll(refs.toSet())
            refreshSelectedRefs(doc)
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            vm.tell(e.userMessage)
            refreshAfterLassoFailure(vm, doc)
        } finally {
            doc.lasso.busy = false
        }
    }
}

private val LASSO_RESIZABLE_SUBTYPES = setOf("Square", "Circle", "FreeText", "Stamp", "Ink", "Line", "Polygon", "PolyLine")

internal fun isLassoResizable(selected: List<CommentInfo>): Boolean =
    selected.isNotEmpty() && selected.all { !it.locked && it.subtype in LASSO_RESIZABLE_SUBTYPES && it.rect.size >= 4 }

internal fun isLassoRotatable(selected: List<CommentInfo>): Boolean =
    selected.isNotEmpty() && selected.all {
        !it.locked && it.subtype in setOf("Line", "Polygon", "PolyLine") &&
            it.points.size >= 4 && it.points.size % 2 == 0
    }

internal fun resizeLassoSelection(
    scope: CoroutineScope,
    vm: AppViewModel,
    doc: OpenDocument,
    scale: androidx.compose.ui.geometry.Offset,
) {
    if (doc.lasso.busy || scale == androidx.compose.ui.geometry.Offset(1f, 1f)) return
    val selected = resolvedLassoSelection(doc).filter { it.page.toInt() == doc.lasso.page }
    if (selected.any { it.locked }) {
        vm.tell(text(R.string.lasso_locked))
        return
    }
    if (selected.size != doc.lasso.selected.size || !isLassoResizable(selected)) {
        vm.tell(text(R.string.lasso_resize_unsupported))
        return
    }
    val bounds = lassoBounds(selected) ?: return
    val planned = selected.map { comment ->
        val resize = when (comment.subtype) {
            "Line", "Polygon", "PolyLine" -> scaleLassoPoints(comment.points, bounds, scale)?.let { LassoResize.Points(it) }
            else -> scaleLassoRect(comment.rect, bounds, scale)?.let { LassoResize.Rect(it) }
        } ?: return vm.tell(text(R.string.lasso_resize_unsupported))
        comment.annotationRef() to resize
    }
    doc.lasso.busy = true
    scope.launch {
        var resized = false
        try {
            refreshLassoDocument(doc)
            val comments = planned.mapNotNull { (ref, _) -> resolveAnnotation(doc.comments, ref) }
            if (comments.size != planned.size) throw IllegalStateException("Could not resolve every selected annotation")
            val rects = planned.map { (_, resize) -> (resize as? LassoResize.Rect)?.values?.map(Float::toDouble) }
            val pointSets = planned.map { (_, resize) -> (resize as? LassoResize.Points)?.values?.map(Float::toDouble) }
            doc.engine.tool(
                "comment_edit",
                mapOf(
                    "doc" to doc.id,
                    "page" to comments.first().page.toInt() + 1,
                    "indices" to comments.map { it.index.toInt() + 1 },
                    "rects" to rects,
                    "point_sets" to pointSets,
                ),
            )
            refreshLassoDocument(doc)
            refreshSelectedRefs(doc)
            resized = true
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            vm.tell(e.userMessage)
            refreshAfterLassoFailure(vm, doc)
        } finally {
            if (resized) {
                val path = scaleLassoPath(doc.lasso.selectionPath.toList(), bounds, scale)
                doc.lasso.selectionPath.clear()
                doc.lasso.selectionPath.addAll(path)
            }
            doc.lasso.busy = false
            doc.lasso.resizeScale = androidx.compose.ui.geometry.Offset(1f, 1f)
            refreshSelectedRefs(doc)
        }
    }
}

internal fun moveLassoSelection(
    scope: CoroutineScope,
    vm: AppViewModel,
    doc: OpenDocument,
    delta: androidx.compose.ui.geometry.Offset,
) {
    if (doc.lasso.busy || delta == androidx.compose.ui.geometry.Offset.Zero) return
    if (resolvedLassoSelection(doc).any { it.locked }) {
        vm.tell(text(R.string.lasso_locked))
        return
    }

    val refs = resolvedLassoSelection(doc)
        .filter { it.page.toInt() == doc.lasso.page }
        .map(CommentInfo::annotationRef)
    if (refs.isEmpty()) return
    doc.lasso.busy = true
    scope.launch {
        var moved = false
        try {
            refreshLassoDocument(doc)
            val comments = refs.mapNotNull { ref -> resolveAnnotation(doc.comments, ref) }
            if (comments.size != refs.size) throw IllegalStateException("Could not resolve every selected annotation")
            doc.engine.tool(
                "comment_edit",
                mapOf(
                    "doc" to doc.id,
                    "page" to comments.first().page.toInt() + 1,
                    "indices" to comments.map { it.index.toInt() + 1 },
                    "moves" to comments.map { listOf(delta.x.toDouble(), delta.y.toDouble()) },
                ),
            )
            refreshLassoDocument(doc)
            refreshSelectedRefs(doc)
            moved = true
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            vm.tell(e.userMessage)
            refreshAfterLassoFailure(vm, doc)
        } finally {
            if (moved) {
                val path = moveLassoPath(doc.lasso.selectionPath.toList(), delta)
                doc.lasso.selectionPath.clear()
                doc.lasso.selectionPath.addAll(path)
            }
            doc.lasso.busy = false
            doc.lasso.dragOffset = androidx.compose.ui.geometry.Offset.Zero
            resolvedLassoSelection(doc)
        }
    }
}

internal fun rotateLassoSelection(
    scope: CoroutineScope,
    vm: AppViewModel,
    doc: OpenDocument,
    degrees: Float,
) {
    if (doc.lasso.busy || degrees == 0f) return
    val selected = resolvedLassoSelection(doc).filter { it.page.toInt() == doc.lasso.page }
    if (selected.any { it.locked }) {
        vm.tell(text(R.string.lasso_locked))
        return
    }
    if (selected.size != doc.lasso.selected.size || !isLassoRotatable(selected)) {
        vm.tell(text(R.string.lasso_resize_unsupported))
        return
    }
    val bounds = lassoBounds(selected) ?: return
    val planned = selected.map { comment ->
        rotateLassoPoints(comment.points, bounds, degrees)?.let { comment.annotationRef() to it }
            ?: return vm.tell(text(R.string.lasso_resize_unsupported))
    }
    doc.lasso.busy = true
    scope.launch {
        var rotated = false
        try {
            refreshLassoDocument(doc)
            val comments = planned.mapNotNull { (ref, _) -> resolveAnnotation(doc.comments, ref) }
            if (comments.size != planned.size) throw IllegalStateException("Could not resolve every selected annotation")
            doc.engine.tool(
                "comment_edit",
                mapOf(
                    "doc" to doc.id,
                    "page" to comments.first().page.toInt() + 1,
                    "indices" to comments.map { it.index.toInt() + 1 },
                    "point_sets" to planned.map { (_, points) -> points.map(Float::toDouble) },
                ),
            )
            refreshLassoDocument(doc)
            refreshSelectedRefs(doc)
            rotated = true
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            vm.tell(e.userMessage)
            refreshAfterLassoFailure(vm, doc)
        } finally {
            if (rotated) {
                val path = rotateLassoPath(doc.lasso.selectionPath.toList(), bounds, degrees)
                doc.lasso.selectionPath.clear()
                doc.lasso.selectionPath.addAll(path)
            }
            doc.lasso.busy = false
            refreshSelectedRefs(doc)
        }
    }
}

internal fun pasteLassoClipboard(scope: CoroutineScope, vm: AppViewModel, doc: OpenDocument) {
    if (doc.lasso.busy || doc.lasso.clipboard.isEmpty()) return
    val copies = doc.lasso.clipboard.filter(::isLassoClipboardSupported)
    if (copies.isEmpty()) return
    doc.lasso.busy = true
    scope.launch {
        val addedRefs = mutableListOf<AnnotationRef>()
        var skipped = 0
        try {
            refreshLassoDocument(doc)
            val page = doc.viewer.currentPage.coerceIn(0, (doc.viewer.pages.lastIndex).coerceAtLeast(0))
            val size = doc.viewer.pages.getOrNull(page) ?: return@launch
            for (source in copies) {
                val args = commentAddArgs(source, page, size.width, size.height)
                if (args == null) {
                    skipped++
                    continue
                }
                val result = doc.engine.tool("comment_add", args + ("doc" to doc.id))
                assignToActiveLayer(doc, result)
                refreshLassoDocument(doc)
                val added = result.optJSONObject("comment")
                val name = added?.optString("id")?.takeIf { it.isNotBlank() && it != "null" }
                val index = added?.optInt("index", 0)?.takeIf { it > 0 }?.minus(1)?.toUInt()
                val found = doc.comments.firstOrNull { it.page.toInt() == page && name != null && it.name == name }
                    ?: doc.comments.firstOrNull { it.page.toInt() == page && index != null && it.index == index }
                found?.let { addedRefs += it.annotationRef() }
            }
            doc.lasso.selected.clear()
            doc.lasso.selected.addAll(addedRefs)
            doc.lasso.page = page
            if (skipped > 0) vm.tell(text(R.string.lasso_paste_skipped))
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            doc.lasso.selected.clear()
            doc.lasso.selected.addAll(addedRefs)
            vm.tell(e.userMessage)
            refreshAfterLassoFailure(vm, doc)
        } finally {
            doc.lasso.busy = false
        }
    }
}

private suspend fun assignToActiveLayer(doc: OpenDocument, result: org.json.JSONObject) {
    val layer = doc.activeAnnotationLayer ?: return
    val comment = result.optJSONObject("comment")
    val page = comment?.optInt("page", 0) ?: 0
    val index = comment?.optInt("index", 0) ?: 0
    if (page <= 0 || index <= 0) throw IllegalStateException("Could not determine the pasted annotation's page and index")
    doc.engine.command {
        setCommentOptionalContentLayer(doc.id, (page - 1).toUInt(), (index - 1).toUInt(), layer)
    }
}

private suspend fun refreshLassoDocument(doc: OpenDocument) {
    val info = doc.engine.command { document(doc.id) }
    doc.update(info)
    doc.comments = doc.engine.command { comments(doc.id) }
}

private suspend fun refreshAfterLassoFailure(vm: AppViewModel, doc: OpenDocument) {
    try {
        refreshLassoDocument(doc)
    } catch (e: Exception) {
        if (e is CancellationException) throw e
        vm.tell(e.userMessage)
    }
}

private fun refreshSelectedRefs(doc: OpenDocument) {
    val current = doc.lasso.selected.mapNotNull { resolveAnnotation(doc.comments, it)?.annotationRef() }
    doc.lasso.selected.clear()
    doc.lasso.selected.addAll(current)
}

private sealed interface LassoResize {
    data class Rect(val values: List<Float>) : LassoResize
    data class Points(val values: List<Float>) : LassoResize
}

internal fun commentAddArgs(source: CommentInfo, page: Int, pageWidth: Float, pageHeight: Float): Map<String, Any?>? {
    val rect = source.rect.take(4)
    if (rect.size < 4 || rect.any { !it.isFinite() }) return null
    val left = minOf(rect[0], rect[2])
    val top = minOf(rect[1], rect[3])
    val right = maxOf(rect[0], rect[2])
    val bottom = maxOf(rect[1], rect[3])
    if (pageWidth <= 0f || pageHeight <= 0f || right - left > pageWidth || bottom - top > pageHeight) return null
    fun shift(start: Float, end: Float, limit: Float): Float {
        val lower = -start
        val upper = limit - end
        return if (lower <= upper) 12f.coerceIn(lower, upper) else lower
    }
    val dx = shift(left, right, pageWidth)
    val dy = shift(top, bottom, pageHeight)
    val shifted = listOf(left + dx, top + dy, right + dx, bottom + dy).map { it.toDouble() }
    fun shiftedPoints(points: List<Float>): List<List<Double>> {
        val result = mutableListOf<List<Double>>()
        var index = 0
        while (index + 1 < points.size) {
            result += listOf((points[index] + dx).toDouble(), (points[index + 1] + dy).toDouble())
            index += 2
        }
        return result
    }
    val color = source.color?.let { "#%06X".format(Locale.ROOT, it.toLong() and 0xFFFFFF) }
    val fill = source.fill?.let { "#%06X".format(Locale.ROOT, it.toLong() and 0xFFFFFF) }
    val args = mutableMapOf<String, Any?>("page" to page + 1)
    if (color != null) args["color"] = color
    args["opacity"] = source.opacity.toDouble()
    source.width?.let { args["width"] = it.toDouble() }
    source.author?.let { args["author"] = it }
    when (source.subtype) {
        "Text" -> {
            args["type"] = "note"
            args["at"] = listOf(shifted[0], shifted[1])
            source.contents?.let { args["contents"] = it }
        }
        "Square" -> {
            args["type"] = "rectangle"
            args["rect"] = shifted
            fill?.let { args["fill"] = it }
        }
        "Circle" -> {
            args["type"] = "oval"
            args["rect"] = shifted
            fill?.let { args["fill"] = it }
        }
        "FreeText" -> {
            if (source.kind.contains("callout", ignoreCase = true)) return null
            args["type"] = "textbox"
            args["rect"] = shifted
            source.contents?.let { args["contents"] = it }
            fill?.let { args["fill"] = it }
        }
        "Polygon" -> {
            args["type"] = "polygon"
            args["points"] = shiftedPoints(source.points)
            fill?.let { args["fill"] = it }
        }
        "PolyLine" -> {
            args["type"] = "polyline"
            args["points"] = shiftedPoints(source.points)
        }
        "Ink" -> {
            args["type"] = "ink"
            args["strokes"] = source.inkStrokes.map { shiftedPoints(it) }
        }
        "Line" -> {
            args["type"] = "line"
            val points = shiftedPoints(source.points)
            if (points.size != 2) return null
            args["from"] = points[0]
            args["to"] = points[1]
            if (source.lineEndings.isNotEmpty()) args["endings"] = source.lineEndings
        }
        else -> return null
    }

    return args
}
