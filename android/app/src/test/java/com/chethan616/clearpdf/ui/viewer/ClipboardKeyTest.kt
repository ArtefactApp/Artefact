package com.chethan616.clearpdf.ui.viewer

import android.view.KeyEvent.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ClipboardKeyTest {
    @Test fun onlyDedicatedKeysBecomeCtrlShortcuts() {
        assertEquals(KEYCODE_C, clipboardLetter(KEYCODE_COPY))
        assertEquals(KEYCODE_X, clipboardLetter(KEYCODE_CUT))
        assertEquals(KEYCODE_V, clipboardLetter(KEYCODE_PASTE))
        assertNull(clipboardLetter(KEYCODE_C))
        assertNull(clipboardLetter(KEYCODE_FORWARD_DEL))
    }
}
