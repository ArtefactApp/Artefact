package com.chethan616.clearpdf.ui.viewer

import android.view.KeyEvent.*
import androidx.compose.ui.geometry.Offset
import org.junit.Assert.*
import org.junit.Test

class PdfNavigationTest {
    @Test fun actualSizeUsesPointsRegardlessOfPreviousZoom() {
        val viewer = ViewerState(listOf(PageSize(612f, 792f)))
        viewer.setViewport(900f, 1200f)
        viewer.zoomTo(3f, Offset.Zero)
        viewer.zoomTo(viewer.actualSize(144f), Offset.Zero)
        assertEquals(2f, viewer.pixelsPerPoint(0), 0.001f)
    }

    @Test fun bothEnterKeysAndF3StepThroughSearch() {
        assertTrue(isSearchStep(KEYCODE_ENTER))
        assertTrue(isSearchStep(KEYCODE_NUMPAD_ENTER))
        assertTrue(isSearchStep(KEYCODE_F3))
        assertFalse(isSearchStep(KEYCODE_DPAD_LEFT))
        assertFalse(isSearchStep(KEYCODE_N))
    }
}
