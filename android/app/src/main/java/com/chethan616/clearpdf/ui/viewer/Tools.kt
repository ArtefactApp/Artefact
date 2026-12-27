package com.chethan616.clearpdf.ui.viewer

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.chethan616.clearpdf.ui.LocalUndo
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.res.stringResource
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.text
import com.chethan616.clearpdf.core.TextRange
import com.chethan616.clearpdf.engine.userMessage
import com.chethan616.clearpdf.ui.AppViewModel
import com.chethan616.clearpdf.ui.LucideIcons
import com.chethan616.clearpdf.ui.OpenDocument
import com.chethan616.clearpdf.ui.PdfSheet
import com.chethan616.clearpdf.ui.SheetHost
import com.chethan616.clearpdf.ui.pdfColors
import kotlinx.coroutines.Job
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

/** A stroke being drawn: its page, points (in points) and the style it started with. */
class InkStroke(val page: Int, val color: Color, val opacity: Float, val width: Float) {
    val points = mutableStateListOf<Offset>()

    /** The clean shape shown while the finger is held still (press and hold to snap). */
    var preview by mutableStateOf<List<List<Offset>>?>(null)
}

/** How long the finger stays still to snap a stroke to a shape, and how far it may wander. */
private const val SNAP_HOLD_MS = 500L
private val SNAP_SLOP = 8.dp
private const val MAX_INK_POINT_DISTANCE = 2f

/** The text being marked with a markup tool: the page and the glyph range so far, and its rectangles. */
data class MarkupDrag(val range: TextRange, val rects: List<FloatArray>)

/**
 * The touch layer of the active tool over the pages. One finger acts (draws, marks text, places a
 * comment); two fingers still scroll and zoom the page, as in the reference.
 */
@Composable
fun ToolLayer(vm: AppViewModel, doc: OpenDocument) {
    val tool = doc.controller.tool
    if (tool == ViewerTool.None || tool == ViewerTool.Edit) return
    when (tool) {
        ViewerTool.Draw -> if (doc.controller.lassoSelectionMode) LassoLayer(vm, doc) else DrawLayer(vm, doc)
        ViewerTool.Markup -> MarkupLayer(vm, doc)
        ViewerTool.Comment -> TapLayer(doc) { p ->
            if (doc.controller.commentMode == CommentMode.Voice) vm.startVoice(doc, p) else vm.notePrompt = NotePrompt(doc, p)
        }
        ViewerTool.Text -> TapLayer(doc) { p -> vm.textPrompt = TextPrompt(doc, p) }
        ViewerTool.Measure -> MeasureLayer(vm, doc)
        ViewerTool.FillSign -> if (vm.certPlacing === doc) CertPlaceLayer(vm, doc) else FillSignLayer(vm, doc)
        else -> Unit
    }
}

/**
 * The gesture split every tool layer shares: [onOne] gets a one-finger gesture (down, moves, up,
 * or cancelled when a second finger joins), two fingers pan and zoom the view.
 */
fun Modifier.toolGestures(
    doc: OpenDocument,
    onDown: (Offset) -> Unit,
    onMove: (Offset) -> Unit,
    onUp: (Offset, moved: Boolean) -> Unit,
    onCancel: () -> Unit,
    onPointerDown: (PointerInputChange) -> Unit = {},
    ignoreTouchWhileStylus: Boolean = false,
): Modifier = pointerInput(doc) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        var one = true
        var moved = false
        var origin = down.position
        var last = down.position
        var stylusPrimary = down.type.isStylusLike()
        onPointerDown(down)
        onDown(down.position)
        while (true) {
            val event = awaitPointerEvent()
            val pressed = event.changes.filter { it.pressed }
            if (pressed.isEmpty()) break
            val stylus = pressed.filter { it.type.isStylusLike() }
            if (ignoreTouchWhileStylus && stylusPrimary) {
                event.changes.filter { it.pressed && it.type == PointerType.Touch }.forEach { it.consume() }
                if (stylus.isEmpty()) break
            } else if (ignoreTouchWhileStylus && stylus.isNotEmpty()) {
                onCancel()
                stylusPrimary = true
                one = true
                moved = false
                val primary = stylus.first()
                origin = primary.position
                last = primary.position
                event.changes.filter { it.pressed && it.type == PointerType.Touch }.forEach { it.consume() }
                onPointerDown(primary)
                onDown(primary.position)
                continue
            }
            val active = if (ignoreTouchWhileStylus && stylusPrimary) stylus else pressed
            if (active.size > 1) {
                if (one) {
                    one = false
                    onCancel()
                }
                val zoom = event.calculateZoom()
                if (zoom != 1f) doc.viewer.zoomBy(zoom, event.calculateCentroid())
                val pan = event.calculatePan()
                if (pan != Offset.Zero) doc.viewer.scrollBy(pan.x, pan.y)
                event.changes.forEach { if (it.positionChanged()) it.consume() }
                continue
            }
            if (!one) continue
            val c = active.first()
            if (c.positionChanged()) {
                if ((c.position - origin).getDistance() > viewConfiguration.touchSlop) moved = true
                last = c.position
                onMove(c.position)
                c.consume()
            }
        }

        if (one) onUp(last, moved)
    }
}

internal fun PointerType.isStylusLike(): Boolean = this == PointerType.Stylus || this == PointerType.Eraser

/** A tool that acts on a tap (Comment, Text): two fingers scroll, a tap on a page calls [onTap]. */
@Composable
private fun TapLayer(doc: OpenDocument, onTap: (PagePoint) -> Unit) {
    Box(
        Modifier.fillMaxSize().toolGestures(
            doc,
            onDown = {},
            onMove = { },
            onUp = { p, moved -> if (!moved) doc.viewer.screenToPage(p)?.let(onTap) },
            onCancel = {},
        ),
    )
}

@Composable
private fun LassoLayer(vm: AppViewModel, doc: OpenDocument) {
    val scope = rememberCoroutineScope()
    val state = doc.lasso
    val pathFade = remember(state) { Animatable(0f) }
    LaunchedEffect(state.selectionPathGeneration) {
        if (state.selectionPath.size < 3) {
            pathFade.snapTo(0f)
            state.selectionPathAlpha = 0f
            return@LaunchedEffect
        }
        pathFade.snapTo(1f)
        state.selectionPathAlpha = 1f
        delay(180)
        pathFade.animateTo(0f, animationSpec = tween(450)) {
            state.selectionPathAlpha = value
        }
        state.selectionPath.clear()
    }
    var dragStart by remember(doc) { mutableStateOf<PagePoint?>(null) }
    var dragging by remember(doc) { mutableStateOf(false) }
    var resizing by remember(doc) { mutableStateOf(false) }
    var resizeGrabOffset by remember(doc) { mutableStateOf(Offset.Zero) }
    val resizeHitRadius = with(LocalDensity.current) { 24.dp.toPx() }
    val hitTolerance = with(LocalDensity.current) { 8.dp.toPx() }
    fun pageHitTolerance(page: Int): Float =
        doc.viewer.pixelsPerPoint(page).takeIf { it.isFinite() && it > 0f }?.let { hitTolerance / it } ?: 0f

    Box(
        Modifier.fillMaxSize().toolGestures(
            doc,
            onDown = { screen ->
                dragStart = doc.viewer.screenToPage(screen)
                val start = dragStart ?: return@toolGestures
                if (state.selected.any { it.page.toInt() != start.page }) state.selected.clear()
                state.page = start.page
                state.path.clear()
                state.dragOffset = Offset.Zero
                state.resizeScale = Offset(1f, 1f)
                val selected = resolvedLassoSelection(doc).filter { it.page.toInt() == start.page }
                val bounds = lassoBounds(selected)
                val handle = bounds?.let { doc.viewer.pageToScreen(start.page, it.right, it.bottom) }
                resizing = !state.busy && isLassoResizable(selected) && handle != null &&
                    (handle - screen).getDistance() <= resizeHitRadius
                resizeGrabOffset = bounds?.let { Offset(it.right - start.x, it.bottom - start.y) } ?: Offset.Zero
                val selectedOnPage = selected.filter { it.page.toInt() == start.page }
                val selectedBoundsHit = lassoBoundsContainPoint(
                    Offset(start.x, start.y),
                    selectedOnPage,
                    pageHitTolerance(start.page),
                )
                dragging = !state.busy && !resizing && selectedBoundsHit
                if (!dragging && !resizing) {
                    state.clearSelectionPath()
                    state.path.add(Offset(start.x, start.y))
                }
            },
            onMove = { screen ->
                val start = dragStart ?: return@toolGestures
                val at = doc.viewer.screenToPageOf(start.page, screen) ?: return@toolGestures
                if (resizing) {
                    val selected = resolvedLassoSelection(doc).filter { it.page.toInt() == start.page }
                    val bounds = lassoBounds(selected) ?: return@toolGestures
                    val width = bounds.width
                    val height = bounds.height
                    val targetX = at.x + resizeGrabOffset.x
                    val targetY = at.y + resizeGrabOffset.y
                    state.resizeScale = Offset(
                        ((targetX - bounds.left) / width).coerceIn(0.1f, 10f),
                        ((targetY - bounds.top) / height).coerceIn(0.1f, 10f),
                    )
                } else if (dragging) {
                    lassoPageDelta(start, at)?.let { state.dragOffset = it }
                } else {
                    val point = Offset(at.x, at.y)
                    if (state.path.lastOrNull()?.let { (point - it).getDistance() >= 1f } != false) state.path.add(point)
                }
            },
            onUp = { screen, moved ->
                val start = dragStart
                val end = start?.let { doc.viewer.screenToPageOf(it.page, screen) }
                if (resizing && moved) {
                    resizeLassoSelection(scope, vm, doc, state.resizeScale)
                } else if (dragging && moved && start != null && end != null) {
                    lassoPageDelta(start, end)?.let { moveLassoSelection(scope, vm, doc, it) }
                } else if (!dragging && !resizing && start != null) {
                    val polygon = state.path.toList()
                    if (moved && polygon.size >= 3) {
                        state.selected.clear()
                        val selected = selectAnnotations(doc.comments, start.page, polygon)
                        state.selected.addAll(selected)
                        if (selected.isNotEmpty()) state.showSelectionPath(polygon) else state.clearSelectionPath()
                    } else {
                        val hit = doc.comments.lastOrNull { comment ->
                            comment.page.toInt() == start.page &&
                                annotationContainsPoint(Offset(start.x, start.y), comment, pageHitTolerance(start.page))
                        }
                        state.selected.clear()
                        hit?.let { state.selected.add(it.annotationRef()) }
                        state.clearSelectionPath()
                    }
                }
                dragStart = null
                dragging = false
                resizing = false
                state.path.clear()
                if (!state.busy) state.dragOffset = Offset.Zero
                if (!state.busy) state.resizeScale = Offset(1f, 1f)
                resizeGrabOffset = Offset.Zero
            },
            onCancel = {
                dragStart = null
                dragging = false
                resizing = false
                state.path.clear()
                state.dragOffset = Offset.Zero
                state.resizeScale = Offset(1f, 1f)
                resizeGrabOffset = Offset.Zero
            },
        ),
    )
}

@Composable
private fun DrawLayer(vm: AppViewModel, doc: OpenDocument) {
    val prefs = vm.toolPrefs
    val context = LocalContext.current.applicationContext
    val draftStore = remember(doc) {
        DrawDraftStore(context, doc.source?.toString() ?: doc.file.absolutePath)
    }
    val strokes = remember(doc) { mutableStateListOf<InkStroke>() }
    var historyRevision by remember(doc) { mutableIntStateOf(0) }
    val history = remember(doc) { DrawInkHistory<InkStroke> { historyRevision++ } }
    var draftReady by remember(doc) { mutableStateOf(false) }
    var committing by remember(doc) { mutableStateOf(false) }
    var draftSaveErrorShown by remember(doc) { mutableStateOf(false) }
    var pendingErase by remember(doc) { mutableStateOf(false) }
    var current by remember(doc) { mutableStateOf<InkStroke?>(null) }
    var erasing by remember(doc) { mutableStateOf(false) }
    var stylusEraser by remember(doc) { mutableStateOf(false) }
    var eraserPage by remember(doc) { mutableStateOf<Int?>(null) }
    var activeEraserMode by remember(doc) { mutableStateOf(prefs.eraserMode) }
    var eraserCursor by remember(doc) { mutableStateOf<Pair<Int, Offset>?>(null) }
    var activeEraserRadius by remember(doc) { mutableStateOf(prefs.eraserRadius) }
    var eraseBefore by remember(doc) { mutableStateOf<List<InkStroke>?>(null) }
    val eraserPath = remember(doc) { mutableStateListOf<Offset>() }
    LaunchedEffect(doc, draftStore) {
        try {
            val restored = withContext(Dispatchers.IO) { draftStore.load() }
            val valid = restored.filter { it.page in 0 until doc.pageCount }
            if (valid.size != restored.size) {
                vm.tell(text(R.string.draw_draft_pages_missing))
                withContext(Dispatchers.IO) { draftStore.save(valid) }
            }
            valid.map(DrawDraftStroke::toInkStroke).forEach { stroke ->
                strokes.add(stroke)
                history.recordAdded(stroke)
            }
        } catch (error: Exception) {
            if (error is kotlinx.coroutines.CancellationException) throw error
            vm.tell(error.userMessage)
        } finally {
            draftReady = true
        }
    }
    LaunchedEffect(doc, draftStore, draftReady, committing) {
        if (!draftReady || committing) return@LaunchedEffect
        while (true) {
            delay(500)
            val snapshot = strokes.map(InkStroke::toDraft)
            try {
                withContext(Dispatchers.IO) { draftStore.save(snapshot) }
                draftSaveErrorShown = false
            } catch (error: Exception) {
                if (error is kotlinx.coroutines.CancellationException) throw error
                if (!draftSaveErrorShown) vm.tell(error.userMessage)
                draftSaveErrorShown = true
            }
        }
    }
    // Each new stroke captures its style, so changing a picker never recolours existing ink.
    DisposableEffect(doc) {
        doc.commitTool = commit@{
            if (committing || !draftReady || current != null || erasing || pendingErase) return@commit null
            val batches = drawableInkStrokes(strokes).groupBy { InkBatch(it.page, it.color, it.opacity, it.width) }.toList()
            if (batches.isEmpty()) {
                strokes.clear()
                history.clear()
                return@commit null
            }
            committing = true
            val job = vm.launchToolCommit {
                try {
                    for ((batch, list) in batches) {
                        val batchStrokes = list.toSet()
                        withContext(Dispatchers.IO) { draftStore.save(strokes.map(InkStroke::toDraft)) }
                        vm.runToolNow(
                            doc,
                            "comment_add",
                            mapOf(
                                "page" to batch.page + 1, "type" to "ink",
                                "strokes" to list.map { s -> s.points.map { listOf(it.x.toDouble(), it.y.toDouble()) } },
                                "color" to batch.color.hex(), "opacity" to batch.opacity.toDouble(), "width" to batch.width.toDouble(),
                                "author" to prefs.author.ifBlank { null },
                            ),
                        )
                        val remaining = strokes.filterNot { it in batchStrokes }
                        try {
                            withContext(Dispatchers.IO) { draftStore.save(remaining.map(InkStroke::toDraft)) }
                        } catch (error: Exception) {
                            strokes.removeAll(batchStrokes)
                            history.clear()
                            strokes.forEach(history::recordAdded)
                            throw error
                        }
                        strokes.removeAll(batchStrokes)
                        history.clear()
                        strokes.forEach(history::recordAdded)
                    }
                } catch (error: Exception) {
                    if (error is kotlinx.coroutines.CancellationException) throw error
                    vm.tell(error.userMessage)
                } finally {
                    committing = false
                }
            }
            doc.pendingToolCommit = job
            job.invokeOnCompletion {
                if (doc.pendingToolCommit === job) doc.pendingToolCommit = null
            }
            job
        }
        doc.localUndo = LocalUndo(
            canUndo = { historyRevision; !pendingErase && !committing && history.canUndo },
            canRedo = { historyRevision; !pendingErase && !committing && history.canRedo },
            undo = { history.undo(strokes) { vm.undoDrawErase(doc) } },
            redo = { history.redo(strokes) { vm.redoDrawErase(doc) } },
        )
        onDispose {
            doc.localUndo = null
        }
    }
    // press and hold: where the finger has been still since, and when it last moved further
    var stillAt by remember(doc) { mutableStateOf(Offset.Zero) }
    var movedAt by remember(doc) { mutableStateOf(0L) }
    val slop = with(LocalDensity.current) { SNAP_SLOP.toPx() }
    LaunchedEffect(current, prefs.snapToShape) {
        val s = current ?: return@LaunchedEffect
        while (true) {
            delay(50)
            if (prefs.snapToShape && doc.controller.drawMode == DrawMode.Pen && s.preview == null && System.currentTimeMillis() - movedAt >= SNAP_HOLD_MS) {
                s.preview = ShapeSnap.recognise(s.points.toList())?.outline()?.let(::listOf)
            }
        }
    }
    Box(
        Modifier.fillMaxSize().toolGestures(
            doc,
            onDown = { p ->
                if (pendingErase || committing || !draftReady) return@toolGestures
                val at = doc.viewer.screenToPage(p) ?: return@toolGestures
                if (doc.controller.drawMode == DrawMode.Eraser || stylusEraser) {
                    erasing = true
                    eraserPage = at.page
                    activeEraserMode = prefs.eraserMode
                    activeEraserRadius = prefs.eraserRadius
                    eraserCursor = at.page to Offset(at.x, at.y)
                    eraseBefore = strokes.toList()
                    eraserPath.clear()
                    eraserPath.add(Offset(at.x, at.y))
                } else {
                    stillAt = p
                    movedAt = System.currentTimeMillis()
                    val style = if (doc.controller.drawMode == DrawMode.Highlighter) StyledTool.InkHighlighter else StyledTool.Ink
                    val width = if (style == StyledTool.InkHighlighter) prefs.highlighterWidth else prefs.inkWidth
                    val stroke = InkStroke(at.page, prefs.color(style), prefs.opacity(style), width)
                    stroke.points.add(Offset(at.x, at.y))
                    current = stroke
                    if (doc.controller.drawMode == DrawMode.Shape) {
                        stroke.preview = drawShapePaths(prefs.drawShape, stroke.points.first(), stroke.points.first())
                    } else {
                        strokes.add(stroke)
                    }
                }
            },
            onMove = { p ->
                if (erasing) {
                    val at = doc.viewer.screenToPage(p, nearest = true) ?: return@toolGestures
                    if (at.page == eraserPage) {
                        val point = Offset(at.x, at.y)
                        val previous = eraserPath.last()
                        if ((point - previous).getDistance() >= 0.75f) {
                            if (eraserPath.size >= MAX_ERASER_POINTS) {
                                val reduced = eraserPath.filterIndexed { index, _ -> index % 2 == 0 }.toMutableList()
                                if (reduced.last() != eraserPath.last()) reduced.add(eraserPath.last())
                                eraserPath.clear()
                                eraserPath.addAll(reduced)
                            }
                            eraserPath.add(point)
                            if (eraserPath.size >= 3) {
                                val smoothed = smoothInkStroke(eraserPath.toList())
                                eraserPath.clear()
                                eraserPath.addAll(smoothed)
                            }
                        }
                        eraserCursor = at.page to point
                        // Keep live previews linear in gesture length; the full path is reapplied on release.
                        if (activeEraserMode == DrawEraserMode.Stroke) {
                            val after = eraseDraftInk(
                                eraseBefore ?: strokes.toList(),
                                at.page,
                                eraserPath.toList(),
                                activeEraserRadius,
                            )
                            if (after != strokes) {
                                strokes.clear()
                                strokes.addAll(after)
                            }
                        }
                    }
                    return@toolGestures
                }
                val s = current ?: return@toolGestures
                if ((p - stillAt).getDistance() > slop) {
                    stillAt = p
                    movedAt = System.currentTimeMillis()
                    s.preview = null
                }
                val at = doc.viewer.screenToPage(p, nearest = true) ?: return@toolGestures
                if (at.page == s.page) {
                    val point = Offset(at.x, at.y)
                    if (doc.controller.drawMode == DrawMode.Shape) {
                        val start = s.points.firstOrNull() ?: point
                        s.points.clear()
                        s.points.add(start)
                        s.points.add(point)
                        s.preview = drawShapePaths(prefs.drawShape, start, point)
                    } else {
                        appendInkPoint(s.points, point)
                    }
                }
            },
            onUp = { _, _ ->
                val s = current
                current = null
                if (erasing) {
                    val radius = activeEraserRadius
                    erasing = false
                    val page = eraserPage
                    val path = eraserPath.toList()
                    val before = eraseBefore ?: strokes.toList()
                    eraseBefore = null
                    eraserPage = null
                    eraserCursor = null
                    eraserPath.clear()
                    if (page != null && path.isNotEmpty()) {
                        val after = when (activeEraserMode) {
                            DrawEraserMode.Stroke -> eraseDraftInk(before, page, path, radius)
                            DrawEraserMode.Object -> eraseDraftObjects(before, page, path, radius)
                            DrawEraserMode.Area -> eraseDraftArea(before, page, path)
                        }
                        strokes.clear()
                        strokes.addAll(after)
                        pendingErase = true
                        fun completeErase(erasedDocument: Boolean) {
                            pendingErase = false
                            if (doc.controller.tool == ViewerTool.Draw && doc.localUndo != null && (after != before || erasedDocument)) {
                                history.recordErase(before, after, erasedDocument)
                            }
                        }
                        fun restoreAfterEraseFailure() {
                            pendingErase = false
                            strokes.clear()
                            strokes.addAll(before)
                        }
                        when (activeEraserMode) {
                            DrawEraserMode.Stroke -> vm.eraseInk(
                                doc,
                                page,
                                path,
                                radius,
                                onDone = ::completeErase,
                                onError = ::restoreAfterEraseFailure,
                            )
                            DrawEraserMode.Object -> {
                                val hits = doc.comments.filter { comment ->
                                    comment.page.toInt() == page && !comment.locked &&
                                        annotationIntersectsEraserPath(comment, path, radius)
                                }
                                vm.deleteAnnotations(doc, hits, ::completeErase, ::restoreAfterEraseFailure)
                            }
                            DrawEraserMode.Area -> {
                                val hits = if (path.size >= 3) {
                                    selectAnnotations(doc.comments, page, path)
                                        .mapNotNull { ref -> resolveAnnotation(doc.comments, ref) }
                                        .filterNot { it.locked }
                                } else {
                                    emptyList()
                                }
                                vm.deleteAnnotations(doc, hits, ::completeErase, ::restoreAfterEraseFailure)
                            }
                        }
                    }
                } else if (s != null && doc.controller.drawMode == DrawMode.Shape) {
                    val start = s.points.firstOrNull()
                    val end = s.points.lastOrNull()
                    val args = if (start != null && end != null) {
                        drawShapeArgs(
                            prefs.drawShape,
                            start,
                            end,
                            s.page,
                            s.color.hex(),
                            s.opacity,
                            s.width,
                            prefs.author,
                            prefs.color(StyledTool.ShapeFill).hex().takeIf { prefs.shapeFillEnabled },
                        )
                    } else {
                        null
                    }
                    if (args == null) {
                        vm.tell(text(R.string.draw_shape_too_small))
                    } else {
                        val job = vm.runTool(doc, "comment_add", args, onDone = { result ->
                            history.recordDocumentEdit()
                            if (prefs.autoSelectShapes) {
                                val comment = result.optJSONObject("comment")
                                val page = comment?.optInt("page", 0)?.minus(1) ?: -1
                                val index = comment?.optInt("index", 0)?.minus(1) ?: -1
                                doc.comments.firstOrNull { it.page.toInt() == page && it.index.toInt() == index }?.let { created ->
                                    doc.lasso.selected.clear()
                                    doc.lasso.selected.add(created.annotationRef())
                                    doc.lasso.page = page
                                    doc.controller.lassoSelectionMode = true
                                }
                            }
                        })
                        if (job != null) {
                            doc.pendingToolCommit = job
                            job.invokeOnCompletion {
                                if (doc.pendingToolCommit === job) doc.pendingToolCommit = null
                            }
                        }
                    }
                } else if (s != null) {
                    // Recognise before smoothing so deliberately drawn corners still snap cleanly.
                    val shape = if (doc.controller.drawMode == DrawMode.Pen) {
                        if (prefs.snapToShape) s.preview?.singleOrNull() ?: ShapeSnap.recognise(s.points.toList())?.outline() else null
                    } else {
                        null
                    }
                    s.preview = null
                    if (shape != null) {
                        s.points.clear()
                        s.points.addAll(shape)
                    } else {
                        val smoothed = smoothInkStroke(s.points.toList())
                        s.points.clear()
                        s.points.addAll(smoothed)
                    }
                    history.recordAdded(s)
                }
            },
            onCancel = {
                current?.let { strokes.remove(it) }
                current = null
                eraseBefore?.let { before -> strokes.clear(); strokes.addAll(before) }
                eraseBefore = null
                erasing = false
                stylusEraser = false
                eraserPage = null
                eraserCursor = null
                eraserPath.clear()
            },
            onPointerDown = { stylusEraser = it.type == PointerType.Eraser },
            ignoreTouchWhileStylus = true,
        ).pointerInput(doc, doc.controller.drawMode) {
            eraserCursor = null
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Final)
                    val change = event.changes.firstOrNull() ?: continue
                    if (
                        change.type != PointerType.Mouse && change.type != PointerType.Stylus && change.type != PointerType.Eraser ||
                        change.pressed
                    ) continue
                    when (event.type) {
                        PointerEventType.Move -> {
                            val at = doc.viewer.screenToPage(change.position)
                            activeEraserRadius = prefs.eraserRadius
                            eraserCursor = if ((doc.controller.drawMode == DrawMode.Eraser || change.type == PointerType.Eraser) && at != null) {
                                at.page to Offset(at.x, at.y)
                            } else null
                        }
                        PointerEventType.Exit -> eraserCursor = null
                        else -> Unit
                    }
                }
            }
        },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val previewShapes = current?.takeIf { doc.controller.drawMode == DrawMode.Shape }
            for (s in strokes + listOfNotNull(previewShapes)) {
                val paths = s.preview ?: listOf(s.points.toList())
                val ppp = doc.viewer.pixelsPerPoint(s.page)
                for (pts in paths) {
                    if (pts.isEmpty()) continue
                    if (pts.size == 1) {
                        val center = doc.viewer.pageToScreen(s.page, pts[0].x, pts[0].y)
                        drawCircle(s.color.copy(alpha = s.opacity), s.width * ppp / 2f, center)
                        continue
                    }
                    val path = Path()
                    pts.forEachIndexed { i, pt ->
                        val o = doc.viewer.pageToScreen(s.page, pt.x, pt.y)
                        if (i == 0) path.moveTo(o.x, o.y) else path.lineTo(o.x, o.y)
                    }
                    drawPath(
                        path, s.color.copy(alpha = s.opacity),
                        style = Stroke(width = s.width * ppp, cap = StrokeCap.Round, join = StrokeJoin.Round),
                    )
                }
            }
            eraserCursor?.let { (page, point) ->
                if (doc.controller.drawMode == DrawMode.Eraser) {
                    val center = doc.viewer.pageToScreen(page, point.x, point.y)
                    val radius = activeEraserRadius * doc.viewer.pixelsPerPoint(page)
                    drawCircle(Color(0x22FFFFFF), radius, center)
                    drawCircle(Color(0xFFE52237), radius, center, style = Stroke(width = 1.5.dp.toPx()))
                }
            }
            if (erasing && eraserPage != null && eraserPath.size > 1 && activeEraserMode != DrawEraserMode.Stroke) {
                val page = eraserPage ?: return@Canvas
                val path = Path()
                eraserPath.forEachIndexed { index, point ->
                    val screen = doc.viewer.pageToScreen(page, point.x, point.y)
                    if (index == 0) path.moveTo(screen.x, screen.y) else path.lineTo(screen.x, screen.y)
                }
                if (activeEraserMode == DrawEraserMode.Area && eraserPath.size >= 3) path.close()
                val tint = if (activeEraserMode == DrawEraserMode.Area) Color(0x33E52237) else Color(0x88E52237)
                if (activeEraserMode == DrawEraserMode.Area && eraserPath.size >= 3) drawPath(path, tint)
                drawPath(path, Color(0xFFE52237), style = Stroke(width = 1.5.dp.toPx()))
            }
        }
    }
}

internal fun appendInkPoint(points: MutableList<Offset>, point: Offset) {
    val previous = points.lastOrNull()
    if (previous == null) {
        points.add(point)
        return
    }
    val distance = (point - previous).getDistance()
    if (distance <= 0.25f) return
    val steps = kotlin.math.ceil(distance / MAX_INK_POINT_DISTANCE).toInt().coerceAtLeast(1)
    for (step in 1..steps) {
        points.add(previous + (point - previous) * (step.toFloat() / steps))
    }
    smoothLiveInkPoint(points)
}

internal fun drawableInkStrokes(strokes: List<InkStroke>): List<InkStroke> = strokes.filter { it.points.isNotEmpty() }

private data class InkBatch(val page: Int, val color: Color, val opacity: Float, val width: Float)

private const val MAX_ERASER_POINTS = 4096

internal fun eraseDraftInk(strokes: List<InkStroke>, page: Int, path: List<Offset>, radius: Float): List<InkStroke> {
    if (path.isEmpty()) return strokes
    val pathMinX = path.minOf { it.x } - radius
    val pathMaxX = path.maxOf { it.x } + radius
    val pathMinY = path.minOf { it.y } - radius
    val pathMaxY = path.maxOf { it.y } + radius
    val result = mutableListOf<InkStroke>()
    for (stroke in strokes) {
        if (stroke.page != page) {
            result.add(stroke)
            continue
        }
        val source = stroke.points.toList()
        if (source.isEmpty()) continue
        val strokeMinX = source.minOf { it.x }
        val strokeMaxX = source.maxOf { it.x }
        val strokeMinY = source.minOf { it.y }
        val strokeMaxY = source.maxOf { it.y }
        if (strokeMaxX < pathMinX || strokeMinX > pathMaxX || strokeMaxY < pathMinY || strokeMinY > pathMaxY) {
            result.add(stroke)
            continue
        }
        val sampled = mutableListOf<Offset>()
        for ((a, b) in source.zipWithNext()) {
            val steps = ((b - a).getDistance() / (radius / 2f)).toInt().coerceIn(1, 2000)
            for (step in 0 until steps) sampled.add(a + (b - a) * (step.toFloat() / steps))
        }
        source.lastOrNull()?.let(sampled::add)
        if (sampled.isEmpty()) continue
        val pieces = mutableListOf<MutableList<Offset>>()
        var run = mutableListOf<Offset>()
        var erased = false
        for (point in sampled) {
            if (nearEraserPath(point, path, radius)) {
                erased = true
                if (run.size >= 2) pieces.add(run)
                run = mutableListOf()
            } else {
                run.add(point)
            }
        }
        if (run.size >= 2) pieces.add(run)
        if (!erased) {
            result.add(stroke)
        } else {
            pieces.forEach { points ->
                result.add(InkStroke(stroke.page, stroke.color, stroke.opacity, stroke.width).also { it.points.addAll(points) })
            }
        }
    }
    return result
}

internal fun eraseDraftObjects(strokes: List<InkStroke>, page: Int, path: List<Offset>, radius: Float): List<InkStroke> {
    if (path.isEmpty()) return strokes
    return strokes.filterNot { stroke ->
        stroke.page == page && stroke.points.zipWithNext().any { (from, to) ->
            segmentNearEraserPath(from, to, path, radius + stroke.width / 2f)
        }
    }
}

internal fun annotationIntersectsEraserPath(
    comment: com.chethan616.clearpdf.core.CommentInfo,
    path: List<Offset>,
    radius: Float,
): Boolean {
    if (path.isEmpty() || !radius.isFinite() || radius < 0f) return false
    return eraserPathSamples(path, radius).any { annotationContainsPoint(it, comment, radius) }
}

internal fun eraseDraftArea(strokes: List<InkStroke>, page: Int, polygon: List<Offset>): List<InkStroke> {
    if (polygon.size < 3) return strokes
    return strokes.filterNot { stroke ->
        stroke.page == page && stroke.points.size >= 2 &&
            lassoIntersectsInkStrokes(
                polygon,
                listOf(stroke.points.flatMap { listOf(it.x, it.y) }),
                stroke.width,
            )
    }
}

private fun eraserPathSamples(path: List<Offset>, radius: Float): List<Offset> {
    if (path.size < 2) return path
    val stepSize = (radius / 2f).coerceAtLeast(0.5f)
    val samples = ArrayList<Offset>(path.size)
    samples += path.first()
    for ((start, end) in path.zipWithNext()) {
        val steps = kotlin.math.ceil((end - start).getDistance() / stepSize).toInt().coerceIn(1, 512)
        for (step in 1..steps) {
            if (samples.size >= MAX_ERASER_POINTS * 4) return samples
            samples += start + (end - start) * (step.toFloat() / steps)
        }
    }
    return samples
}

private fun nearEraserPath(point: Offset, path: List<Offset>, radius: Float): Boolean {
    if (path.size == 1) return (point - path[0]).getDistance() <= radius
    return path.zipWithNext().any { (a, b) ->
        val segment = b - a
        val lengthSquared = segment.x * segment.x + segment.y * segment.y
        val t = if (lengthSquared > 0f) (((point - a).x * segment.x + (point - a).y * segment.y) / lengthSquared).coerceIn(0f, 1f) else 0f
        (point - (a + segment * t)).getDistance() <= radius
    }
}

private fun segmentNearEraserPath(from: Offset, to: Offset, path: List<Offset>, radius: Float): Boolean {
    if (path.size == 1) return pointSegmentDistance(path.single(), from, to) <= radius
    return path.zipWithNext().any { (a, b) ->
        segmentDistance(from, to, a, b) <= radius
    }
}

private fun pointSegmentDistance(point: Offset, from: Offset, to: Offset): Float {
    val segment = to - from
    val lengthSquared = segment.x * segment.x + segment.y * segment.y
    val t = if (lengthSquared > 0f) (((point - from).x * segment.x + (point - from).y * segment.y) / lengthSquared).coerceIn(0f, 1f) else 0f
    return (point - (from + segment * t)).getDistance()
}

private fun segmentDistance(a: Offset, b: Offset, c: Offset, d: Offset): Float {
    if (segmentsIntersect(a, b, c, d)) return 0f
    return minOf(
        pointSegmentDistance(a, c, d),
        pointSegmentDistance(b, c, d),
        pointSegmentDistance(c, a, b),
        pointSegmentDistance(d, a, b),
    )
}

private fun segmentsIntersect(a: Offset, b: Offset, c: Offset, d: Offset): Boolean {
    fun orientation(p: Offset, q: Offset, r: Offset): Float =
        (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
    val o1 = orientation(a, b, c)
    val o2 = orientation(a, b, d)
    val o3 = orientation(c, d, a)
    val o4 = orientation(c, d, b)
    return o1 * o2 < 0f && o3 * o4 < 0f
}

@Composable
private fun MarkupLayer(vm: AppViewModel, doc: OpenDocument) {
    val scope = rememberCoroutineScope()
    var drag by remember { mutableStateOf<MarkupDrag?>(null) }
    var anchor by remember { mutableStateOf<Pair<Int, UInt>?>(null) }
    var job by remember { mutableStateOf<Job?>(null) }
    val eng = vm.engine ?: return
    val markup = doc.controller.markup
    val color = vm.toolPrefs.color(markup.styled)
    val opacity = vm.toolPrefs.opacity(markup.styled)

    fun extendTo(p: Offset) {
        val (page, a) = anchor ?: return
        val at = doc.viewer.screenToPage(p, nearest = true) ?: return
        if (at.page != page) return
        job?.cancel()
        job = scope.launch {
            val g = withContext(eng.commands) { eng.session.nearestGlyph(doc.id, page.toUInt(), at.x, at.y) } ?: return@launch
            val s = minOf(a, g)
            val e = maxOf(a, g) + 1u
            val range = TextRange(page.toUInt(), s, e)
            val rects = withContext(eng.commands) { eng.session.textRects(doc.id, range) }
            drag = MarkupDrag(range, rects.toList().chunked(4).filter { it.size == 4 }.map { it.toFloatArray() })
        }
    }

    Box(
        Modifier.fillMaxSize().toolGestures(
            doc,
            onDown = { p ->
                val at = doc.viewer.screenToPage(p) ?: return@toolGestures
                scope.launch {
                    val n = withContext(eng.commands) { eng.session.glyphCount(doc.id, at.page.toUInt()) }
                    if (n == 0u) {
                        vm.tell(text(R.string.toolbar_no_text_to_mark))
                        return@launch
                    }
                    val g = withContext(eng.commands) { eng.session.nearestGlyph(doc.id, at.page.toUInt(), at.x, at.y) } ?: return@launch
                    anchor = at.page to g
                }
            },
            onMove = { p -> extendTo(p) },
            onUp = { _, _ ->
                val d = drag
                drag = null
                anchor = null
                if (d != null && d.rects.isNotEmpty()) {
                    // the sub-tool and its colour as they are now, not when the layer was made
                    val m = doc.controller.markup
                    vm.addMarkup(doc, m, d.range.page.toInt(), d.rects, vm.toolPrefs.color(m.styled), vm.toolPrefs.opacity(m.styled))
                }
            },
            onCancel = {
                drag = null
                anchor = null
            },
        ),
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val d = drag ?: return@Canvas
            val page = d.range.page.toInt()
            for (r in d.rects) {
                val a = doc.viewer.pageToScreen(page, r[0], r[1])
                val b = doc.viewer.pageToScreen(page, r[2], r[3])
                when (markup) {
                    TextMarkup.Highlight -> drawRect(color.copy(alpha = 0.4f * opacity), a, Size(b.x - a.x, b.y - a.y))
                    TextMarkup.Underline -> drawLine(color.copy(alpha = opacity), Offset(a.x, b.y - 1f), Offset(b.x, b.y - 1f), 2.dp.toPx())
                    TextMarkup.Strikethrough -> drawLine(color.copy(alpha = opacity), Offset(a.x, (a.y + b.y) / 2f), Offset(b.x, (a.y + b.y) / 2f), 2.dp.toPx())
                }
            }
        }
    }
}

/** Which property picker a sub-toolbar has open. */
enum class Picker { None, Color, Width, TextSize, Style, EraserModes, ShapeLibrary, SelectionStyle }

/** The active tool's sub-toolbar. */
@Composable
fun ToolSubToolbar(vm: AppViewModel, doc: OpenDocument) {
    val ctl = doc.controller
    val prefs = vm.toolPrefs
    val picker = ctl.picker
    fun toggle(p: Picker) {
        ctl.pickerStyle = null
        ctl.picker = if (ctl.picker == p) Picker.None else p
    }
    CompositionLocalProvider(LocalToolbarLabels provides vm.toolbarLabels) {
    when (ctl.tool) {
        ViewerTool.Markup -> SubToolbar {
            SubTool(LucideIcons.Highlighter, stringResource(R.string.toolbar_text_highlight), ctl.markup == TextMarkup.Highlight, { ctl.markup = TextMarkup.Highlight })
            SubTool(LucideIcons.Underline, stringResource(R.string.common_tool_underline), ctl.markup == TextMarkup.Underline, { ctl.markup = TextMarkup.Underline })
            SubTool(LucideIcons.Strikethrough, stringResource(R.string.toolbar_strikethrough), ctl.markup == TextMarkup.Strikethrough, { ctl.markup = TextMarkup.Strikethrough })
            SubDivider()
            SubTool(LucideIcons.Highlighter, stringResource(R.string.toolbar_free_highlight), false, {
                vm.runQuickTool(doc, QuickTool.FreeHighlight)
            })
            SubDivider()
            ColorDot(prefs.color(ctl.markup.styled), picker == Picker.Color) { toggle(Picker.Color) }
        }
        ViewerTool.Draw -> if (ctl.lassoSelectionMode) LassoSubToolbar(vm, doc) else SubToolbar(context = {
            val snapOn = stringResource(R.string.toolbar_snap_on)
            val snapOff = stringResource(R.string.toolbar_snap_off)
            when (ctl.drawMode) {
                DrawMode.Pen -> {
                    SubTool(LucideIcons.SlidersHorizontal, stringResource(R.string.draw_style), picker == Picker.Style, {
                        toggle(Picker.Style)
                    })
                    SubDivider()
                    SubTool(LucideIcons.Shapes, stringResource(R.string.toolbar_snap_to_shape), prefs.snapToShape, {
                        prefs.updateSnapToShape(!prefs.snapToShape)
                        vm.tell(if (prefs.snapToShape) snapOn else snapOff)
                    })
                }
                DrawMode.Shape -> {
                    SubTool(LucideIcons.SlidersHorizontal, stringResource(R.string.draw_style), picker == Picker.Style, {
                        toggle(Picker.Style)
                    })
                    SubDivider()
                    SubTool(LucideIcons.Shapes, stringResource(R.string.draw_shape_library), picker == Picker.ShapeLibrary, {
                        toggle(Picker.ShapeLibrary)
                    })
                    SubTool(LucideIcons.Check, stringResource(R.string.draw_shape_auto_select), prefs.autoSelectShapes, {
                        prefs.updateAutoSelectShapes(!prefs.autoSelectShapes)
                    })
                }
                DrawMode.Eraser -> {
                    SubTool(LucideIcons.SlidersHorizontal, stringResource(R.string.draw_eraser_settings), picker == Picker.EraserModes, {
                        toggle(Picker.EraserModes)
                    })
                }
                DrawMode.Highlighter -> Unit
            }
        }) {
            SubTool(LucideIcons.Lasso, stringResource(R.string.lasso_selection), false, {
                ctl.lassoSelectionMode = true
                ctl.picker = Picker.None
            })
            SubDivider()
            SubTool(LucideIcons.PenLine, stringResource(R.string.toolbar_draw_freeform), ctl.drawMode == DrawMode.Pen, {
                ctl.drawMode = DrawMode.Pen
                prefs.updateDrawMode(DrawMode.Pen)
                ctl.picker = Picker.None
            })
            SubTool(LucideIcons.BrushCleaning, stringResource(R.string.photo_erase), ctl.drawMode == DrawMode.Eraser, {
                ctl.drawMode = DrawMode.Eraser
                prefs.updateDrawMode(DrawMode.Eraser)
                ctl.picker = Picker.None
            })
            SubShapeTool(
                prefs.drawShape,
                stringResource(drawShapeLabel(prefs.drawShape)),
                ctl.drawMode == DrawMode.Shape,
                onClick = {
                    ctl.drawMode = DrawMode.Shape
                    prefs.updateDrawMode(DrawMode.Shape)
                    ctl.picker = Picker.None
                },
                onLongClick = {
                    ctl.drawMode = DrawMode.Shape
                    prefs.updateDrawMode(DrawMode.Shape)
                    toggle(Picker.ShapeLibrary)
                },
            )
        }
        ViewerTool.Measure -> SubToolbar {
            val m = ctl.measure
            SubTool(LucideIcons.Ruler, stringResource(R.string.measure_distance), ctl.measureMode == MeasureMode.Distance, { ctl.measureMode = MeasureMode.Distance })
            SubTool(LucideIcons.Perimeter, stringResource(R.string.measure_perimeter), ctl.measureMode == MeasureMode.Perimeter, { ctl.measureMode = MeasureMode.Perimeter })
            SubTool(LucideIcons.AreaShape, stringResource(R.string.measure_area), ctl.measureMode == MeasureMode.Area, { ctl.measureMode = MeasureMode.Area })
            SubTool(LucideIcons.Calibrate, stringResource(R.string.measure_scale), ctl.measureMode == MeasureMode.Scale, { ctl.measureMode = MeasureMode.Scale })
            SubDivider()
            // take back the last point, or add what has been drawn (a perimeter or an area)
            SubTool(LucideIcons.Undo2, stringResource(R.string.measure_undo_point), false, {
                if (m.points.isNotEmpty()) m.points.removeAt(m.points.lastIndex)
                if (m.points.isEmpty()) m.clear()
            }, enabled = m.points.isNotEmpty())
            SubTool(LucideIcons.Check, stringResource(R.string.measure_finish), false, { vm.finishMeasure(doc, ctl.measureMode, m) },
                enabled = (ctl.measureMode == MeasureMode.Perimeter && m.points.size >= 2) || (ctl.measureMode == MeasureMode.Area && m.points.size >= 3))
        }
        ViewerTool.Comment -> SubToolbar {
            SubTool(LucideIcons.MessageSquareText, stringResource(R.string.toolbar_text_comment), ctl.commentMode == CommentMode.Text, { ctl.commentMode = CommentMode.Text })
            SubTool(LucideIcons.MicAudioLines, stringResource(R.string.toolbar_voice_comment), ctl.commentMode == CommentMode.Voice, { ctl.commentMode = CommentMode.Voice })
        }
        ViewerTool.Text -> SubToolbar {
            SubTool(LucideIcons.Type, stringResource(R.string.toolbar_tool_text), true, {})
            SubDivider()
            SubProperty(LucideIcons.ALargeSmall, stringResource(R.string.toolbar_text_size), picker == Picker.TextSize, { toggle(Picker.TextSize) })
            ColorDot(prefs.color(StyledTool.FreeText), picker == Picker.Color) { toggle(Picker.Color) }
        }
        ViewerTool.FillSign -> FillSignToolbar(vm, doc)
        ViewerTool.Edit -> EditToolbar(vm, doc)
        ViewerTool.None -> Unit
    }
    }
}

@Composable
private fun LassoSubToolbar(vm: AppViewModel, doc: OpenDocument) {
    val scope = rememberCoroutineScope()
    val selected = resolvedLassoSelection(doc)
    val copyable = selected.count(::isLassoClipboardSupported)
    SubToolbar(context = {
        SubTool(LucideIcons.PaintBucket, stringResource(R.string.draw_shape_edit_style), false, {
            doc.controller.picker = Picker.SelectionStyle
        }, enabled = selected.any { !it.locked } && !doc.lasso.busy)
        SubTool(LucideIcons.RotateCcw, stringResource(R.string.draw_shape_rotate_left), false, {
            rotateLassoSelection(scope, vm, doc, -90f)
        }, enabled = isLassoRotatable(selected) && !doc.lasso.busy)
        SubTool(LucideIcons.RotateCw, stringResource(R.string.draw_shape_rotate_right), false, {
            rotateLassoSelection(scope, vm, doc, 90f)
        }, enabled = isLassoRotatable(selected) && !doc.lasso.busy)
        SubTool(LucideIcons.Copy, stringResource(android.R.string.copy), false, {
            if (copyLassoSelection(doc) > 0) vm.tell(text(R.string.lasso_copy_limited))
        }, enabled = copyable > 0 && !doc.lasso.busy)
        SubTool(LucideIcons.Scissors, stringResource(android.R.string.cut), false, {
            cutLassoSelection(scope, vm, doc)
        }, enabled = isLassoCuttable(doc, selected) && !doc.lasso.busy)
        SubTool(LucideIcons.ClipboardPaste, stringResource(android.R.string.paste), false, {
            pasteLassoClipboard(scope, vm, doc)
        }, enabled = doc.lasso.clipboard.isNotEmpty() && !doc.lasso.busy)
        SubTool(LucideIcons.Trash2, stringResource(R.string.common_delete), false, {
            deleteLassoSelection(scope, vm, doc)
        }, enabled = selected.isNotEmpty() && !doc.lasso.busy)
    }) {
        SubTool(LucideIcons.Lasso, stringResource(R.string.lasso_label), true, {
            doc.controller.lassoSelectionMode = false
        })
        SubDivider()
        Text(
            stringResource(
                when {
                    selected.isEmpty() -> R.string.lasso_select_hint
                    isLassoResizable(selected) -> R.string.lasso_resize_hint
                    else -> R.string.lasso_move_hint
                },
            ),
            Modifier.padding(horizontal = 8.dp),
            fontSize = 12.sp,
        )
    }
}

/**
 * The active tool's sheets (colour, thickness, text size; Fill & Sign's Sign panel), drawn over
 * the whole viewer rather than inside the bottom bar.
 */
@Composable
fun ToolSheets(vm: AppViewModel, doc: OpenDocument) {
    val ctl = doc.controller
    val styled = ctl.pickerStyle ?: when (ctl.tool) {
        ViewerTool.Markup -> ctl.markup.styled
        ViewerTool.Draw -> when (ctl.drawMode) {
            DrawMode.Pen -> StyledTool.Ink
            DrawMode.Highlighter -> StyledTool.InkHighlighter
            DrawMode.Eraser -> StyledTool.Ink
            DrawMode.Shape -> StyledTool.Ink
        }
        ViewerTool.Text -> StyledTool.FreeText
        else -> null
    }
    SheetHost(ctl.picker.takeIf { it != Picker.None && styled != null }) { p ->
        PropertyPicker(vm, doc, styled ?: StyledTool.Highlight, p, ctl.markup) { ctl.picker = Picker.None }
    }
    if (ctl.tool == ViewerTool.FillSign && ctl.signPanel) SignPanel(vm, doc) { ctl.signPanel = false }
}

/** The colour, thickness or text-size picker of a tool, as a sheet above its sub-toolbar. */
@Composable
fun PropertyPicker(vm: AppViewModel, doc: OpenDocument, tool: StyledTool, picker: Picker, markup: TextMarkup, onDismiss: () -> Unit) {
    val prefs = vm.toolPrefs
    val c = pdfColors
    // over the tool's bar, which stays in view with the picker's button shaded
    val toolbarHeight = if (doc.controller.tool == ViewerTool.Draw) DrawToolbarHeight else BottomBarHeight
    PdfSheet(onDismiss = onDismiss, modifier = Modifier.padding(bottom = toolbarHeight + 1.dp).navigationBarsPadding(), bottomBand = false) {
        when (picker) {
            Picker.Color -> {
                val title = stringResource(
                    when (tool) {
                        StyledTool.Highlight -> R.string.toolbar_color_highlight
                        StyledTool.Underline -> R.string.toolbar_color_underline
                        StyledTool.Strikethrough -> R.string.toolbar_color_strikethrough
                        StyledTool.Ink -> R.string.toolbar_color_drawing
                        StyledTool.InkHighlighter -> R.string.toolbar_color_highlight
                        StyledTool.ShapeFill -> R.string.draw_shape_fill
                        StyledTool.FreeText -> R.string.toolbar_color_text
                        StyledTool.Note -> R.string.toolbar_color_comment
                    },
                )
                Text(title, color = c.text, fontSize = 17.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, modifier = Modifier.padding(start = 20.dp, top = 3.dp, bottom = 18.dp))
                ColorPickerContent(
                    prefs.color(tool),
                    prefs.paletteColors,
                    onPick = { prefs.setColor(tool, it) },
                    onPaletteEdit = prefs::setPaletteColor,
                )
                if (tool != StyledTool.FreeText && tool != StyledTool.ShapeFill) {
                    Text(stringResource(R.string.toolbar_opacity), color = c.text, fontSize = 15.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, modifier = Modifier.padding(start = 78.dp, top = 20.dp, bottom = 8.dp))
                    OpacitySlider(prefs.color(tool), prefs.opacity(tool)) { prefs.setOpacity(tool, it) }
                }
                if (tool == StyledTool.ShapeFill) {
                    Text(
                        stringResource(R.string.draw_shape_fill_uses_stroke_opacity),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(start = 20.dp, top = 12.dp),
                    )
                }
                Spacer(Modifier.height(30.dp))
            }
            Picker.Width -> {
                Text(stringResource(R.string.toolbar_line_thickness), color = c.text, fontSize = 17.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, modifier = Modifier.padding(start = 20.dp, bottom = 12.dp))
                if (tool == StyledTool.InkHighlighter) {
                    InkWidthRow(prefs.color(tool), prefs.highlighterWidth, HighlighterWidths) { prefs.updateHighlighterWidth(it) }
                } else {
                    InkWidthRow(prefs.color(StyledTool.Ink), prefs.inkWidth) { prefs.updateInkWidth(it) }
                }
            }
            Picker.Style -> DrawStyleSheet(vm, doc)
            Picker.EraserModes -> EraserModeSheet(vm, doc)
            Picker.TextSize -> {
                Text(stringResource(R.string.toolbar_text_size), color = c.text, fontSize = 17.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, modifier = Modifier.padding(start = 20.dp, bottom = 4.dp))
                Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(stringResource(R.string.toolbar_text_size_pt, prefs.textSize.toInt()), color = c.text, fontSize = 15.sp, modifier = Modifier.width(56.dp))
                    com.chethan616.clearpdf.ui.glass.GlassSlider(
                        prefs.textSize,
                        { v -> prefs.updateTextSize((Math.round(v / 2f) * 2f).coerceIn(6f, 22f)) },
                        modifier = Modifier.weight(1f), range = 6f..22f,
                    )
                }
                Spacer(Modifier.height(8.dp))
            }
            Picker.ShapeLibrary -> ShapeLibraryPicker(vm, doc, onDismiss)
            Picker.SelectionStyle -> SelectionStylePicker(vm, doc)
            Picker.None -> Unit
        }
    }
}

@Composable
private fun DrawStyleSheet(vm: AppViewModel, doc: OpenDocument) {
    val prefs = vm.toolPrefs
    val colors = pdfColors
    val shapeMode = doc.controller.drawMode == DrawMode.Shape
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(bottom = 20.dp),
    ) {
        Text(
            stringResource(R.string.draw_style),
            color = colors.text,
            fontSize = 17.sp,
            fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
            modifier = Modifier.padding(start = 20.dp, top = 3.dp, bottom = 12.dp),
        )
        Text(
            stringResource(R.string.toolbar_color_drawing),
            color = colors.text,
            fontSize = 15.sp,
            modifier = Modifier.padding(start = 20.dp, bottom = 8.dp),
        )
        ColorPickerContent(
            prefs.color(StyledTool.Ink),
            prefs.paletteColors,
            onPick = { prefs.setColor(StyledTool.Ink, it) },
            onPaletteEdit = prefs::setPaletteColor,
        )
        Text(
            stringResource(R.string.toolbar_opacity),
            color = colors.text,
            fontSize = 15.sp,
            modifier = Modifier.padding(start = 20.dp, top = 14.dp, bottom = 4.dp),
        )
        OpacitySlider(prefs.color(StyledTool.Ink), prefs.opacity(StyledTool.Ink)) {
            prefs.setOpacity(StyledTool.Ink, it)
        }
        Text(
            stringResource(R.string.toolbar_line_thickness),
            color = colors.text,
            fontSize = 15.sp,
            modifier = Modifier.padding(start = 20.dp, top = 18.dp, bottom = 4.dp),
        )
        InkWidthRow(prefs.color(StyledTool.Ink), prefs.inkWidth) { prefs.updateInkWidth(it) }
        if (shapeMode) {
            Text(
                stringResource(R.string.draw_shape_fill),
                color = colors.text,
                fontSize = 15.sp,
                modifier = Modifier.padding(start = 20.dp, top = 18.dp, bottom = 8.dp),
            )
            Text(
                stringResource(if (prefs.shapeFillEnabled) R.string.draw_shape_no_fill else R.string.draw_shape_fill),
                color = colors.accent,
                modifier = Modifier
                    .padding(start = 20.dp, bottom = 8.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.accent.copy(alpha = .12f))
                    .clickable { prefs.updateShapeFillEnabled(!prefs.shapeFillEnabled) }
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            )
            if (prefs.shapeFillEnabled) {
                ColorPickerContent(
                    prefs.color(StyledTool.ShapeFill),
                    prefs.paletteColors,
                    onPick = { prefs.setColor(StyledTool.ShapeFill, it) },
                    onPaletteEdit = prefs::setPaletteColor,
                )
            }
        }
    }
}

@Composable
private fun EraserModeSheet(vm: AppViewModel, doc: OpenDocument) {
    val prefs = vm.toolPrefs
    val colors = pdfColors
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(bottom = 20.dp),
    ) {
        Text(
            stringResource(R.string.draw_eraser_settings),
            color = colors.text,
            fontSize = 17.sp,
            fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
            modifier = Modifier.padding(start = 20.dp, top = 3.dp, bottom = 12.dp),
        )
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf(
                DrawEraserMode.Stroke to (LucideIcons.BrushCleaning to R.string.draw_eraser_stroke),
                DrawEraserMode.Object to (LucideIcons.Trash2 to R.string.draw_eraser_object),
                DrawEraserMode.Area to (LucideIcons.Crop to R.string.draw_eraser_area),
            ).forEach { (mode, item) ->
                val (icon, label) = item
                val selected = prefs.eraserMode == mode
                Column(
                    Modifier.weight(1f)
                        .clip(RoundedCornerShape(14.dp))
                        .background(if (selected) colors.accent.copy(alpha = .14f) else colors.surface)
                        .clickable { prefs.updateEraserMode(mode) }
                        .padding(vertical = 12.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        icon,
                        null,
                        tint = if (selected) colors.accent else colors.text,
                        modifier = Modifier.size(24.dp),
                    )
                    Text(
                        stringResource(label),
                        color = if (selected) colors.accent else colors.text,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
            }
        }
        Text(
            stringResource(R.string.toolbar_eraser_size),
            color = colors.text,
            fontSize = 15.sp,
            modifier = Modifier.padding(start = 20.dp, top = 18.dp, bottom = 8.dp),
        )
        Text(
            stringResource(R.string.toolbar_eraser_radius_pt, prefs.eraserRadius.toInt()),
            color = colors.textSecondary,
            fontSize = 14.sp,
            modifier = Modifier.padding(start = 20.dp, bottom = 8.dp),
        )
        com.chethan616.clearpdf.ui.glass.GlassSlider(
            prefs.eraserRadius,
            { prefs.updateEraserRadius(it.roundToInt().toFloat()) },
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp),
            range = 2f..24f,
        )
        Box(Modifier.fillMaxWidth().padding(vertical = 14.dp), contentAlignment = Alignment.Center) {
            Box(
                Modifier.size((prefs.eraserRadius * 2f).dp.coerceIn(8.dp, 48.dp))
                    .background(Color(0x22FFFFFF), CircleShape)
                    .border(1.5.dp, Color(0xFFE52237), CircleShape),
            )
        }
    }
}

@Composable
private fun ShapeLibraryPicker(vm: AppViewModel, doc: OpenDocument, onDismiss: () -> Unit) {
    val prefs = vm.toolPrefs
    val colors = pdfColors
    var section by remember {
        mutableStateOf(
            when (drawShapeCategory(prefs.drawShape)) {
                DrawShapeCategory.Basic -> ShapeLibrarySection.Basic
                DrawShapeCategory.Arrows -> ShapeLibrarySection.Arrows
                DrawShapeCategory.Flowchart -> ShapeLibrarySection.Flowchart
                DrawShapeCategory.Callouts -> ShapeLibrarySection.Callouts
                DrawShapeCategory.Math -> ShapeLibrarySection.Math
            },
        )
    }
    Column(Modifier.fillMaxWidth()) {
        Text(
            stringResource(R.string.draw_shape_library),
            color = colors.text,
            fontSize = 17.sp,
            fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
            modifier = Modifier.padding(start = 20.dp, bottom = 12.dp),
        )
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            ShapeLibrarySection.entries.forEach { item ->
                val selected = section == item
                val categoryIcon = when (item) {
                    ShapeLibrarySection.Recent -> LucideIcons.Clock
                    ShapeLibrarySection.Favorites -> LucideIcons.Star
                    ShapeLibrarySection.Basic -> LucideIcons.Shapes
                    ShapeLibrarySection.Arrows -> LucideIcons.ArrowUpRight
                    ShapeLibrarySection.Flowchart -> LucideIcons.Network
                    ShapeLibrarySection.Callouts -> LucideIcons.MessageSquareText
                    ShapeLibrarySection.Math -> LucideIcons.Circle
                }
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(18.dp))
                        .background(if (selected) colors.accent.copy(alpha = .12f) else colors.surface)
                        .clickable { section = item }
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        categoryIcon,
                        null,
                        tint = if (selected) colors.accent else colors.textSecondary,
                        modifier = Modifier.size(16.dp),
                    )
                    Text(
                        stringResource(shapeLibrarySectionLabel(item)),
                        color = if (selected) colors.accent else colors.textSecondary,
                        fontSize = 13.sp,
                    )
                }
            }
        }
        val shapes = shapeLibraryShapes(section, prefs)
        if (shapes.isEmpty()) {
            Text(
                stringResource(
                    if (section == ShapeLibrarySection.Recent) R.string.draw_shape_empty_recent else R.string.draw_shape_empty_favorites,
                ),
                color = colors.textSecondary,
                fontSize = 13.sp,
                modifier = Modifier.padding(start = 20.dp, top = 16.dp, bottom = 24.dp),
            )
        } else {
            Column(
                Modifier.fillMaxWidth().heightIn(max = 420.dp).verticalScroll(rememberScrollState())
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            ) {
                shapes.chunked(4).forEach { rowShapes ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    rowShapes.forEach { shape ->
                        val selected = prefs.drawShape == shape
                        Column(
                            Modifier.weight(1f)
                                .clip(RoundedCornerShape(12.dp))
                                .background(if (selected) colors.accent.copy(alpha = .12f) else colors.surface)
                                .clickable {
                                    prefs.updateDrawShape(shape)
                                    onDismiss()
                                }
                                .padding(vertical = 8.dp, horizontal = 4.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Box(Modifier.size(44.dp)) {
                                Canvas(Modifier.fillMaxSize()) {
                                    val start = Offset(size.width * .15f, size.height * .15f)
                                    val end = Offset(size.width * .85f, size.height * .85f)
                                    val ink = prefs.color(StyledTool.Ink)
                                    val fill = prefs.color(StyledTool.ShapeFill)
                                    val paths = drawShapePaths(shape, start, end)
                                    for (points in paths) {
                                        if (points.size < 2) continue
                                        val path = Path()
                                        points.forEachIndexed { index, point ->
                                            if (index == 0) path.moveTo(point.x, point.y) else path.lineTo(point.x, point.y)
                                        }
                                        if (prefs.shapeFillEnabled && paths.size == 1 && points.first() == points.last()) {
                                            drawPath(path, fill.copy(alpha = .22f))
                                        }
                                        drawPath(path, ink, style = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
                                    }
                                }
                                if (selected) {
                                    Icon(
                                        LucideIcons.Check,
                                        null,
                                        tint = colors.accent,
                                        modifier = Modifier.align(Alignment.TopEnd).size(14.dp),
                                    )
                                }
                                Icon(
                                    if (shape in prefs.favoriteShapes) LucideIcons.Star else LucideIcons.StarOutline,
                                    null,
                                    tint = if (shape in prefs.favoriteShapes) colors.accent else colors.textSecondary,
                                    modifier = Modifier
                                        .align(Alignment.BottomEnd)
                                        .size(16.dp)
                                        .clickable { prefs.toggleFavoriteShape(shape) },
                                )
                            }
                            Text(
                                stringResource(drawShapeLabel(shape)),
                                color = colors.text,
                                fontSize = 11.sp,
                                maxLines = 1,
                            )
                        }
                    }
                    repeat(4 - rowShapes.size) { Spacer(Modifier.weight(1f)) }
                }
                }
            }
        }
    }
}

@Composable
private fun SelectionStylePicker(vm: AppViewModel, doc: OpenDocument) {
    val colors = pdfColors
    val selected = resolvedLassoSelection(doc).filterNot { it.locked }
    val first = selected.firstOrNull()
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(bottom = 20.dp),
    ) {
        Text(
            stringResource(R.string.draw_shape_edit_style),
            color = colors.text,
            fontSize = 17.sp,
            fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
            modifier = Modifier.padding(start = 20.dp, top = 3.dp, bottom = 12.dp),
        )
        if (first == null) {
            Text(stringResource(R.string.lasso_select_hint), color = colors.textSecondary, modifier = Modifier.padding(horizontal = 20.dp))
            return@Column
        }
        Text(
            stringResource(R.string.draw_shape_selected_count, selected.size),
            color = colors.textSecondary,
            fontSize = 13.sp,
            modifier = Modifier.padding(start = 20.dp, bottom = 8.dp),
        )
        Text(stringResource(R.string.toolbar_color_drawing), color = colors.text, fontSize = 15.sp, modifier = Modifier.padding(start = 20.dp, top = 8.dp, bottom = 8.dp))
        val shownColor = first.color?.let { Color(0xFF000000 or it.toLong()) } ?: Color.Black
        ColorPickerContent(
            shownColor,
            vm.toolPrefs.paletteColors,
            onPick = { color ->
            vm.styleAnnotations(doc, selected, mapOf("color" to color.hex()))
            },
            onPaletteEdit = vm.toolPrefs::setPaletteColor,
        )
        Text(stringResource(R.string.toolbar_opacity), color = colors.text, fontSize = 15.sp, modifier = Modifier.padding(start = 20.dp, top = 14.dp, bottom = 4.dp))
        OpacitySlider(shownColor, first.opacity) { opacity ->
            vm.styleAnnotations(doc, selected, mapOf("opacity" to opacity.toDouble()))
        }
        if (selected.all { it.width != null }) {
            Text(stringResource(R.string.toolbar_line_thickness), color = colors.text, fontSize = 15.sp, modifier = Modifier.padding(start = 20.dp, top = 18.dp, bottom = 4.dp))
            InkWidthRow(
                shownColor,
                first.width,
            ) { width -> vm.styleAnnotations(doc, selected, mapOf("width" to width.toDouble())) }
        }
        if (selected.all { it.subtype in setOf("Square", "Circle", "Polygon", "FreeText") }) {
            Text(stringResource(R.string.draw_shape_fill), color = colors.text, fontSize = 15.sp, modifier = Modifier.padding(start = 20.dp, top = 8.dp, bottom = 8.dp))
            ColorPickerContent(
                vm.toolPrefs.color(StyledTool.ShapeFill),
                vm.toolPrefs.paletteColors,
                onPick = { fill -> vm.styleAnnotations(doc, selected, mapOf("fill" to fill.hex())) },
                onPaletteEdit = vm.toolPrefs::setPaletteColor,
            )
            Text(
                stringResource(R.string.draw_shape_no_fill),
                color = colors.accent,
                modifier = Modifier.padding(start = 20.dp, top = 8.dp).clickable {
                    vm.styleAnnotations(doc, selected, mapOf("fill" to "none"))
                },
            )
        }
    }
}

private enum class ShapeLibrarySection {
    Recent,
    Favorites,
    Basic,
    Arrows,
    Flowchart,
    Callouts,
    Math,
}

private fun shapeLibrarySectionLabel(section: ShapeLibrarySection): Int = when (section) {
    ShapeLibrarySection.Recent -> R.string.draw_shape_recent
    ShapeLibrarySection.Favorites -> R.string.draw_shape_favorites
    ShapeLibrarySection.Basic -> R.string.draw_shape_category_basic
    ShapeLibrarySection.Arrows -> R.string.draw_shape_category_arrows
    ShapeLibrarySection.Flowchart -> R.string.draw_shape_category_flowchart
    ShapeLibrarySection.Callouts -> R.string.draw_shape_category_callouts
    ShapeLibrarySection.Math -> R.string.draw_shape_category_math
}

private fun shapeLibraryShapes(section: ShapeLibrarySection, prefs: ToolPrefs): List<DrawShape> = when (section) {
    ShapeLibrarySection.Recent -> prefs.recentShapes
    ShapeLibrarySection.Favorites -> prefs.favoriteShapes.toList()
    ShapeLibrarySection.Basic -> drawShapes(DrawShapeCategory.Basic)
    ShapeLibrarySection.Arrows -> drawShapes(DrawShapeCategory.Arrows)
    ShapeLibrarySection.Flowchart -> drawShapes(DrawShapeCategory.Flowchart)
    ShapeLibrarySection.Callouts -> drawShapes(DrawShapeCategory.Callouts)
    ShapeLibrarySection.Math -> drawShapes(DrawShapeCategory.Math)
}

private fun drawShapeLabel(shape: DrawShape): Int = when (shape) {
    DrawShape.Line -> R.string.draw_shape_line
    DrawShape.Arrow -> R.string.draw_shape_arrow
    DrawShape.DoubleArrow -> R.string.draw_shape_double_arrow
    DrawShape.Rectangle -> R.string.draw_shape_rectangle
    DrawShape.RoundedRectangle -> R.string.draw_shape_rounded_rectangle
    DrawShape.Square -> R.string.draw_shape_square
    DrawShape.Circle -> R.string.draw_shape_circle
    DrawShape.Ellipse -> R.string.draw_shape_ellipse
    DrawShape.Triangle -> R.string.draw_shape_triangle
    DrawShape.RightTriangle -> R.string.draw_shape_right_triangle
    DrawShape.Diamond -> R.string.draw_shape_diamond
    DrawShape.Pentagon, DrawShape.Polygon -> R.string.draw_shape_polygon
    DrawShape.Hexagon -> R.string.draw_shape_hexagon
    DrawShape.Octagon -> R.string.draw_shape_octagon
    DrawShape.Star -> R.string.draw_shape_star
    DrawShape.LeftArrow -> R.string.draw_shape_left_arrow
    DrawShape.RightArrow -> R.string.draw_shape_right_arrow
    DrawShape.UpArrow -> R.string.draw_shape_up_arrow
    DrawShape.DownArrow -> R.string.draw_shape_down_arrow
    DrawShape.Chevron -> R.string.draw_shape_chevron
    DrawShape.Process -> R.string.draw_shape_process
    DrawShape.Decision -> R.string.draw_shape_decision
    DrawShape.Terminator -> R.string.draw_shape_terminator
    DrawShape.Document -> R.string.draw_shape_document
    DrawShape.InputOutput -> R.string.draw_shape_input_output
    DrawShape.Database -> R.string.draw_shape_database
    DrawShape.SpeechBubble -> R.string.draw_shape_speech_bubble
    DrawShape.Callout -> R.string.draw_shape_callout
    DrawShape.Plus -> R.string.draw_shape_plus
    DrawShape.Minus -> R.string.draw_shape_minus
    DrawShape.Multiply -> R.string.draw_shape_multiply
    DrawShape.Divide -> R.string.draw_shape_divide
    DrawShape.Equals -> R.string.draw_shape_equals
}

/** The seven line widths as bars of growing thickness, the chosen one framed. */
@Composable
fun InkWidthRow(color: Color, selected: Float?, widths: List<Float> = InkWidths, onPick: (Float) -> Unit) {
    val c = pdfColors
    Row(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalArrangement = Arrangement.Center) {
        widths.forEachIndexed { i, w ->
            val description = stringResource(R.string.toolbar_stroke_width, i + 1)
            Box(
                Modifier.size(48.dp)
                    .then(if (selected == w) Modifier.border(1.5.dp, c.accent, RoundedCornerShape(4.dp)) else Modifier)
                    .clickable(role = Role.RadioButton) { onPick(w) }
                    .semantics { contentDescription = description },
                contentAlignment = Alignment.Center,
            ) {
                Box(Modifier.width(28.dp).height((1 + i * 1.2f).dp).background(color))
            }
        }
    }
}

/** The 18 colour swatches: 32 dp rounded squares 18 dp apart, the chosen one ringed and checked. */
@Composable
fun ColorGrid(
    selected: Color,
    palette: List<Color> = CommentPalette.map { it.first },
    onPick: (Color) -> Unit,
    onPaletteEdit: ((Int, Color) -> Unit)? = null,
) {
    ColorPickerContent(selected, palette, onPick, onPaletteEdit)
}

@Composable
private fun ColorPickerContent(
    selected: Color,
    palette: List<Color>,
    onPick: (Color) -> Unit,
    onPaletteEdit: ((Int, Color) -> Unit)?,
) {
    val c = pdfColors
    val hsv = remember(selected) {
        FloatArray(3).also { AndroidColor.colorToHSV(selected.toArgbInt(), it) }
    }
    var hue by remember(selected) { mutableStateOf(hsv[0]) }
    var saturation by remember(selected) { mutableStateOf(hsv[1]) }
    var value by remember(selected) { mutableStateOf(hsv[2]) }
    var editingPalette by remember { mutableStateOf(false) }
    val draft = Color.hsv(hue, saturation, value)
    fun update(h: Float = hue, s: Float = saturation, v: Float = value) {
        hue = h
        saturation = s
        value = v
        onPick(Color.hsv(h, s, v))
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
        Row(
            Modifier.fillMaxWidth().padding(bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                Modifier.size(54.dp).clip(RoundedCornerShape(14.dp)).background(draft)
                    .border(1.dp, c.divider, RoundedCornerShape(14.dp)),
            )
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ColorSliderRow(stringResource(R.string.color_hue), hue, 0f..360f) { update(h = it) }
                ColorSliderRow(stringResource(R.string.color_saturation), saturation, 0f..1f) { update(s = it) }
                ColorSliderRow(stringResource(R.string.color_value), value, 0f..1f) { update(v = it) }
            }
        }
        Row(
            Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(R.string.color_palette),
                color = c.text,
                fontSize = 15.sp,
                fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            if (onPaletteEdit != null) {
                Text(
                    stringResource(if (editingPalette) R.string.color_palette_done else R.string.color_palette_edit),
                    color = c.accent,
                    fontSize = 13.sp,
                    modifier = Modifier
                        .clip(RoundedCornerShape(12.dp))
                        .background(c.accent.copy(alpha = .12f))
                        .clickable { editingPalette = !editingPalette }
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                )
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            palette.chunked(6).forEachIndexed { rowIndex, row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    row.forEachIndexed { columnIndex, color ->
                    val index = rowIndex * 6 + columnIndex
                    val label = stringResource(CommentPalette.getOrNull(index)?.second ?: R.string.viewer_colour)
                    val isSel = color.toArgbInt() == selected.toArgbInt()
                    // only a swatch the colour of the sheet itself needs an outline to be seen
                    val outlined = kotlin.math.abs(color.luminance() - c.surface.luminance()) < 0.08f
                    Box(
                        Modifier.size(32.dp)
                            .drawBehind {
                                if (isSel) {
                                    val w = 2.dp.toPx()
                                    val out = 4.dp.toPx()
                                    drawRoundRect(
                                        c.toolAccent, topLeft = Offset(-out + w / 2, -out + w / 2), size = Size(size.width + 2 * out - w, size.height + 2 * out - w),
                                        cornerRadius = androidx.compose.ui.geometry.CornerRadius(6.dp.toPx()), style = androidx.compose.ui.graphics.drawscope.Stroke(w),
                                    )
                                }
                            }
                            .clip(RoundedCornerShape(3.dp))
                            .background(color)
                            .then(if (outlined) Modifier.border(1.dp, c.divider, RoundedCornerShape(3.dp)) else Modifier)
                            .clickable(role = Role.RadioButton) {
                                if (editingPalette) onPaletteEdit?.invoke(index, draft) else onPick(color)
                            }
                            .semantics { contentDescription = label },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (isSel && !editingPalette) Icon(LucideIcons.Check, null, tint = if (color.luminance() > 0.5f) Color.Black else Color.White, modifier = Modifier.size(20.dp))
                        if (editingPalette) Icon(LucideIcons.Pencil, null, tint = if (color.luminance() > 0.5f) Color.Black else Color.White, modifier = Modifier.size(16.dp))
                    }
                    }
                }
            }
        }
    }
}

@Composable
private fun ColorSliderRow(label: String, value: Float, range: ClosedFloatingPointRange<Float>, onChange: (Float) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = pdfColors.textSecondary, fontSize = 11.sp, modifier = Modifier.width(68.dp))
        com.chethan616.clearpdf.ui.glass.GlassSlider(
            value,
            onChange,
            modifier = Modifier.weight(1f),
            range = range,
        )
    }
}

/**
 * Opacity from 25 % to 100 %: a 35 dp checkered track (12 dp squares) washed with the tool's colour,
 * and a round thumb in that colour, as the reference draws it. Tap or drag along it.
 */
@Composable
fun OpacitySlider(color: Color, value: Float, onChange: (Float) -> Unit) {
    val min = 0.25f
    val sheet = pdfColors.surface
    val description = stringResource(R.string.toolbar_opacity_percent, (value * 100).toInt())
    Box(
        Modifier.fillMaxWidth().padding(horizontal = 78.dp).height(35.dp)
            .pointerInput(Unit) {
                fun at(x: Float) = onChange((min + (x / size.width).coerceIn(0f, 1f) * (1f - min)))
                detectTapGestures { at(it.x) }
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures { change, _ -> onChange((min + (change.position.x / size.width).coerceIn(0f, 1f) * (1f - min))) }
            }
            .semantics { contentDescription = description },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val sq = 12.dp.toPx()
            clipPath(androidx.compose.ui.graphics.Path().apply {
                addRoundRect(androidx.compose.ui.geometry.RoundRect(0f, 0f, size.width, size.height, androidx.compose.ui.geometry.CornerRadius(4.dp.toPx())))
            }) {
                var y = 0f
                var r = 0
                while (y < size.height) {
                    var x = 0f
                    var col = 0
                    while (x < size.width) {
                        drawRect(if ((col + r) % 2 == 0) Color(0xFF8A8A8A) else Color(0xFFE6E6E6), Offset(x, y), Size(sq, sq))
                        x += sq
                        col++
                    }
                    y += sq
                    r++
                }
                drawRect(androidx.compose.ui.graphics.Brush.horizontalGradient(listOf(color.copy(alpha = min), color)), size = size)
            }
            val cx = (value - min) / (1f - min) * size.width
            val radius = 10.5.dp.toPx()
            // a thin white ring, a gap in the sheet's colour, then the colour itself
            drawCircle(Color.White, radius, Offset(cx, size.height / 2))
            drawCircle(sheet, radius - 1.dp.toPx(), Offset(cx, size.height / 2))
            drawCircle(color.copy(alpha = 1f), radius - 3.dp.toPx(), Offset(cx, size.height / 2))
        }
    }
}

private fun Color.luminance(): Float = 0.2126f * red + 0.7152f * green + 0.0722f * blue
