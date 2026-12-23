package com.chethan616.clearpdf.ui.viewer

import com.chethan616.clearpdf.core.TextRange
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SelectionHandlesTest {
    /** Glyphs 10 to 14 selected, and its end handle taken: the boundary before 10 stays put. */
    private val end = HandleGrab(start = false, fixed = 10u)

    @Test
    fun theSelectionRunsFromTheFixedEndToTheFinger() {
        assertEquals(TextRange(0u, 10u, 21u), HandleGrab.upTo(0u, 10u, 20u))
        assertEquals(TextRange(0u, 10u, 11u), HandleGrab.upTo(0u, 10u, 10u))
        assertEquals(TextRange(0u, 4u, 10u), HandleGrab.upTo(0u, 10u, 4u))
    }

    @Test
    fun theHandlesTradePlacesWhenOnePassesTheOther() {
        val after = TextRange(0u, 10u, 21u)
        val before = TextRange(0u, 4u, 10u)
        assertFalse(HandleGrab.atStart(false, after, end))
        assertTrue(HandleGrab.atStart(true, after, end))
        assertTrue(HandleGrab.atStart(false, before, end))
        assertFalse(HandleGrab.atStart(true, before, end))
    }

    @Test
    fun theStartHandleCanPassTheEndToo() {
        val start = HandleGrab(start = true, fixed = 15u)
        assertTrue(HandleGrab.atStart(true, TextRange(0u, 12u, 15u), start))
        assertFalse(HandleGrab.atStart(true, TextRange(0u, 15u, 18u), start))
    }

    @Test
    fun arabicAndHebrewReadRightToLeft() {
        assertTrue(HandleGrab.readsRightToLeft("\u0643"))
        assertTrue(HandleGrab.readsRightToLeft("\u05D0"))
        assertFalse(HandleGrab.readsRightToLeft("a"))
        assertFalse(HandleGrab.readsRightToLeft(""))
    }
}
