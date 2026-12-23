package com.chethan616.clearpdf.ui.viewer

import com.chethan616.clearpdf.core.TextRange
import org.junit.Assert.assertEquals
import org.junit.Test

class TextSelectionSpanTest {
    private val held = TextRange(3u, 20u, 25u)

    @Test
    fun draggingOnAddsTheWordsUpToTheFinger() =
        assertEquals(TextRange(3u, 20u, 40u), TextSelectionState.spanning(held, TextRange(3u, 36u, 40u)))

    @Test
    fun draggingBackKeepsTheHeldWord() =
        assertEquals(TextRange(3u, 4u, 25u), TextSelectionState.spanning(held, TextRange(3u, 4u, 9u)))

    @Test
    fun comingBackToTheHeldWordLeavesItAlone() = assertEquals(held, TextSelectionState.spanning(held, held))
}
