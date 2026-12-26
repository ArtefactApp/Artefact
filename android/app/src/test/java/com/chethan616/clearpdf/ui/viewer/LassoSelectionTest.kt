package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import com.chethan616.clearpdf.core.CommentInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LassoSelectionTest {
    private val square = listOf(Offset(0f, 0f), Offset(10f, 0f), Offset(10f, 10f), Offset(0f, 10f))

    @Test
    fun selectsRectsContainingTheLassoOrContainedByIt() {
        assertTrue(lassoIntersectsRect(square, listOf(4f, 4f, 6f, 6f)))
        assertTrue(lassoIntersectsRect(square, listOf(-2f, -2f, 12f, 12f)))
        assertTrue(lassoIntersectsRect(square, listOf(8f, 4f, 12f, 6f)))
        assertTrue(lassoIntersectsRect(square, listOf(10f, 4f, 12f, 6f)))
    }

    @Test
    fun rejectsSeparatedRectsAndInvalidLassos() {
        assertFalse(lassoIntersectsRect(square, listOf(11f, 11f, 14f, 14f)))
        assertFalse(lassoIntersectsRect(square.take(2), listOf(1f, 1f, 2f, 2f)))
        assertFalse(lassoIntersectsRect(square, listOf(Float.NaN, 1f, 2f, 2f)))
    }

    @Test
    fun selectsEveryIntersectedAnnotationOnTheLassoPage() {
        val comments = listOf(
            comment(page = 0u, index = 0u, rect = listOf(2f, 2f, 4f, 4f)),
            comment(page = 0u, index = 1u, rect = listOf(9f, 4f, 12f, 6f)),
            comment(page = 0u, index = 2u, rect = listOf(12f, 12f, 14f, 14f)),
            comment(page = 1u, index = 0u, rect = listOf(2f, 2f, 4f, 4f)),
        )

        assertEquals(listOf(0u, 1u), selectAnnotations(comments, 0, square).map { it.index })
    }

    @Test
    fun selectsInkByItsStrokeGeometryInsteadOfItsBoundingRect() {
        val outside = comment(
            page = 0u,
            index = 0u,
            rect = listOf(0f, 0f, 20f, 20f),
            subtype = "Ink",
            inkStrokes = listOf(listOf(14f, 14f, 18f, 18f)),
        )
        val crossing = outside.copy(index = 1u, inkStrokes = listOf(listOf(-2f, 5f, 12f, 5f)))

        assertEquals(listOf(1u), selectAnnotations(listOf(outside, crossing), 0, square).map { it.index })
    }

    @Test
    fun selectsVectorLinesAndTextMarkupByTheirActualGeometry() {
        val outsideLine = comment(
            page = 0u,
            index = 0u,
            rect = listOf(0f, 0f, 20f, 20f),
            subtype = "Line",
            points = listOf(14f, 14f, 18f, 18f),
        )
        val crossingLine = outsideLine.copy(index = 1u, points = listOf(-2f, 5f, 12f, 5f))
        val outsideQuad = comment(
            page = 0u,
            index = 2u,
            rect = listOf(0f, 0f, 20f, 20f),
            subtype = "Highlight",
            quads = listOf(14f, 14f, 18f, 14f, 14f, 18f, 18f, 18f),
        )

        assertEquals(listOf(1u), selectAnnotations(listOf(outsideLine, crossingLine, outsideQuad), 0, square).map { it.index })
    }

    @Test
    fun ellipseLassoSelectionUsesItsOutlineRatherThanItsBounds() {
        val circle = comment(0u, 0u, listOf(0f, 0f, 20f, 20f), subtype = "Circle")
        val center = listOf(Offset(9f, 9f), Offset(11f, 9f), Offset(11f, 11f), Offset(9f, 11f))
        val edge = listOf(Offset(19f, 9f), Offset(21f, 9f), Offset(21f, 11f), Offset(19f, 11f))

        assertTrue(selectAnnotations(listOf(circle), 0, center).isEmpty())
        assertEquals(listOf(0u), selectAnnotations(listOf(circle), 0, edge).map { it.index })
    }

    @Test
    fun vectorPointHitTestingIgnoresEmptySpaceInsideBounds() {
        val ink = comment(
            0u,
            0u,
            listOf(0f, 0f, 20f, 20f),
            subtype = "Ink",
            inkStrokes = listOf(listOf(14f, 14f, 18f, 18f)),
        )

        assertFalse(annotationContainsPoint(Offset(5f, 5f), ink))
        assertTrue(annotationContainsPoint(Offset(16f, 16f), ink))
        assertTrue(annotationContainsPoint(Offset(5f, 5f), ink, tolerance = 13f))
    }

    @Test
    fun groupMoveDeltaStaysInPagePointsAndRejectsCrossPageSamples() {
        val start = PagePoint(2, 100f, 200f)
        assertEquals(Offset(17f, -9f), lassoPageDelta(start, PagePoint(2, 117f, 191f)))
        assertNull(lassoPageDelta(start, PagePoint(3, 117f, 191f)))
    }

    @Test
    fun groupResizeScalesEveryRectFromTheSelectionTopLeft() {
        val bounds = Rect(10f, 20f, 50f, 60f)
        assertEquals(
            listOf(10f, 20f, 30f, 40f),
            scaleLassoRect(listOf(10f, 20f, 20f, 30f), bounds, Offset(2f, 2f)),
        )
        assertEquals(
            listOf(30f, 40f, 50f, 60f),
            scaleLassoRect(listOf(20f, 30f, 30f, 40f), bounds, Offset(2f, 2f)),
        )
        assertNull(scaleLassoRect(listOf(10f, 20f, 20f, 30f), bounds, Offset(Float.NaN, 2f)))
    }

    @Test
    fun lassoBoundaryMovesAndScalesWithItsSelection() {
        val path = listOf(Offset(10f, 20f), Offset(30f, 40f))
        val bounds = Rect(10f, 20f, 50f, 60f)

        assertEquals(listOf(Offset(15f, 18f), Offset(35f, 38f)), moveLassoPath(path, Offset(5f, -2f)))
        assertEquals(listOf(Offset(10f, 20f), Offset(50f, 60f)), scaleLassoPath(path, bounds, Offset(2f, 2f)))
    }

    @Test
    fun selectionBoundsIncludeEveryValidRect() {
        assertEquals(
            Rect(2f, 3f, 20f, 30f),
            lassoBounds(
                listOf(
                    comment(0u, 0u, listOf(5f, 6f, 10f, 12f)),
                    comment(0u, 1u, listOf(2f, 3f, 20f, 30f)),
                ),
            ),
        )
        assertNull(lassoBounds(listOf(comment(0u, 0u, listOf(1f, 2f, 1f, 10f)))))
    }

    @Test
    fun groupResizeRequiresOnlyEngineResizableUnlockedAnnotations() {
        assertTrue(isLassoResizable(listOf(comment(0u, 0u, listOf(0f, 0f, 10f, 10f), subtype = "Ink"))))
        assertFalse(isLassoResizable(listOf(comment(0u, 0u, listOf(0f, 0f, 10f, 10f), subtype = "Text"))))
        assertFalse(isLassoResizable(listOf(comment(0u, 0u, listOf(0f, 0f, 10f, 10f), subtype = "Square", locked = true))))
    }

    @Test
    fun staleIndexesResolveByUniqueAnnotationNameAndAmbiguousFallbackIsRejected() {
        val original = comment(page = 0u, index = 2u, rect = listOf(1f, 2f, 3f, 4f), name = "stable")
        val moved = original.copy(index = 0u, rect = listOf(8f, 9f, 10f, 11f))
        assertEquals(moved, resolveAnnotation(listOf(moved), original.annotationRef()))

        val unnamed = original.copy(name = null)
        val duplicates = listOf(unnamed, unnamed.copy(index = 3u))
        assertNull(resolveAnnotation(duplicates, unnamed.annotationRef().copy(index = 8u, rect = listOf(7f, 7f, 9f, 9f))))
    }

    @Test
    fun clipboardSupportIsLimitedToReconstructibleBasicAnnotations() {
        assertTrue(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "Text")))
        assertTrue(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "Square")))
        assertTrue(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "Circle")))
        assertTrue(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "FreeText")))
        assertFalse(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "Ink")))
        assertFalse(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "FreeText", kind = "Callout")))
        assertFalse(isLassoClipboardSupported(comment(0u, 0u, listOf(0f, 0f, 1f, 1f), subtype = "Text", fillSign = true)))
    }

    private fun comment(
        page: UInt,
        index: UInt,
        rect: List<Float>,
        name: String? = null,
        subtype: String = "Square",
        kind: String = "Rectangle",
        fillSign: Boolean = false,
        locked: Boolean = false,
        points: List<Float> = emptyList(),
        quads: List<Float> = emptyList(),
        inkStrokes: List<List<Float>> = emptyList(),
    ) = CommentInfo(
        page = page,
        index = index,
        subtype = subtype,
        kind = kind,
        author = null,
        contents = null,
        modified = null,
        rect = rect,
        color = null,
        name = name,
        replyTo = null,
        state = null,
        locked = locked,
        fillSign = fillSign,
        opacity = 1f,
        width = null,
        points = points,
        quads = quads,
        inkStrokes = inkStrokes,
    )
}
