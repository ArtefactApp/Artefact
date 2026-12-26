package com.chethan616.clearpdf.ui.viewer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.core.PdfLayerInfo
import com.chethan616.clearpdf.engine.userMessage
import com.chethan616.clearpdf.text
import com.chethan616.clearpdf.ui.AppViewModel
import com.chethan616.clearpdf.ui.LucideIcons
import com.chethan616.clearpdf.ui.OpenDocument
import com.chethan616.clearpdf.ui.PdfSheet
import com.chethan616.clearpdf.ui.PdfSwitch
import com.chethan616.clearpdf.ui.SheetBackHeader
import com.chethan616.clearpdf.ui.SheetCircleButton
import com.chethan616.clearpdf.ui.SheetRow
import com.chethan616.clearpdf.ui.pdfColors
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

@Composable
fun PdfLayersSheet(vm: AppViewModel, doc: OpenDocument) {
    val ctl = doc.controller
    val scope = rememberCoroutineScope()
    var layers by remember(doc) { mutableStateOf<List<PdfLayerInfo>>(emptyList()) }
    var busy by remember(doc) { mutableStateOf(false) }
    var editor by remember(doc) { mutableStateOf<PdfLayerInfo?>(null) }
    var creating by remember(doc) { mutableStateOf(false) }
    var deleting by remember(doc) { mutableStateOf<PdfLayerInfo?>(null) }
    var layerName by remember(doc) { mutableStateOf("") }

    suspend fun loadLayers() {
        layers = doc.engine.command { optionalContentLayers(doc.id) }
    }

    LaunchedEffect(doc) {
        try {
            loadLayers()
        } catch (error: Exception) {
            if (error is CancellationException) throw error
            vm.tell(error.userMessage)
        }
    }

    fun perform(action: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                action()
                loadLayers()
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                vm.tell(error.userMessage)
            } finally {
                busy = false
            }
        }
    }

    PdfSheet(onDismiss = { ctl.sheet = ViewerSheet.None }, maxHeightFraction = 0.78f) {
        SheetBackHeader(
            stringResource(R.string.pdf_layers),
            onBack = { ctl.sheet = ViewerSheet.None },
            trailing = {
                SheetCircleButton(
                    LucideIcons.Plus,
                    stringResource(R.string.pdf_layer_add),
                    onClick = {
                        layerName = ""
                        creating = true
                    },
                    tint = pdfColors.accent,
                )
            },
        )
        SheetRow(
            LucideIcons.Eye,
            stringResource(R.string.pdf_layer_always_visible),
            onClick = { doc.activeAnnotationLayer = null },
            checked = doc.activeAnnotationLayer == null,
            enabled = !busy,
            trailingInteractive = doc.lasso.selected.isNotEmpty(),
            trailing = if (doc.lasso.selected.isNotEmpty()) {
                {
                    SheetCircleButton(
                        LucideIcons.Check,
                        stringResource(R.string.pdf_layer_unassign_selected),
                        onClick = { assignSelected(doc, null, ::perform, vm) },
                        tint = pdfColors.accent,
                    )
                }
            } else null,
        )
        if (layers.isEmpty()) {
            Text(
                stringResource(R.string.pdf_layers_empty),
                color = pdfColors.textSecondary,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 18.dp),
            )
        } else {
            androidx.compose.foundation.layout.Column(
                Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                layers.forEach { layer ->
                    SheetRow(
                        LucideIcons.Layers,
                        layer.name,
                        onClick = { setLayerVisibility(doc, layer, !layer.visible, ::perform, vm) },
                        enabled = !busy,
                        trailingInteractive = true,
                        trailing = {
                            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                SheetCircleButton(
                                    LucideIcons.Check,
                                    stringResource(R.string.pdf_layer_set_default),
                                    onClick = { doc.activeAnnotationLayer = layer.id },
                                    tint = if (doc.activeAnnotationLayer == layer.id) pdfColors.accent else pdfColors.textSecondary,
                                    size = 34.dp,
                                )
                                if (doc.lasso.selected.isNotEmpty()) {
                                    SheetCircleButton(
                                        LucideIcons.Check,
                                        stringResource(R.string.pdf_layer_assign),
                                        onClick = { assignSelected(doc, layer, ::perform, vm) },
                                        tint = pdfColors.accent,
                                        size = 34.dp,
                                    )
                                }
                                SheetCircleButton(
                                    LucideIcons.Pencil,
                                    stringResource(R.string.pdf_layer_rename),
                                    onClick = {
                                        layerName = layer.name
                                        editor = layer
                                    },
                                    size = 34.dp,
                                )
                                SheetCircleButton(
                                    LucideIcons.Trash2,
                                    stringResource(R.string.pdf_layer_delete),
                                    onClick = { deleting = layer },
                                    tint = pdfColors.red,
                                    size = 34.dp,
                                )
                                PdfSwitch(
                                    checked = layer.visible,
                                    onChange = { visible -> if (!busy) setLayerVisibility(doc, layer, visible, ::perform, vm) },
                                )
                            }
                        },
                    )
                }
            }
        }
    }

    val selectedEditor = editor
    if (creating || selectedEditor != null) {
        val title = stringResource(if (creating) R.string.pdf_layer_add else R.string.pdf_layer_rename)
        AlertDialog(
            onDismissRequest = {
                creating = false
                editor = null
            },
            title = { Text(title) },
            text = {
                OutlinedTextField(
                    value = layerName,
                    onValueChange = { layerName = it },
                    singleLine = true,
                    label = { Text(stringResource(R.string.pdf_layer_name)) },
                )
            },
            confirmButton = {
                TextButton(
                    enabled = layerName.isNotBlank() && !busy,
                    onClick = {
                        val name = layerName.trim()
                        perform {
                            if (creating) {
                                doc.engine.command { createOptionalContentLayer(doc.id, name) }
                            } else {
                                val layer = requireNotNull(selectedEditor)
                                doc.engine.command { renameOptionalContentLayer(doc.id, layer.id, name) }
                            }
                            vm.refresh(doc)
                            doc.images.clear()
                        }
                        creating = false
                        editor = null
                    },
                ) { Text(stringResource(R.string.common_done)) }
            },
            dismissButton = {
                TextButton(onClick = {
                    creating = false
                    editor = null
                }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }

    deleting?.let { layer ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text(stringResource(R.string.pdf_layer_delete)) },
            text = { Text(stringResource(R.string.pdf_layer_delete_confirm, layer.name)) },
            confirmButton = {
                TextButton(
                    enabled = !busy,
                    onClick = {
                        perform {
                            doc.engine.command { deleteOptionalContentLayer(doc.id, layer.id) }
                            if (doc.activeAnnotationLayer == layer.id) doc.activeAnnotationLayer = null
                            vm.refresh(doc)
                            doc.images.clear()
                        }
                        deleting = null
                    },
                ) { Text(stringResource(R.string.pdf_layer_delete)) }
            },
            dismissButton = {
                TextButton(onClick = { deleting = null }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }
}

private fun setLayerVisibility(
    doc: OpenDocument,
    layer: PdfLayerInfo,
    visible: Boolean,
    perform: ((suspend () -> Unit) -> Unit),
    vm: AppViewModel,
) {
    if (layer.visible == visible) return
    perform {
        doc.engine.command { setOptionalContentLayerVisible(doc.id, layer.id, visible) }
        vm.refresh(doc)
        doc.images.clear()
    }
}

private fun assignSelected(
    doc: OpenDocument,
    layer: PdfLayerInfo?,
    perform: ((suspend () -> Unit) -> Unit),
    vm: AppViewModel,
) {
    val selected = resolvedLassoSelection(doc)
    if (selected.isEmpty()) return
    if (selected.any { it.locked || it.fillSign }) {
        vm.tell(text(R.string.pdf_layer_assign_unavailable))
        return
    }
    perform {
        for (comment in selected) {
            doc.engine.command {
                setCommentOptionalContentLayer(doc.id, comment.page, comment.index, layer?.id)
            }
        }
        vm.refresh(doc)
        doc.comments = doc.engine.command { comments(doc.id) }
        doc.images.clear()
        vm.tell(text(if (layer == null) R.string.pdf_layer_unassigned else R.string.pdf_layer_assigned))
    }
}
