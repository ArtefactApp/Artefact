package com.chethan616.clearpdf.ui.home

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DeskResizeTest {
    @Test fun aCardWiderThanALaneAndAHalfSpansTheRow() {
        // density 1: px are dp; lanes 178 wide
        assertEquals(CardSize(wide = true, minHeightDp = 200), cardSizeAfterResize(300f, 198f, 178f, 1f))
        assertEquals(CardSize(wide = false, minHeightDp = 248), cardSizeAfterResize(200f, 250f, 178f, 1f))
        assertNull(cardSizeAfterResize(178f, 60f, 178f, 1f))
    }

    @Test fun edgesAreHeldWithinReachOnlyNearTheCard() {
        val card = Rect(100f, 100f, 300f, 300f)
        assertEquals(EdgeRight, resizeEdges(Offset(310f, 200f), card, 24f))
        assertEquals(EdgeRight or EdgeBottom, resizeEdges(Offset(295f, 295f), card, 24f))
        assertEquals(0, resizeEdges(Offset(200f, 200f), card, 24f))
        assertEquals(0, resizeEdges(Offset(400f, 200f), card, 24f))
    }

    @Test fun draggedEdgesStayWithinTheSizesAllowed() {
        val card = Rect(0f, 0f, 100f, 100f)
        val min = Size(80f, 80f)
        val max = Size(300f, 400f)
        assertEquals(Rect(0f, 0f, 150f, 100f), dragEdges(card, EdgeRight, Offset(50f, 0f), min, max))
        assertEquals(Rect(0f, 0f, 300f, 100f), dragEdges(card, EdgeRight, Offset(900f, 0f), min, max))
        assertEquals(Rect(20f, 0f, 100f, 100f), dragEdges(card, EdgeLeft, Offset(90f, 0f), min, max))
        assertEquals(Rect(0f, 0f, 100f, 160f), dragEdges(card, EdgeBottom, Offset(5f, 60f), min, max))
    }

    @Test fun aResizedCardStaysOnScreen() {
        // an edge stops at the margin; a pinched card slides back in whole
        assertEquals(Rect(16f, 0f, 200f, 100f), keepAcross(Rect(-40f, 0f, 200f, 100f), 16f, 1064f, EdgeLeft))
        assertEquals(Rect(16f, 0f, 256f, 100f), keepAcross(Rect(-40f, 0f, 200f, 100f), 16f, 1064f, 0))
        assertEquals(Rect(824f, 0f, 1064f, 100f), keepAcross(Rect(900f, 0f, 1140f, 100f), 16f, 1064f, 0))
    }

    @Test fun aCardGrowsFromItsOwnPlaceAndARightHandCardGrowsLeft() {
        val r = DeskResize()
        r.begin("a", Rect(0f, 0f, 200f, 100f))
        r.live = Rect(-500f, -500f, -200f, -350f) // 300 x 150 wherever the fingers left it
        assertEquals(Rect(16f, 40f, 316f, 190f), r.drawnAt(Rect(16f, 40f, 266f, 140f), 540f))
        assertEquals(Rect(764f, 40f, 1064f, 190f), r.drawnAt(Rect(814f, 40f, 1064f, 140f), 540f))
    }

    @Test fun onlyTheSizesOfDeletedCardsAreDropped() {
        val size = CardSize(wide = true, minHeightDp = 200)
        val sizes = listOf("n-a", "p-a", "n-gone", "p-gone", "f-a", "f-gone", "d-content://a", "d-content://gone", "files", "recent").associateWith { size }
        assertEquals(
            setOf("n-a", "p-a", "f-a", "d-content://a", "files", "recent"),
            keptCardSizes(sizes, notes = setOf("a"), folders = setOf("a"), docs = setOf("content://a")).keys,
        )
    }
}
