package com.chethan616.clearpdf.ui.sketch

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.ui.AppViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException
import org.json.JSONException
import kotlin.math.hypot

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
        val listing = withContext(Dispatchers.IO) { store.list() }
        documents = listing.documents
        if (listing.unreadableFiles > 0) vm.tell(context.getString(R.string.sketch_unreadable_files))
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

    Column(
        Modifier.fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .windowInsetsPadding(WindowInsets.statusBars)
            .windowInsetsPadding(WindowInsets.navigationBars)
            .padding(horizontal = 16.dp),
    ) {
        Row(
            Modifier.fillMaxWidth().height(58.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                if (document == null) stringResource(R.string.sketch_title) else document!!.name,
                fontWeight = FontWeight.SemiBold,
                fontSize = 19.sp,
                color = MaterialTheme.colorScheme.onBackground,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (document != null) {
                    OutlinedButton(enabled = !returning, onClick = ::saveAndReturn) { Text(stringResource(R.string.common_done)) }
                } else {
                    OutlinedButton(onClick = onClose) { Text(stringResource(R.string.sketch_close)) }
                }
            }
        }
        if (document == null) {
            Row(
                Modifier.fillMaxWidth().padding(bottom = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.sketch_auto_save), color = MaterialTheme.colorScheme.onBackground.copy(alpha = 0.68f))
                Spacer(Modifier.width(8.dp))
                Button(
                    enabled = !loading,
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
                ) { Text(stringResource(R.string.sketch_new)) }
            }
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(documents, key = { it.id }) { item ->
                    Row(
                        Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large)
                            .background(MaterialTheme.colorScheme.surface)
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
                            Text(item.name, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.onSurface)
                            Text(stringResource(R.string.sketch_strokes_count, item.strokes.size), color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.6f), fontSize = 13.sp)
                        }
                        Text(stringResource(R.string.common_open), color = MaterialTheme.colorScheme.primary)
                    }
                }
                if (documents.isEmpty()) {
                    item {
                        Text(
                            stringResource(R.string.sketch_empty),
                            Modifier.padding(top = 20.dp),
                            color = MaterialTheme.colorScheme.onBackground.copy(alpha = 0.65f),
                        )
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

    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ToolButton(stringResource(R.string.sketch_tool_pen), tool == SketchTool.Pen, enabled) { tool = SketchTool.Pen }
            ToolButton(stringResource(R.string.photo_erase), tool == SketchTool.Eraser, enabled) { tool = SketchTool.Eraser }
            ToolButton(stringResource(R.string.sketch_tool_select), tool == SketchTool.Select, enabled) { tool = SketchTool.Select }
            OutlinedButton(enabled = enabled && undoStack.isNotEmpty(), onClick = ::undo) {
                Text(stringResource(R.string.common_undo))
            }
            OutlinedButton(enabled = enabled && redoStack.isNotEmpty(), onClick = ::redo) {
                Text(stringResource(R.string.common_redo))
            }
            listOf(0xff202124.toInt(), 0xff1463d9.toInt(), 0xffdf4437.toInt(), 0xff14804a.toInt())
                .forEach { swatch ->
                    Box(
                        Modifier.padding(start = 2.dp).size(28.dp).clip(CircleShape)
                            .background(Color(swatch))
                            .clickable(enabled = enabled) { color = swatch },
                    ) {
                        if (color == swatch) {
                            Box(Modifier.align(Alignment.Center).size(8.dp).clip(CircleShape).background(Color.White))
                        }
                    }
                }
        }
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(stringResource(R.string.sketch_brush_size), fontSize = 12.sp)
            Slider(
                value = strokeWidth,
                onValueChange = { strokeWidth = it },
                valueRange = 1f..16f,
                enabled = enabled,
                modifier = Modifier.width(140.dp),
            )
            Text("${strokeWidth.toInt()} px", fontSize = 12.sp)
            Text(stringResource(R.string.sketch_pan_zoom_hint), color = MaterialTheme.colorScheme.onBackground.copy(alpha = 0.65f), fontSize = 12.sp)
        }
        Text(
            stringResource(
                when (tool) {
                    SketchTool.Pen -> R.string.sketch_help_pen
                    SketchTool.Eraser -> R.string.sketch_help_eraser
                    SketchTool.Select -> R.string.sketch_help_select
                },
            ),
            Modifier.fillMaxWidth().padding(horizontal = 4.dp),
            color = MaterialTheme.colorScheme.onBackground.copy(alpha = 0.72f),
            fontSize = 12.sp,
        )

        Canvas(
            Modifier.weight(1f).fillMaxWidth().clip(MaterialTheme.shapes.large)
                .background(Color(0xfffdfdfb))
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
                drawRect(Color(0xff2477ee).copy(alpha = 0.10f), topLeft, dimensions)
                drawRect(Color(0xff2477ee), topLeft, dimensions, style = Stroke(2f))
            }
        }
        Row(
            Modifier.fillMaxWidth().padding(bottom = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                selection?.let { stringResource(R.string.sketch_selected_area) } ?: stringResource(R.string.sketch_select_hint),
                color = MaterialTheme.colorScheme.onBackground.copy(alpha = 0.65f),
                fontSize = 12.sp,
            )
            val openDocument = vm.document
            Button(
                enabled = enabled && selection != null && openDocument != null,
                onClick = {
                    val bounds = selection ?: return@Button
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
            ) {
                Text(stringResource(if (openDocument == null) R.string.sketch_open_pdf_to_insert else R.string.sketch_insert_selection))
            }
        }
    }
}

@Composable
private fun ToolButton(label: String, selected: Boolean, enabled: Boolean, onClick: () -> Unit) {
    if (selected) Button(enabled = enabled, onClick = onClick) { Text(label) }
    else OutlinedButton(enabled = enabled, onClick = onClick) { Text(label) }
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
