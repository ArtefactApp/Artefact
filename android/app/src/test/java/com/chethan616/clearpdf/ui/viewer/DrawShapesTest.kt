package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DrawShapesTest {
    @Test
    fun shapeToolArgumentsMatchTheEngineGeometryContracts() {
        val start = Offset(20f, 30f)
        val end = Offset(10f, 15f)
        val square = drawShapeArgs(DrawShape.Square, start, end, 2, "#112233", 0.8f, 3f, null)!!
        val circle = drawShapeArgs(DrawShape.Circle, start, end, 2, "#112233", 0.8f, 3f, null)!!
        val arrow = drawShapeArgs(DrawShape.Arrow, start, end, 2, "#112233", 0.8f, 3f, null)!!

        assertEquals(3, square["page"])
        assertEquals("rectangle", square["type"])
        assertEquals(listOf(5.0, 15.0, 20.0, 30.0), square["rect"])
        assertEquals("oval", circle["type"])
        assertEquals("arrow", arrow["type"])
        assertEquals(listOf(20.0, 30.0), arrow["from"])
        assertEquals(listOf(10.0, 15.0), arrow["to"])
    }

    @Test
    fun triangleAndPolygonCreateClosedVectorGeometry() {
        val start = Offset(0f, 0f)
        val end = Offset(100f, 80f)
        val triangle = drawShapeArgs(DrawShape.Triangle, start, end, 0, "#000000", 1f, 2f, null)!!
        val polygon = drawShapeArgs(DrawShape.Polygon, start, end, 0, "#000000", 1f, 2f, null)!!

        assertEquals(3, (triangle["points"] as List<*>).size)
        assertEquals(5, (polygon["points"] as List<*>).size)
        assertEquals(5, drawShapeOutline(DrawShape.Arrow, start, end).size)
    }

    @Test
    fun rejectsShapesThatTheEngineCannotDrawAtTheirMinimumSize() {
        assertNull(drawShapeArgs(DrawShape.Line, Offset.Zero, Offset(0.5f, 0f), 0, "#000000", 1f, 1f, null))
        assertNull(drawShapeArgs(DrawShape.Rectangle, Offset.Zero, Offset(20f, 0.5f), 0, "#000000", 1f, 1f, null))
        assertEquals(5, drawShapeOutline(DrawShape.Arrow, Offset.Zero, Offset(100f, 0f)).size)
    }
}
