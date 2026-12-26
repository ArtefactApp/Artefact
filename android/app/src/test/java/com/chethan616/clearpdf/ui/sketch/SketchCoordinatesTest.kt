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
}
