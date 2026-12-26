package com.chethan616.clearpdf.ui.sketch

import org.junit.Assert.assertEquals
import org.junit.Test

class SketchCoordinatesTest {
    @Test
    fun worldAndScreenCoordinatesRoundTripAtAnyPanAndZoom() {
        val viewport = SketchViewport(panX = 138f, panY = -42f, zoom = 2.4f)
        val world = SketchPoint(81.5f, 206f)

        val restored = SketchCoordinates.screenToWorld(SketchCoordinates.worldToScreen(world, viewport), viewport)

        assertEquals(world.x, restored.x, 0.0001f)
        assertEquals(world.y, restored.y, 0.0001f)
    }

    @Test
    fun pinchKeepsTheWorldPointUnderTheGestureCentroidFixed() {
        val viewport = SketchViewport(panX = 30f, panY = 65f, zoom = 1.25f)
        val before = SketchPoint(120f, 90f)
        val after = SketchPoint(158f, 104f)
        val anchor = SketchCoordinates.screenToWorld(before, viewport)

        val transformed = SketchCoordinates.transform(viewport, before, after, 1.8f)
        val movedAnchor = SketchCoordinates.worldToScreen(anchor, transformed)

        assertEquals(after.x, movedAnchor.x, 0.0001f)
        assertEquals(after.y, movedAnchor.y, 0.0001f)
        assertEquals(2.25f, transformed.zoom, 0.0001f)
    }

    @Test
    fun movingSelectionMovesIntersectingStrokesWithoutChangingOtherInk() {
        val selected = SketchStroke(listOf(SketchPoint(2f, 3f), SketchPoint(8f, 9f)), 0xff000000.toInt(), 4f)
        val untouched = SketchStroke(listOf(SketchPoint(40f, 40f), SketchPoint(50f, 50f)), 0xff000000.toInt(), 4f)
        val document = SketchDocument("test", "test", listOf(selected, untouched))

        val moved = document.moveSelection(SketchRect(0f, 0f, 10f, 10f), SketchPoint(5f, -2f))

        assertEquals(listOf(SketchPoint(7f, 1f), SketchPoint(13f, 7f)), moved.strokes[0].points)
        assertEquals(untouched, moved.strokes[1])
    }
}
