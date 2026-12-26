package com.chethan616.clearpdf.ui.viewer

import android.view.KeyEvent.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.ui.PdfSheet
import com.chethan616.clearpdf.ui.SheetTitle
import com.chethan616.clearpdf.ui.theme.ClearType
import com.chethan616.clearpdf.ui.theme.clear

internal fun clipboardLetter(key: Int): Int? = when (key) {
    KEYCODE_COPY -> KEYCODE_C
    KEYCODE_CUT -> KEYCODE_X
    KEYCODE_PASTE -> KEYCODE_V
    else -> null
}

@Composable
internal fun shortcutLabel(label: Int, keys: Int, enabled: Boolean): String =
    if (enabled) stringResource(label) + "   " + stringResource(keys) else stringResource(label)

private val editingKeys = listOf(
    R.string.viewer_copy_text to R.string.keys_copy,
    R.string.shortcut_select to R.string.keys_select,
    R.string.common_undo to R.string.keys_undo,
    R.string.common_redo to R.string.keys_redo,
    R.string.common_delete to R.string.keys_delete,
    R.string.common_open to R.string.keys_open,
    R.string.common_save to R.string.keys_save,
    R.string.common_save_copy to R.string.keys_save_copy,
    R.string.sheet_print to R.string.keys_print,
    R.string.viewer_close to R.string.keys_close,
    R.string.common_cancel to R.string.keys_cancel,
    R.string.viewer_find_in_document to R.string.keys_find,
)

private val navigationKeys = listOf(
    R.string.viewer_find_next to R.string.keys_next,
    R.string.viewer_find_previous to R.string.keys_previous,
    R.string.viewer_go_to_page to R.string.keys_goto,
    R.string.tools_previous_page to R.string.keys_page_up,
    R.string.tools_next_page to R.string.keys_page_down,
    R.string.shortcut_first to R.string.keys_home,
    R.string.shortcut_last to R.string.keys_end,
    R.string.shortcut_scroll to R.string.keys_scroll,
    R.string.viewer_zoom_in to R.string.keys_plus,
    R.string.viewer_zoom_out to R.string.keys_minus,
    R.string.shortcut_reset to R.string.keys_reset,
    R.string.shortcut_actual to R.string.keys_actual,
    R.string.shortcut_width to R.string.keys_width,
)

/** Keep key names left to right even when the translated action runs right to left. */
@Composable
internal fun ShortcutSheet(ctl: ViewerController) {
    val scroll = rememberScrollState()
    DisposableEffect(ctl) {
        ctl.scrollShortcuts = { key ->
            val viewport = scroll.viewportSize.toFloat()
            when (key) {
                KEYCODE_PAGE_DOWN, KEYCODE_SPACE -> scroll.dispatchRawDelta(viewport * 0.85f)
                KEYCODE_PAGE_UP -> scroll.dispatchRawDelta(-viewport * 0.85f)
                KEYCODE_DPAD_DOWN -> scroll.dispatchRawDelta(viewport * 0.15f)
                KEYCODE_DPAD_UP -> scroll.dispatchRawDelta(-viewport * 0.15f)
            }
        }
        onDispose { ctl.scrollShortcuts = null }
    }
    PdfSheet(onDismiss = { ctl.shortcutsOpen = false }, dim = true, background = clear.desk) {
        SheetTitle(stringResource(R.string.home_keyboard_shortcuts))
        BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
            val columns = if (maxWidth >= 550.dp) 2 else 1
            Row(
                Modifier.verticalScroll(scroll).padding(bottom = 20.dp),
                horizontalArrangement = Arrangement.spacedBy(24.dp),
            ) {
                val groups = if (columns == 1) listOf(editingKeys + navigationKeys) else listOf(editingKeys, navigationKeys)
                groups.forEach { group ->
                    Column(Modifier.weight(1f)) {
                        group.forEach { (action, keys) ->
                            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                                Text(stringResource(action), Modifier.weight(1f), style = ClearType.Body, color = clear.ink)
                                Text(
                                    stringResource(keys), Modifier.padding(start = 6.dp),
                                    style = ClearType.Label.copy(textDirection = TextDirection.Ltr), color = clear.inkSoft,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
