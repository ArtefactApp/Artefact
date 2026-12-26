package com.chethan616.clearpdf.ui.sheets

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What a filter's list holds: the values a column shows, counted and in order, and which of them a
 * column keeps. The grid and the engine both read the table through these, so they are checked
 * here rather than by eye on a phone.
 */
class SheetFilterTest {
    // a small table: row 0 titles, rows 1-4 data, columns 0-2
    private val table = listOf(
        listOf("Name", "Team", "Score"),
        listOf("Ada", "Blue", "90"),
        listOf("Bo", "Red", "70"),
        listOf("Cy", "Blue", "100"),
        listOf("Di", "", "80"),
    )

    private fun textOf(row: Int, col: Int): String = table[row][col]

    private fun filter() = SheetFilter(headerRow = 0, firstRow = 1, lastRow = 4, firstCol = 0, lastCol = 2)

    @Test
    fun aNewFilterKeepsEverything() {
        assertTrue(!filter().active)
        assertTrue(filter().keepsAll(1))
        assertEquals(null, filter().kept(1))
    }

    @Test
    fun aColumnKeepsOnlyItsTickedValues() {
        val f = filter().keeping(1, setOf("Blue"))
        assertTrue(f.active)
        assertEquals(setOf("Blue"), f.kept(1))
        assertTrue(f.keepsAll(0))
    }

    @Test
    fun nothingTickedKeepsNothing() {
        val f = filter().keeping(1, emptySet())
        assertTrue(f.active)
        assertEquals(emptySet<String>(), f.kept(1))
    }

    @Test
    fun untickingIsUndoneByKeepingEveryValue() {
        val f = filter().keeping(1, setOf("Blue")).keeping(1, null)
        assertTrue(!f.active)
        assertEquals(null, f.kept(1))
    }

    @Test
    fun aBlankIsAValueLikeAnyOther() {
        val f = filter().keeping(1, setOf(""))
        assertEquals(setOf(""), f.kept(1))
    }

    @Test
    fun clearingKeepsTheTableAndDropsTheCriteria() {
        val f = filter().keeping(1, setOf("Blue")).cleared()
        assertTrue(!f.active)
        assertEquals(0, f.headerRow)
        assertEquals(4, f.lastRow)
        assertEquals(0..2, f.columns)
    }

    @Test
    fun theListOfValuesIsCountedAndInOrder() {
        val values = distinctValues(1, 4, 1) { r, c -> textOf(r, c) }
        // the blank sorts to the foot of the list, where Excel puts its (Blanks) row
        assertEquals(listOf("Blue", "Red", ""), values.map { it.text })
        assertEquals(listOf(2, 1, 1), values.map { it.count })
    }

    @Test
    fun theListOfNumbersIsInNumberOrder() {
        val values = distinctValues(1, 4, 2) { r, c -> textOf(r, c) }
        // as text, "100" would come before "70"
        assertEquals(listOf("70", "80", "90", "100"), values.map { it.text })
    }

    @Test
    fun numbersWithThousandsSeparatorsAndPercentsAreNumbers() {
        assertEquals(1200.0, filterNumber("1,200")!!, 0.0)
        assertEquals(50.0, filterNumber("50%")!!, 0.0)
        assertEquals(null, filterNumber("Ada"))
        assertEquals(null, filterNumber(""))
    }

    @Test
    fun textSortsWithoutRegardToCase() {
        assertTrue(compareFilterValues("ada", "Bo") < 0)
        assertEquals(0, compareFilterValues("ADA", "ada"))
    }

    // ---- the table a filter covers: worked out from the cells, the way Excel works out a block

    /** A sheet as rows of text, "" being an empty cell. */
    private fun block(
        rows: List<List<String>>,
        seedRow: Int? = null,
        seedCol: Int? = null,
    ): SheetFilter? = tableBlock(rows.size, rows.maxOfOrNull { it.size } ?: 0, { r, c ->
        rows.getOrNull(r)?.getOrNull(c)?.isNotEmpty() == true
    }, seedRow, seedCol)

    private fun span(f: SheetFilter?): String? = f?.let {
        "${columnName(it.firstCol)}${it.headerRow + 1}:${columnName(it.lastCol)}${it.lastRow + 1}"
    }

    @Test
    fun aTableOnTheFirstRowIsTheWholeUsedRange() {
        val f = block(
            listOf(
                listOf("Name", "Team", "Score"),
                listOf("Ada", "Blue", "90"),
                listOf("Bo", "Red", "70"),
            ),
        )
        assertEquals("A1:C3", span(f))
        assertEquals(0, f!!.headerRow)
        assertEquals(1, f.firstRow)
        assertEquals(2, f.lastRow)
    }

    @Test
    fun aTitleRowAboveABlankRowIsNotTheTable() {
        val f = block(
            listOf(
                listOf("Sales report"),
                listOf(),
                listOf("Name", "Team", "Score"),
                listOf("Ada", "Blue", "90"),
                listOf("Bo", "Red", "70"),
            ),
        )
        assertEquals("A3:C5", span(f))
    }

    @Test
    fun aMergedBannerDirectlyOverTheHeadingsIsNotTheHeader() {
        // a merged banner reaches the sheet as one value in its first cell, on the row above the headings
        val f = block(
            listOf(
                listOf("Call quality - December"),
                listOf("Name", "Team", "Score"),
                listOf("Ada", "Blue", "90"),
                listOf("Bo", "Red", "70"),
            ),
        )
        assertEquals("A2:C4", span(f))
        assertEquals(1, f!!.headerRow)
    }

    @Test
    fun aTableStartingAtB3IsFoundWhereItSits() {
        val f = block(
            listOf(
                listOf(),
                listOf(),
                listOf("", "Name", "Team", "Score"),
                listOf("", "Ada", "Blue", "90"),
                listOf("", "Bo", "Red", "70"),
            ),
        )
        assertEquals("B3:D5", span(f))
    }

    @Test
    fun theChosenCellsTableWinsOverABiggerOne() {
        val rows = listOf(
            listOf("Name", "Team", "Score"),
            listOf("Ada", "Blue", "90"),
            listOf("Bo", "Red", "70"),
            listOf(),
            listOf("Code", "Value"),
            listOf("x", "1"),
        )
        // without a chosen cell the bigger block wins
        assertEquals("A1:C3", span(block(rows)))
        // standing in the smaller table, that is the one filtered
        assertEquals("A5:B6", span(block(rows, seedRow = 5, seedCol = 0)))
    }

    @Test
    fun aSingleColumnTableIsStillATable() {
        assertEquals("A1:A2", span(block(listOf(listOf("Name"), listOf("Ada")))))
    }

    @Test
    fun aSheetWithOnlyHeadingsHasNoTable() {
        assertEquals(null, block(listOf(listOf("Name", "Team"))))
        assertEquals(null, block(emptyList()))
    }
}
