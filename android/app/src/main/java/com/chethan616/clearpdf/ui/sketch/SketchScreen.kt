package com.chethan616.clearpdf.ui.sketch

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.ui.AppViewModel
import com.chethan616.clearpdf.ui.pdfColors
import com.chethan616.clearpdf.ui.safeTopPadding
import com.chethan616.clearpdf.ui.glass.AuroraScreen
import com.chethan616.clearpdf.ui.glass.GlassCircle
import com.chethan616.clearpdf.ui.glass.GlassIcon
import com.chethan616.clearpdf.ui.glass.GlassPill
import com.chethan616.clearpdf.ui.glass.GlassTextAction
import com.chethan616.clearpdf.ui.theme.Candy
import com.chethan616.clearpdf.ui.theme.ClearType
import com.chethan616.clearpdf.ui.LucideIcons
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException
import org.json.JSONException
import kotlin.math.hypot
import kotlin.math.roundToInt

private enum class SketchTool { Pen, Eraser, Select }

@Composable
fun SketchScreen(vm: AppViewModel, onClose: () -> Unit) {
    val context = LocalContext.current
    val store = remember(context) { SketchStore(context) }
    val scope = rememberCoroutineScope()
    var documents by remember { mutableStateOf(emptyList<SketchDocument>()) }
    var document by remember { mutableStateOf<SketchDocument?>(null) }
    var loading by remember { mutableStateOf(false) }
    var returning by remember { mutableStateOf(false) }

    LaunchedEffect(store) {
        loading = true
        try {
            val listing = withContext(Dispatchers.IO) { store.list() }
            documents = listing.documents
            if (listing.unreadableFiles > 0) vm.tell(context.getString(R.string.sketch_unreadable_files))
            if (listing.documents.isEmpty()) {
                document = withContext(Dispatchers.IO) { store.create() }
            }
        } catch (_: IOException) {
            vm.tell(context.getString(R.string.sketch_create_failed))
        } finally {
            loading = false
        }
    }
    var saveFailureShown by remember(store) { mutableStateOf(false) }
    LaunchedEffect(document?.id, document) {
        val current = document ?: return@LaunchedEffect
        try {
            delay(250)
            withContext(Dispatchers.IO) { store.save(current) }
            saveFailureShown = false
        } catch (_: IOException) {
            if (!saveFailureShown) vm.tell(context.getString(R.string.sketch_storage_failed))
            saveFailureShown = true
        } catch (_: JSONException) {
            if (!saveFailureShown) vm.tell(context.getString(R.string.sketch_save_failed))
            saveFailureShown = true
        }
    }
    fun saveAndReturn() {
        val current = document
        if (current == null) onClose()
        else if (!returning) {
            returning = true
            scope.launch {
                try {
                    withContext(Dispatchers.IO) { store.save(current) }
                    document = null
                    documents = withContext(Dispatchers.IO) { store.list().documents }
                } catch (_: IOException) {
                    vm.tell(context.getString(R.string.sketch_storage_failed))
                } catch (_: JSONException) {
                    vm.tell(context.getString(R.string.sketch_save_failed))
                } finally {
                    returning = false
                }
            }
        }
    }
    BackHandler { saveAndReturn() }

    AuroraScreen {
        val colors = pdfColors
        Column(
            Modifier.fillMaxSize().safeTopPadding().windowInsetsPadding(WindowInsets.navigationBars).padding(horizontal = 16.dp),
        ) {
            Row(
                Modifier.fillMaxWidth().height(64.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f).padding(end = 12.dp)) {
                    Text(
                        document?.name ?: stringResource(R.string.sketch_title),
                        style = ClearType.Title,
                        color = colors.text,
                        maxLines = 1,
                    )
                    if (document == null) {
                        Text(
                            stringResource(R.string.sketch_auto_save),
                            style = ClearType.Caption,
                            color = colors.textSecondary,
                            maxLines = 1,
                        )
                    }
                }
                if (document != null) {
                    GlassTextAction(
                        label = stringResource(R.string.common_done),
                        onClick = ::saveAndReturn,
                        enabled = !returning,
                        primary = true,
                    )
                } else {
                    GlassCircle(onClick = onClose, label = stringResource(R.string.sketch_close)) {
                        GlassIcon(LucideIcons.X, null, Modifier.size(18.dp))
                    }
                }
            }
            if (document == null) {
                Column(Modifier.fillMaxSize().padding(top = 12.dp)) {
                    GlassTextAction(
                        label = stringResource(R.string.sketch_new),
                        onClick = {
                            loading = true
                            scope.launch {
                                try {
                                    val created = withContext(Dispatchers.IO) { store.create() }
                                    document = created
                                    documents = withContext(Dispatchers.IO) { store.list().documents }
                                } catch (_: IOException) {
                                    vm.tell(context.getString(R.string.sketch_create_failed))
                                } finally {
                                    loading = false
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                        enabled = !loading,
                        primary = true,
                    )
                    if (documents.isEmpty()) {
                        Text(
                            stringResource(R.string.sketch_empty),
                            style = ClearType.Body,
                            color = colors.textSecondary,
                            modifier = Modifier.padding(top = 18.dp),
                        )
                    } else {
                        Text(
                            stringResource(R.string.sketch_title),
                            style = ClearType.Label,
                            color = colors.textTertiary,
                            modifier = Modifier.padding(start = 4.dp, top = 22.dp, bottom = 10.dp),
                        )
                        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            items(documents, key = { it.id }) { item ->
                                Row(
                                    Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp))
                                        .background(colors.surfaceRaised)
                                        .border(1.dp, colors.divider.copy(alpha = 0.5f), RoundedCornerShape(20.dp))
                                        .clickable {
                                            scope.launch {
                                                try {
                                                    document = withContext(Dispatchers.IO) { store.load(item.id) }
                                                } catch (_: IOException) {
                                                    vm.tell(context.getString(R.string.sketch_open_failed))
                                                } catch (_: JSONException) {
                                                    vm.tell(context.getString(R.string.sketch_damaged))
                                                }
                                            }
                                        }
                                        .padding(horizontal = 18.dp, vertical = 16.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(item.name, style = ClearType.BodyStrong, color = colors.text, maxLines = 1)
                                        Text(
                                            stringResource(R.string.sketch_strokes_count, item.strokes.size),
                                            style = ClearType.Caption,
                                            color = colors.textSecondary,
                                        )
                                    }
                                    Text(stringResource(R.string.common_open), style = ClearType.BodyStrong, color = Candy.Sky)
                                }
                            }
                        }
                    }
                }
            } else {
                SketchEditor(
                    document = document!!,
                    store = store,
                    onChange = { document = it.copy(updatedAt = System.currentTimeMillis()) },
                    vm = vm,
                    enabled = !returning,
                )
            }
        }
    }
}

@Composable
private fun SketchEditor(
    document: SketchDocument,
    store: SketchStore,
    onChange: (SketchDocument) -> Unit,
    vm: AppViewModel,
    enabled: Boolean,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var tool by remember(document.id) { mutableStateOf(SketchTool.Pen) }
    var color by remember(document.id) { mutableStateOf(0xff202124.toInt()) }
    var strokeWidth by remember(document.id) { mutableStateOf(4f) }
    var viewport by remember(document.id) { mutableStateOf(SketchViewport(0f, 0f, 1f)) }
    var selection by remember(document.id) { mutableStateOf<SketchRect?>(null) }
    var selectionPreview by remember(document.id) { mutableStateOf<SketchRect?>(null) }
    var transient by remember(document.id) { mutableStateOf<List<SketchPoint>>(emptyList()) }
    val undoStack = remember(document.id) { androidx.compose.runtime.mutableStateListOf<SketchDocument>() }
    val redoStack = remember(document.id) { androidx.compose.runtime.mutableStateListOf<SketchDocument>() }
    val latestDocument by rememberUpdatedState(document)
    val latestTool by rememberUpdatedState(tool)
    val latestViewport by rememberUpdatedState(viewport)
    val latestColor by rememberUpdatedState(color)
    val latestStrokeWidth by rememberUpdatedState(strokeWidth)
    val latestOnChange by rememberUpdatedState(onChange)

    fun commitEdit(updated: SketchDocument) {
        val current = latestDocument
        if (updated == current) return
        undoStack.add(current)
        if (undoStack.size > 30) undoStack.removeAt(0)
        redoStack.clear()
        latestOnChange(updated)
    }

    fun undo() {
        if (undoStack.isEmpty()) return
        redoStack.add(latestDocument)
        latestOnChange(undoStack.removeAt(undoStack.lastIndex))
    }

    fun redo() {
        if (redoStack.isEmpty()) return
        undoStack.add(latestDocument)
        latestOnChange(redoStack.removeAt(redoStack.lastIndex))
    }

    val colors = pdfColors
    Column(Modifier.fillMaxSize().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SketchToolPill(stringResource(R.string.sketch_tool_pen), tool == SketchTool.Pen, enabled) { tool = SketchTool.Pen }
            SketchToolPill(stringResource(R.string.photo_erase), tool == SketchTool.Eraser, enabled) { tool = SketchTool.Eraser }
            SketchToolPill(stringResource(R.string.sketch_tool_select), tool == SketchTool.Select, enabled) { tool = SketchTool.Select }
            Spacer(Modifier.width(2.dp))
            GlassCircle(
                onClick = { if (enabled && undoStack.isNotEmpty()) undo() },
                label = stringResource(R.string.common_undo),
                ink = if (undoStack.isNotEmpty() && enabled) colors.icon else colors.textTertiary,
            ) { GlassIcon(LucideIcons.Undo2, null, Modifier.size(19.dp)) }
            GlassCircle(
                onClick = { if (enabled && redoStack.isNotEmpty()) redo() },
                label = stringResource(R.string.common_redo),
                ink = if (redoStack.isNotEmpty() && enabled) colors.icon else colors.textTertiary,
            ) { GlassIcon(LucideIcons.Redo2, null, Modifier.size(19.dp)) }
        }
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(stringResource(R.string.sketch_brush_size), style = ClearType.Label, color = colors.textSecondary)
            Slider(
                value = strokeWidth,
                onValueChange = { strokeWidth = it },
                valueRange = 1f..16f,
                enabled = enabled,
                modifier = Modifier.weight(1f),
            )
            Text("${strokeWidth.roundToInt()} px", style = ClearType.Caption, color = colors.textSecondary)
        }
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(stringResource(R.string.fill_colour), style = ClearType.Label, color = colors.textSecondary)
            listOf(0xff202124.toInt(), 0xff1463d9.toInt(), 0xffdf4437.toInt(), 0xff14804a.toInt())
                .forEach { swatch ->
                    Box(
                        Modifier.size(34.dp).clip(CircleShape)
                            .background(Color(swatch))
                            .border(
                                width = if (color == swatch) 2.dp else 1.dp,
                                color = if (color == swatch) Candy.Sky else colors.divider,
                                shape = CircleShape,
                            )
                            .clickable(enabled = enabled) { color = swatch },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (color == swatch) {
                            Box(Modifier.size(8.dp).clip(CircleShape).background(Color.White))
                        }
                    }
                }
        }
        Text(
            stringResource(
                when (tool) {
                    SketchTool.Pen -> R.string.sketch_help_pen
                    SketchTool.Eraser -> R.string.sketch_help_eraser
                    SketchTool.Select -> R.string.sketch_help_select
                },
            ) + "  ·  " + stringResource(R.string.sketch_pan_zoom_hint),
            Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp))
                .background(colors.surfaceRaised).padding(horizontal = 12.dp, vertical = 9.dp),
            style = ClearType.Caption,
            color = colors.textSecondary,
            maxLines = 2,
        )

        Box(Modifier.weight(1f).fillMaxWidth()) {
            Canvas(
                Modifier.fillMaxSize().clip(RoundedCornerShape(22.dp))
                .background(Color(0xfffdfdfb))
                .border(1.dp, colors.divider.copy(alpha = 0.7f), RoundedCornerShape(22.dp))
                .pointerInput(enabled) {
                    if (!enabled) return@pointerInput
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val startWorld = latestViewport.let {
                            SketchCoordinates.screenToWorld(SketchPoint(down.position.x, down.position.y), it)
                        }
                        val startTool = latestTool
                        val points = mutableListOf(startWorld)
                        val selectionAtStart = selection
                        val movingSelection = startTool == SketchTool.Select && selectionAtStart?.contains(startWorld) == true
                        var previousCentroid = down.position
                        var previousDistance = 0f
                        var multiTouch = false
                        var gestureViewport = latestViewport
                        var completedSelection: SketchRect? = null
                        transient = if (startTool == SketchTool.Pen || startTool == SketchTool.Eraser) points.toList() else emptyList()
                        while (true) {
                            val event = awaitPointerEvent()
                            val pressed = event.changes.filter { it.pressed }
                            if (pressed.isEmpty()) break
                            if (pressed.size >= 2) {
                                val centroid = pressed.centroid()
                                val distance = pressed.distance()
                                if (!multiTouch) {
                                    multiTouch = true
                                    transient = emptyList()
                                    previousCentroid = centroid
                                    previousDistance = distance
                                } else {
                                    val factor = if (previousDistance > 1f && distance > 1f) distance / previousDistance else 1f
                                    gestureViewport = SketchCoordinates.transform(
                                        gestureViewport,
                                        SketchPoint(previousCentroid.x, previousCentroid.y),
                                        SketchPoint(centroid.x, centroid.y),
                                        factor,
                                    )
                                    viewport = gestureViewport
                                    previousCentroid = centroid
                                    previousDistance = distance
                                }
                            } else if (!multiTouch) {
                                val currentPosition = pressed.first().position
                                val world = SketchCoordinates.screenToWorld(
                                    SketchPoint(currentPosition.x, currentPosition.y),
                                    latestViewport,
                                )
                                when (startTool) {
                                    SketchTool.Pen, SketchTool.Eraser -> {
                                        if (points.lastOrNull() != world) points += world
                                        transient = points.toList()
                                    }
                                    SketchTool.Select -> {
                                        val deltaX = world.x - startWorld.x
                                        val deltaY = world.y - startWorld.y
                                        if (movingSelection) {
                                            if (hypot(deltaX, deltaY) > 2f) {
                                                val selected = requireNotNull(selectionAtStart)
                                                completedSelection = SketchRect(
                                                    selected.left + deltaX,
                                                    selected.top + deltaY,
                                                    selected.right + deltaX,
                                                    selected.bottom + deltaY,
                                                )
                                                selectionPreview = completedSelection
                                            }
                                        } else if (hypot(deltaX, deltaY) > 2f) {
                                            completedSelection = SketchRect(startWorld.x, startWorld.y, world.x, world.y).normalized()
                                            selectionPreview = completedSelection
                                        }
                                    }
                                }
                            } else {
                                val centroid = pressed.first().position
                                if (previousDistance > 1f) {
                                    previousCentroid = centroid
                                    previousDistance = 0f
                                } else {
                                    gestureViewport = gestureViewport.copy(
                                        panX = gestureViewport.panX + centroid.x - previousCentroid.x,
                                        panY = gestureViewport.panY + centroid.y - previousCentroid.y,
                                    )
                                    viewport = gestureViewport
                                    previousCentroid = centroid
                                }
                            }
                            event.changes.forEach(PointerInputChange::consume)
                        }
                        if (!multiTouch) {
                            val current = latestDocument
                            when (startTool) {
                                SketchTool.Pen -> commitEdit(
                                    current.copy(strokes = current.strokes + SketchStroke(points, latestColor, latestStrokeWidth)),
                                )
                                SketchTool.Eraser -> commitEdit(current.eraseAt(points, 14f))
                                SketchTool.Select -> {
                                    val movedBounds = completedSelection
                                    if (movingSelection && movedBounds != null) {
                                        val selected = requireNotNull(selectionAtStart)
                                        val delta = SketchPoint(movedBounds.left - selected.left, movedBounds.top - selected.top)
                                        commitEdit(current.moveSelection(selected, delta))
                                        selection = movedBounds
                                    } else if (!movingSelection) {
                                        selection = completedSelection
                                    }
                                    selectionPreview = null
                                }
                            }
                        }
                        transient = emptyList()
                        selectionPreview = null
                    }
                },
        ) {
            val step = 72f * viewport.zoom
            if (step > 3f) {
                val worldLeft = (0f - viewport.panX) / viewport.zoom
                val worldTop = (0f - viewport.panY) / viewport.zoom
                var x = (worldLeft / 72f).toInt() * 72f * viewport.zoom + viewport.panX
                while (x < size.width) {
                    if (x >= 0f) drawLine(Color(0xffe8e9e7), Offset(x, 0f), Offset(x, size.height), 1f)
                    x += step
                }
                var y = (worldTop / 72f).toInt() * 72f * viewport.zoom + viewport.panY
                while (y < size.height) {
                    if (y >= 0f) drawLine(Color(0xffe8e9e7), Offset(0f, y), Offset(size.width, y), 1f)
                    y += step
                }
            }
            (document.strokes + if (transient.isNotEmpty() && tool == SketchTool.Pen) listOf(SketchStroke(transient, color, strokeWidth)) else emptyList())
                .forEach { stroke ->
                    val pts = stroke.points
                    val screen = pts.map {
                        val p = SketchCoordinates.worldToScreen(it, viewport)
                        Offset(p.x, p.y)
                    }
                    if (screen.size == 1) {
                        drawCircle(Color(stroke.color), stroke.width * viewport.zoom / 2f, screen.single())
                    } else if (screen.size > 1) {
                        val path = Path().apply {
                            moveTo(screen.first().x, screen.first().y)
                            screen.drop(1).forEach { lineTo(it.x, it.y) }
                        }
                        drawPath(path, Color(stroke.color), style = Stroke(stroke.width * viewport.zoom))
                    }
                }
            (selectionPreview ?: selection)?.let { selected ->
                val rect = selected.normalized()
                val a = SketchCoordinates.worldToScreen(SketchPoint(rect.left, rect.top), viewport)
                val b = SketchCoordinates.worldToScreen(SketchPoint(rect.right, rect.bottom), viewport)
                val topLeft = Offset(a.x, a.y)
                val dimensions = androidx.compose.ui.geometry.Size(b.x - a.x, b.y - a.y)
                drawRect(Candy.Sky.copy(alpha = 0.10f), topLeft, dimensions)
                drawRect(Candy.Sky, topLeft, dimensions, style = Stroke(2f))
            }
            }
            Text(
                "${(viewport.zoom * 100).roundToInt()}%",
                Modifier.align(Alignment.TopEnd).padding(12.dp)
                    .clip(CircleShape).background(Color.White.copy(alpha = 0.9f))
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                style = ClearType.Caption,
                color = colors.textSecondary,
            )
        }
        Row(
            Modifier.fillMaxWidth().padding(bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                when {
                    selection != null && vm.document != null -> stringResource(R.string.sketch_selected_area)
                    selection != null -> stringResource(R.string.sketch_open_pdf_to_insert)
                    vm.document != null -> stringResource(R.string.sketch_select_hint)
                    else -> stringResource(R.string.sketch_open_pdf_to_insert)
                },
                Modifier.weight(1f),
                style = ClearType.Caption,
                color = colors.textSecondary,
            )
            val openDocument = vm.document
            if (openDocument != null) {
                GlassTextAction(
                    label = stringResource(R.string.sketch_insert_selection),
                    enabled = enabled && selection != null,
                    primary = true,
                    onClick = {
                        val bounds = selection ?: return@GlassTextAction
                        val output = java.io.File(context.cacheDir, "sketch-${document.id}.png")
                        scope.launch {
                            val saved = withContext(Dispatchers.IO) {
                                try {
                                    store.save(document)
                                    val bitmap = document.snapshot(bounds)
                                    if (bitmap == null) false
                                    else {
                                        try {
                                            val compressed = output.outputStream().use {
                                                bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it)
                                            }
                                            if (!compressed) throw IOException("PNG encoding failed")
                                            true
                                        } finally {
                                            bitmap.recycle()
                                        }
                                    }
                                } catch (_: IOException) {
                                    false
                                } catch (_: JSONException) {
                                    false
                                }
                            }
                            if (saved) vm.insertSketchSnapshot(output) else vm.tell(context.getString(R.string.sketch_snapshot_failed))
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun SketchToolPill(label: String, selected: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val colors = pdfColors
    GlassPill(
        onClick = { if (enabled) onClick() },
        tint = if (selected && enabled) Candy.Sky else Color.Unspecified,
        height = 42.dp,
        horizontalPadding = 14.dp,
        label = label,
    ) {
        Text(
            label,
            style = ClearType.BodyStrong,
            color = if (selected && enabled) Color.White else if (enabled) colors.text else colors.textTertiary,
            maxLines = 1,
        )
    }
}

private fun List<PointerInputChange>.centroid(): Offset {
    return Offset(averageOf { it.position.x }, averageOf { it.position.y })
}

private fun List<PointerInputChange>.distance(): Float {
    if (size < 2) return 0f
    val a = this[0].position
    val b = this[1].position
    return hypot(a.x - b.x, a.y - b.y)
}

private inline fun List<PointerInputChange>.averageOf(selector: (PointerInputChange) -> Float): Float =
    sumOf { selector(it).toDouble() }.toFloat() / size.coerceAtLeast(1)
