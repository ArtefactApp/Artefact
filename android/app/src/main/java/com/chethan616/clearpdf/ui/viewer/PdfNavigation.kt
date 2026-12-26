package com.chethan616.clearpdf.ui.viewer

import android.view.KeyEvent.*
import androidx.compose.ui.geometry.Offset
import com.chethan616.clearpdf.ui.OpenDocument

internal fun isSearchStep(key: Int): Boolean =
    key == KEYCODE_ENTER || key == KEYCODE_NUMPAD_ENTER || key == KEYCODE_F3

/** A PDF point is 1/72 inch. Use the display's physical density, within the viewer's zoom limits. */
internal fun ViewerState.actualSize(dpi: Float): Float = dpi / (72f * layout.scaleOf(currentPage))

internal fun OpenDocument.acceptsNavigation(): Boolean =
    !isOffice && !controller.searching && !controller.pagesOpen && !controller.goToPage &&
        controller.sheet == ViewerSheet.None && controller.tool == ViewerTool.None

/** Navigation commands for the PDF canvas. Text fields retain Home and End. */
internal fun OpenDocument.navigatePdf(key: Int, ctrl: Boolean, dpi: Float, close: () -> Unit): Boolean {
    val v = viewer
    if (pageCount == 0 || v.viewW <= 0f || v.viewH <= 0f) return false
    val center = Offset(v.viewW / 2f, v.viewH / 2f)
    when {
        key == KEYCODE_MOVE_HOME -> v.goToPage(0)
        key == KEYCODE_MOVE_END -> v.goToPage(pageCount - 1)
        !ctrl -> return false
        key == KEYCODE_G -> controller.goToPage = true
        key == KEYCODE_W -> close()
        key == KEYCODE_0 -> v.zoomTo(1f, center)
        key == KEYCODE_1 -> v.zoomTo(v.actualSize(dpi), center)
        key == KEYCODE_2 -> v.zoomTo(v.viewW / v.layout.rects[v.currentPage].width, center)
        else -> return false
    }
    return true
}
