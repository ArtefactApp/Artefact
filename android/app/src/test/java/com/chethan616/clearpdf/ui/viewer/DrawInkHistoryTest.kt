package com.chethan616.clearpdf.ui.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DrawInkHistoryTest {
    @Test
    fun oneUndoRestoresDraftAndSavedInkAndRedoReappliesBoth() {
        val history = DrawInkHistory<String>()
        val draft = mutableListOf("new stroke")
        var savedInkPresent = true
        history.recordAdded("new stroke")

        val before = draft.toList()
        val after = emptyList<String>()
        draft.clear()
        savedInkPresent = false
        history.recordErase(before, after, documentEdit = true)

        history.undo(draft) { savedInkPresent = true }
        assertEquals(listOf("new stroke"), draft)
        assertTrue(savedInkPresent)
        assertTrue(history.canUndo)
        assertTrue(history.canRedo)

        history.redo(draft) { savedInkPresent = false }
        assertTrue(draft.isEmpty())
        assertFalse(savedInkPresent)
        assertTrue(history.canUndo)
        assertFalse(history.canRedo)
    }

    @Test
    fun eraseWithoutChangesDoesNotCreateAnUndoStep() {
        val history = DrawInkHistory<String>()
        history.recordErase(listOf("stroke"), listOf("stroke"), documentEdit = false)
        assertFalse(history.canUndo)
    }
}
