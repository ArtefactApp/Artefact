package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerType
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
        val stroke = InkStroke(page = 0, color = Color.Red, opacity = 1f, width = 2f)
        stroke.points.addAll(listOf(Offset(10f, 10f), Offset(40f, 10f)))
        val before = listOf(stroke)
        val after = eraseDraftInk(before, page = 0, path = listOf(Offset(100f, 100f), Offset(120f, 120f)), radius = 8f)
        assertEquals(before, after)

        val history = DrawInkHistory<InkStroke>()
        history.recordAdded(stroke)
        history.recordErase(before, after, documentEdit = false)
        assertTrue(history.canUndo)
        val current = before.toMutableList()
        history.undo(current) {}
        assertTrue(current.isEmpty())
        assertFalse(history.canUndo)
    }

    @Test
    fun objectEraserRemovesWholeTouchedDraftStrokesOnly() {
        val hit = InkStroke(page = 0, color = Color.Red, opacity = 1f, width = 2f).also {
            it.points.addAll(listOf(Offset(10f, 10f), Offset(40f, 10f)))
        }
        val untouched = InkStroke(page = 0, color = Color.Blue, opacity = 1f, width = 2f).also {
            it.points.addAll(listOf(Offset(10f, 30f), Offset(40f, 30f)))
        }
        val otherPage = InkStroke(page = 1, color = Color.Green, opacity = 1f, width = 2f).also {
            it.points.addAll(listOf(Offset(10f, 10f), Offset(40f, 10f)))
        }

        assertEquals(
            listOf(untouched, otherPage),
            eraseDraftObjects(listOf(hit, untouched, otherPage), 0, listOf(Offset(25f, 8f)), 2f),
        )
    }

    @Test
    fun areaEraserRemovesOnlyDraftStrokesIntersectingItsPolygon() {
        val inside = InkStroke(page = 0, color = Color.Red, opacity = 1f, width = 2f).also {
            it.points.addAll(listOf(Offset(20f, 50f), Offset(80f, 50f)))
        }
        val outside = InkStroke(page = 0, color = Color.Blue, opacity = 1f, width = 2f).also {
            it.points.addAll(listOf(Offset(20f, 90f), Offset(80f, 90f)))
        }
        val square = listOf(Offset(40f, 40f), Offset(60f, 40f), Offset(60f, 60f), Offset(40f, 60f))

        assertEquals(listOf(outside), eraseDraftArea(listOf(inside, outside), 0, square))
        assertEquals(listOf(inside, outside), eraseDraftArea(listOf(inside, outside), 0, listOf(Offset.Zero, Offset(1f, 1f))))
    }

    @Test
    fun committedShapeCanUndoAndRedoThroughDocumentHistory() {
        val history = DrawInkHistory<String>()
        var shapePresent = true
        history.recordDocumentEdit()

        history.undo(mutableListOf()) { shapePresent = false }
        assertFalse(shapePresent)
        assertTrue(history.canRedo)

        history.redo(mutableListOf()) { shapePresent = true }
        assertTrue(shapePresent)
        assertTrue(history.canUndo)
    }

    @Test
    fun aTapStrokeIsIncludedWhenSavingInk() {
        val dot = InkStroke(page = 0, color = Color.Red, opacity = 1f, width = 2f).also {
            it.points.add(Offset(10f, 10f))
        }
        val empty = InkStroke(page = 0, color = Color.Red, opacity = 1f, width = 2f)

        assertEquals(listOf(dot), drawableInkStrokes(listOf(dot, empty)))
    }

    @Test
    fun freeDrawSmoothingKeepsEndpointsAndReducesJitter() {
        val points = listOf(
            Offset(0f, 0f),
            Offset(10f, 5f),
            Offset(20f, 0f),
            Offset(30f, 5f),
            Offset(40f, 0f),
        )
        val smoothed = smoothInkStroke(points)

        assertEquals(points.first(), smoothed.first())
        assertEquals(points.last(), smoothed.last())
        assertTrue(smoothed[1].y < points[1].y)

        val live = points.take(4).toMutableList()
        smoothLiveInkPoint(live)
        assertEquals(points[3], live.last())
        assertTrue(live[2].y > points[2].y)
    }

    @Test
    fun unfinishedInkDraftRoundTripsItsPageGeometryAndStyle() {
        val stroke = InkStroke(page = 2, color = Color(0x8042A5F5), opacity = 0.6f, width = 3.5f).also {
            it.points.addAll(listOf(Offset(12.25f, 30.5f), Offset(44f, 58f)))
        }

        val restored = stroke.toDraft().toInkStroke()

        assertEquals(stroke.page, restored.page)
        assertEquals(stroke.color, restored.color)
        assertEquals(stroke.opacity, restored.opacity)
        assertEquals(stroke.width, restored.width)
        assertEquals(stroke.points.toList(), restored.points.toList())
    }

    @Test
    fun sparseMotionIsInterpolatedWithoutChangingItsEndpoint() {
        val points = mutableListOf(Offset.Zero)

        appendInkPoint(points, Offset(10f, 0f))

        assertEquals(6, points.size)
        assertEquals(Offset(10f, 0f), points.last())
        assertTrue(points.zipWithNext().all { (a, b) -> (b - a).getDistance() <= 2f })
    }

    @Test
    fun freehandSmoothingReducesJitterAndKeepsEndpointsAndCorners() {
        val jitter = listOf(
            Offset(0f, 0f), Offset(1f, 2f), Offset(2f, 0f), Offset(3f, 2f), Offset(4f, 0f),
        )
        val smoothed = smoothInkStroke(jitter)

        assertEquals(jitter.first(), smoothed.first())
        assertEquals(jitter.last(), smoothed.last())
        val originalDeviation = jitter.drop(1).dropLast(1).sumOf { kotlin.math.abs(it.y.toDouble()) }
        val smoothedDeviation = smoothed.drop(1).dropLast(1).sumOf { kotlin.math.abs(it.y.toDouble()) }
        assertTrue(smoothedDeviation < originalDeviation)

        val corner = listOf(Offset.Zero, Offset(10f, 0f), Offset(10f, 10f))
        assertTrue((smoothInkStroke(corner)[1] - corner[1]).getDistance() < 2f)
    }

    @Test
    fun stylusAndItsEraserArePrioritizedOverPalmTouches() {
        assertTrue(PointerType.Stylus.isStylusLike())
        assertTrue(PointerType.Eraser.isStylusLike())
        assertFalse(PointerType.Touch.isStylusLike())
    }
}
