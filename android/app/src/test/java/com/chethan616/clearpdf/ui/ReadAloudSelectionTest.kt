package com.chethan616.clearpdf.ui

import com.chethan616.clearpdf.core.ReadingBlock
import com.chethan616.clearpdf.core.TextRange
import com.chethan616.clearpdf.ui.viewer.ReadAloud
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReadAloudSelectionTest {
    /** "One two six": nine glyphs from 10, each space carrying the glyph after it, as the engine's do. */
    private val block = ReadingBlock("One two six", TextRange(2u, 10u, 19u), listOf(10u, 11u, 12u, 13u, 13u, 14u, 15u, 16u, 16u, 17u, 18u))

    private fun select(start: UInt, end: UInt) = ReadAloud.within(block, TextRange(2u, start, end))

    @Test
    fun onlyTheSelectedWordsAreRead() {
        val part = select(13u, 16u)!!
        assertEquals("two", part.text)
        assertEquals(TextRange(2u, 13u, 16u), part.range)
        assertEquals(listOf(13u, 14u, 15u), part.glyphOfChar)
    }

    @Test
    fun aParagraphInsideTheSelectionIsReadWhole() = assertEquals(block, select(0u, 50u))

    @Test
    fun aSelectionThatRunsOnFromAnotherParagraphReadsItsShareOfThisOne() {
        assertEquals("One two", select(0u, 16u)!!.text)
        assertEquals("two six", select(13u, 50u)!!.text)
    }

    @Test
    fun aParagraphOutsideTheSelectionIsLeftOut() {
        assertNull(select(0u, 10u))
        assertNull(select(19u, 30u))
    }

    @Test
    fun anEmojiCountsAsOneCharacter() {
        val emoji = ReadingBlock("\uD83D\uDE00 hi", TextRange(0u, 0u, 3u), listOf(0u, 1u, 1u, 2u))
        assertEquals("hi", ReadAloud.within(emoji, TextRange(0u, 1u, 3u))!!.text)
        assertEquals("\uD83D\uDE00", ReadAloud.within(emoji, TextRange(0u, 0u, 1u))!!.text)
    }
}
