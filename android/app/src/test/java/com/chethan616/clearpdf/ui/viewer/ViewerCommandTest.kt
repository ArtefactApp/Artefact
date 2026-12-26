package com.chethan616.clearpdf.ui.viewer

import android.view.KeyEvent.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ViewerCommandTest {
    @Test fun editingKeysStayDistinct() {
        assertEquals(ViewerCommand.Copy, viewerCommand(KEYCODE_C, true, false))
        assertEquals(ViewerCommand.SelectPage, viewerCommand(KEYCODE_A, true, false))
        assertEquals(ViewerCommand.Undo, viewerCommand(KEYCODE_Z, true, false))
        assertEquals(ViewerCommand.Redo, viewerCommand(KEYCODE_Z, true, true))
        assertEquals(ViewerCommand.Redo, viewerCommand(KEYCODE_Y, true, false))
        assertEquals(ViewerCommand.Save, viewerCommand(KEYCODE_S, true, false))
        assertEquals(ViewerCommand.SaveCopy, viewerCommand(KEYCODE_S, true, true))
        assertEquals(ViewerCommand.Find, viewerCommand(KEYCODE_F, true, false))
        assertEquals(ViewerCommand.Open, viewerCommand(KEYCODE_O, true, false))
        assertEquals(ViewerCommand.Delete, viewerCommand(KEYCODE_FORWARD_DEL, false, false))
        assertEquals(ViewerCommand.Escape, viewerCommand(KEYCODE_ESCAPE, false, false))
    }

    @Test fun typingBackspaceAndNativeEditorCommandsAreLeftAlone() {
        assertNull(viewerCommand(KEYCODE_C, false, false))
        assertNull(viewerCommand(KEYCODE_DEL, false, false))
        assertNull(viewerCommand(KEYCODE_X, true, false))
        assertNull(viewerCommand(KEYCODE_V, true, false))
        assertNull(viewerCommand(KEYCODE_C, true, true))
    }
}
