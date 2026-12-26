package com.chethan616.clearpdf.ui.sheets

import android.graphics.Bitmap
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.core.*
import com.chethan616.clearpdf.engine.Engine
import com.chethan616.clearpdf.ui.PdfcraftTheme
import com.chethan616.clearpdf.ui.ThemeChoice
import com.chethan616.clearpdf.ui.theme.ClearTheme
import java.io.File
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Renders the sheet screen with the filter on it, on the JVM, and writes the pictures to
 * `$SHOT_DIR` (or `build/screenshots`): the sheet, the filter's arrows, the panel a column's arrow
 * opens (with its search and its colours), and the sheet after a value or a colour is picked.
 *
 * The engine is the repo's own test seam (a [MobileSession] over the sample workbook below), so the
 * drawing, the panel and the overlay portal are the app's own composables, pixel for pixel; only
 * the workbook behind them is made up.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w400dp-h900dp-mdpi", application = android.app.Application::class)
class FilterScreensTest {
    @get:Rule val ui = createEmptyComposeRule()

    /**
     * One sheet of the made-up workbook: its name, its headings, the rows under them, and where the
     * table sits (a title row above the headings, a table that starts in column B).
     */
    private class SampleSheet(
        val name: String,
        val head: List<String>,
        val rows: List<List<String>>,
        val originRow: Int = 0,
        val originCol: Int = 0,
        /** A title in A1, above the table: what a report's banner holds. */
        val title: String? = null,
    ) {
        /** What the cell at sheet row [r], column [c] holds, as the grid numbers them. */
        fun text(r: Int, c: Int): String {
            if (title != null && r == 0 && c == 0 && (originRow > 0 || originCol > 0)) return title
            if (r < originRow || c < originCol) return ""
            val dr = r - originRow
            val dc = c - originCol
            return if (dr == 0) head.getOrNull(dc).orEmpty() else rows.getOrNull(dr - 1)?.getOrNull(dc).orEmpty()
        }

        val height: Int get() = rows.size + originRow + 1
        val width: Int get() = head.size + originCol
    }

    /**
     * The repo's own test seam: a [MobileSession] over a made-up workbook, as many sheets as the
     * test gives it. A budget of eight rows with the cities coloured, unless another workbook is
     * given in its place (the order numbers the search tests filter on, the shape of his own file,
     * a table that starts under a title row at B3).
     */
    private class SampleSession(vararg given: SampleSheet, private val rowHeight: Float = 30f) : MobileSession(NoHandle) {
        val books: List<SampleSheet> = if (given.isEmpty()) listOf(budget()) else given.toList()

        /** Rows each sheet's filter took out, as the engine would hide them. */
        private val takenOut = HashMap<Int, Set<Int>>()

        /** The criteria a sheet's filter holds, by column: the values it keeps and whether it keeps blanks. */
        private val criteria = HashMap<Int, MutableMap<Int, Pair<Set<String>, Boolean>>>()

        /** What the sheet shows with every criterion it holds: a row goes when one criterion leaves it out. */
        private fun applyCriteria(sheet: Int) {
            val b = book(sheet)
            val held = criteria[sheet].orEmpty()
            if (held.isEmpty()) {
                takenOut[sheet] = emptySet()
                return
            }
            takenOut[sheet] = (b.originRow + 1 until b.height)
                .filter { r ->
                    held.any { (col, crit) ->
                        val text = b.text(r, col)
                        if (text.isEmpty()) !crit.second else text !in crit.first
                    }
                }
                .toSet()
        }

        fun hidden(sheet: Int): Set<Int> = takenOut[sheet] ?: emptySet()
        val hidden: Set<Int> get() = hidden(0)

        /** The range the last `data.filter` asked for, as the app wrote it: `A1:C9`. */
        var lastFilterRange: String? = null

        private fun book(sheet: Int): SampleSheet = books[sheet]

        private fun fillAt(sheet: Int, row: Int, col: Int): UInt? = when {
            row == book(sheet).originRow -> if (col < book(sheet).width) 0xFFF1F3F5u else null
            col != book(sheet).originCol + 1 -> null
            book(sheet).text(row, col) == "Cairo" -> 0xFFC9F2D0u
            book(sheet).text(row, col) == "Giza" -> 0xFFFFF2A8u
            else -> null
        }

        private fun inkAt(sheet: Int, row: Int, col: Int): UInt = when {
            row == book(sheet).originRow -> 0xFF1C1C1Eu
            col == book(sheet).originCol + 1 && book(sheet).text(row, col) == "Giza" -> 0xFF2C6DB5u
            else -> 0xFF141416u
        }

        override fun sheets(doc: ULong): List<SheetInfo> = books.map { b ->
            SheetInfo(b.name, b.height.toUInt(), b.width.toUInt(), 0u, 0u, true, false, null)
        }

        override fun sheetAxes(doc: ULong, sheet: UInt, row0: UInt, rows: UInt, col0: UInt, cols: UInt): SheetAxes =
            SheetAxes(
                List(cols.toInt()) { 130f },
                // a hidden row takes no height, as the engine reports it
                List(rows.toInt()) { if (row0.toInt() + it in hidden(sheet.toInt())) 0f else rowHeight },
            )

        override fun sheetMerges(doc: ULong, sheet: UInt): List<CellSpan> = emptyList()

        override fun sheetPictures(doc: ULong, sheet: UInt): List<SheetPicture> = emptyList()

        override fun sheetCharts(doc: ULong, sheet: UInt): List<SheetChart> = emptyList()

        override fun sheetAutofilter(doc: ULong, sheet: UInt): SheetFilterInfo? = null

        override fun sheetCommand(doc: ULong, sheet: UInt, area: CellSpan, command: String, paramsJson: String): String {
            val s = sheet.toInt()
            val b = book(s)
            if (command == "data.filter") {
                lastFilterRange = JSONObject(paramsJson).optString("range").ifEmpty { null }
                // the engine's `data.filter` toggles: on a sheet that already has a filter it takes it
                // off and every row it hid comes back
                criteria.remove(s)
                takenOut[s] = emptySet()
                return "{}"
            }
            if (command == "data.filterBy") {
                val p = JSONObject(paramsJson)
                val letter = p.optString("column")
                val col = letter.fold(0) { acc, ch -> acc * 26 + (ch - 'A' + 1) } - 1
                val held = criteria.getOrPut(s) { HashMap() }
                if (p.optBoolean("clear", false)) {
                    held.remove(col)
                } else {
                    val values = p.optJSONArray("values")?.let { a -> List(a.length()) { a.getString(it) }.toSet() }.orEmpty()
                    held[col] = values to p.optBoolean("blanks", false)
                }
                applyCriteria(s)
            }
            return "{}"
        }

        override fun cellValidation(doc: ULong, sheet: UInt, row: UInt, col: UInt): CellValidation? =
            if (col == 1u && row >= 1u) {
                CellValidation(
                    kind = "list",
                    options = listOf("Cairo", "Giza"),
                    allowBlank = true,
                    dropdown = true,
                    inputTitle = "City",
                    inputMessage = "",
                    showInput = false,
                    errorTitle = "Pick a city",
                    errorMessage = "Pick Cairo or Giza.",
                    errorStyle = "stop",
                    showError = true,
                    formula = "\"Cairo,Giza\"",
                )
            } else {
                null
            }

        override fun sheetFilterByColour(doc: ULong, sheet: UInt, area: CellSpan, col: UInt, rgb: UInt, font: Boolean) {
            val s = sheet.toInt()
            val b = book(s)
            val c = col.toInt()
            criteria.remove(s)
            takenOut[s] = (b.originRow + 1 until b.height)
                .filter { r -> (if (font) inkAt(s, r, c) else fillAt(s, r, c)) != rgb }
                .toSet()
        }

        override fun sheetCells(doc: ULong, sheet: UInt, row0: UInt, rows: UInt, col0: UInt, cols: UInt): List<CellView> {
            val s = sheet.toInt()
            val b = book(s)
            val out = ArrayList<CellView>()
            for (r in row0.toInt() until row0.toInt() + rows.toInt()) {
                if (r in hidden(s)) continue
                for (c in col0.toInt() until col0.toInt() + cols.toInt()) {
                    val text = b.text(r, c)
                    if (text.isEmpty()) continue
                    out += cell(s, r, c, text)
                }
            }
            return out
        }

        private val noEdge = CellEdge(0u.toUByte(), 0u, 0u.toUByte())

        private fun cell(sheet: Int, row: Int, col: Int, text: String) = CellView(
            row = row.toUInt(),
            col = col.toUInt(),
            text = text,
            fill = fillAt(sheet, row, col),
            ink = inkAt(sheet, row, col),
            bold = row == book(sheet).originRow,
            italic = false,
            underline = false,
            strike = false,
            size = 11f,
            align = "l",
            valign = "c",
            wrap = false,
            face = 0u.toUByte(),
            indent = 0u.toUByte(),
            rotation = 0,
            bar = 0f,
            barColor = 0u,
            link = null,
            left = noEdge,
            top = noEdge,
            right = noEdge,
            bottom = noEdge,
        )

        companion object {
            /** A small budget: a header row and eight rows, three columns, the cities coloured. */
            fun budget() = SampleSheet(
                "Budget",
                listOf("Product", "City", "Amount"),
                listOf(
                    listOf("Laptop", "Cairo", "1,200"),
                    listOf("Phone", "Giza", "800"),
                    listOf("Monitor", "Cairo", "450"),
                    listOf("Keyboard", "Cairo", "120"),
                    listOf("Chair", "Giza", "900"),
                    listOf("Desk", "Giza", "1,500"),
                    listOf("Lamp", "Cairo", "60"),
                    listOf("Shelf", "Giza", "300"),
                ),
            )
        }
    }
    private fun shoot(activity: ComponentActivity, name: String) {
        ui.waitForIdle()
        val dir = File(System.getenv("SHOT_DIR") ?: "build/screenshots").apply { mkdirs() }
        val bitmap = runCatching { ui.onRoot().captureToImage().asAndroidBitmap() }.getOrElse {
            val view = activity.window.decorView
            Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888).also { b ->
                view.draw(android.graphics.Canvas(b))
            }
        }
        val file = File(dir, name)
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        println("shot ${file.absolutePath} ${bitmap.width}x${bitmap.height}")
    }

    /** The sheet screen with the filter's panel on column B, as the app composes it. */
    private fun sheetWithPanel(session: SampleSession): Triple<SheetGridState, ComponentActivity, (Int?) -> Unit> {
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
        }
        val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        var panelCol by mutableStateOf<Int?>(null)
        // where the panel hangs: under the header of column B, as the arrow there opens it
        val anchor = Rect(200f, 46f, 320f, 66f)
        activity.setContent {
            val scope = androidx.compose.runtime.rememberCoroutineScope()
            // the app's own overlay portal: a menu or a sheet is composed here and drawn by the
            // layer at the end of the box, as ClearApp draws them
            val overlays = androidx.compose.runtime.remember { com.chethan616.clearpdf.ui.glass.GlassOverlayHost() }
            ClearTheme(ThemeChoice.Light) {
                PdfcraftTheme {
                    androidx.compose.runtime.CompositionLocalProvider(
                        com.chethan616.clearpdf.ui.glass.LocalGlassOverlayHost provides overlays,
                    ) {
                        Box(Modifier.fillMaxSize()) {
                            SheetGrid(grid, Modifier.fillMaxSize())
                            panelCol?.let { col ->
                                SheetFilterPanel(
                                    grid, col, anchor,
                                    onApply = { next -> scope.launch { grid.applyFilter(next) } },
                                    onSort = {},
                                    onColour = { c, colour -> scope.launch { grid.filterByColour(c, colour) } },
                                    onDismiss = { panelCol = null },
                                )
                            }
                            com.chethan616.clearpdf.ui.glass.GlassOverlayLayer(overlays, Modifier.fillMaxSize())
                        }
                    }
                }
            }
        }
        return Triple(grid, activity) { col -> panelCol = col }
    }

    @Test fun theFilterOnASheet() {
        val session = SampleSession()
        val (grid, activity, setPanel) = sheetWithPanel(session)

        shoot(activity, "01-sheet-filter-off.png")

        ui.runOnIdle { grid.filtering = true }
        shoot(activity, "02-filter-arrows-on.png")

        ui.runOnIdle { setPanel(1) }
        shoot(activity, "03-filter-panel-city.png")

        ui.runOnIdle { setPanel(null) }
        runBlocking {
            grid.applyFilter(grid.filter?.keeping(1, setOf("Cairo")))
            grid.loadLayout()
        }
        shoot(activity, "04-filtered-cairo-only.png")
    }

    @Test fun theListDropdown() {
        val session = SampleSession()
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
            // the chosen cell's list, read through the bridge as the app reads it, and the cell's own
            // text, so the menu marks the option the cell holds
            grid.active = CellSpan(2u, 1u, 2u, 1u)
            grid.loadValidation()
            grid.readColumn(1)
        }
        val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        // the menu hangs under the chosen cell, as the arrow there opens it
        val anchor = Rect(200f, 142f, 260f, 162f)
        activity.setContent {
            val overlays = androidx.compose.runtime.remember { com.chethan616.clearpdf.ui.glass.GlassOverlayHost() }
            ClearTheme(ThemeChoice.Light) {
                PdfcraftTheme {
                    androidx.compose.runtime.CompositionLocalProvider(
                        com.chethan616.clearpdf.ui.glass.LocalGlassOverlayHost provides overlays,
                    ) {
                        Box(Modifier.fillMaxSize()) {
                            SheetGrid(grid, Modifier.fillMaxSize())
                            CellListMenu(
                                options = grid.validation?.options ?: listOf("Cairo", "Giza"),
                                current = grid.columnText(1, 2),
                                anchor = anchor,
                                onPick = {},
                                onDismiss = {},
                            )
                            com.chethan616.clearpdf.ui.glass.GlassOverlayLayer(overlays, Modifier.fillMaxSize())
                        }
                    }
                }
            }
        }
        ui.runOnIdle { grid.choose(CellSpan(2u, 1u, 2u, 1u)) }
        shoot(activity, "08-list-dropdown.png")
    }

    @Test fun theSearchAndTheColours() {
        val session = SampleSession()
        val (grid, activity, setPanel) = sheetWithPanel(session)

        ui.runOnIdle {
            grid.filtering = true
            setPanel(1)
        }
        shoot(activity, "05-panel-search-and-colours.png")

        // typing narrows the list of values under the search
        ui.onNodeWithTag("sheet_filter_search").performTextInput("ca")
        shoot(activity, "06-panel-search-typed.png")

        // picking a colour: only the rows whose cell is that colour stay
        ui.runOnIdle { setPanel(null) }
        runBlocking {
            grid.filterByColour(1, FilterColour(0xFFFFF2A8u, font = false, count = 4))
            grid.loadLayout()
        }
        shoot(activity, "07-filtered-by-fill-colour.png")
    }

    /** A column of order numbers, as a shop's sheet holds them: the column the bug was reported on. */
    private fun orders() = SampleSession(
        SampleSheet(
            "Orders",
            listOf("Order", "Customer"),
            listOf(
                listOf("1001", "Ada"),
                listOf("1002", "Bo"),
                listOf("1003", "Cy"),
                listOf("1004", "Di"),
                listOf("1005", "Ed"),
            ),
        ),
    )

    /**
     * What a phone user does to a column filter: type an order into the search, tick the order the
     * list shows, and expect the table to keep that order's row and hide the others. The ticks are
     * read by the engine through [SampleSession.hidden], so this checks the whole path: the search
     * narrowing the list, the tick landing on the searched value, and the value reaching the engine.
     */
    @Test fun searchingForAnOrderAndTickingItFiltersToIt() {
        val session = orders()
        val (grid, activity, setPanel) = sheetWithPanel(session)
        ui.runOnIdle {
            grid.filtering = true
            setPanel(0)
        }
        ui.waitForIdle()

        ui.onNodeWithTag("sheet_filter_search").performTextInput("1001")
        ui.waitForIdle()

        // the list under the search holds the one order; ticking it is what keeps it
        ui.onAllNodesWithText("1001").onLast().performClick()
        ui.waitForIdle()

        assertEquals(
            "ticking a searched order keeps its row and hides the other four",
            setOf(2, 3, 4, 5),
            session.hidden,
        )
        // the sheet as the app shows it once the filter lands: the hidden rows are gone
        runBlocking { grid.loadLayout() }
        ui.waitForIdle()
        shoot(activity, "09-search-and-tick.png")
    }

    /** After a search, "select all" is the values the search shows, not every value in the column. */
    @Test fun selectAllAfterASearchKeepsTheValuesTheSearchShows() {
        val session = orders()
        val (grid, activity, setPanel) = sheetWithPanel(session)
        ui.runOnIdle {
            grid.filtering = true
            setPanel(0)
        }
        ui.waitForIdle()

        ui.onNodeWithTag("sheet_filter_search").performTextInput("1001")
        ui.waitForIdle()
        val label = activity.getString(R.string.sheet_filter_select_matching, "1001")
        ui.onNodeWithText(label).performClick()
        ui.waitForIdle()

        assertEquals(
            "the matching order stays and the rest are hidden",
            setOf(2, 3, 4, 5),
            session.hidden,
        )
    }

    /** Clearing the search puts the whole list back without changing what was ticked. */
    @Test fun clearingTheSearchKeepsWhatWasTicked() {
        val session = orders()
        val (grid, activity, setPanel) = sheetWithPanel(session)
        ui.runOnIdle {
            grid.filtering = true
            setPanel(0)
        }
        ui.waitForIdle()

        ui.onNodeWithTag("sheet_filter_search").performTextInput("1001")
        ui.waitForIdle()
        ui.onAllNodesWithText("1001").onLast().performClick()
        ui.waitForIdle()

        ui.onNodeWithContentDescription(activity.getString(R.string.sheet_filter_search_clear)).performClick()
        ui.waitForIdle()

        assertEquals(
            "the tick on 1001 is still what the column keeps after the search is cleared",
            setOf(2, 3, 4, 5),
            session.hidden,
        )
    }
    /**
     * A table under a title row, starting at B3: the filter finds the headings where they are, not
     * on row 1, and covers the table's own columns.
     */
    @Test fun theFilterFindsATableUnderATitleRowStartingAtB3() {
        val session = SampleSession(
            SampleSheet(
                "Report",
                listOf("Order", "Customer", "Amount"),
                listOf(listOf("1001", "Ada", "10"), listOf("1002", "Bo", "20"), listOf("1003", "Cy", "30")),
                originRow = 2,
                originCol = 1,
                title = "Sales report",
            ),
        )
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
            assertEquals("the headings are row 3, the data rows 4 to 6, the columns B to D", "B3:D6", run {
                grid.startFiltering()
                session.lastFilterRange
            })
            grid.applyFilter(grid.filter?.keeping(1, setOf("1002")))
            grid.loadLayout()
        }
        assertEquals("keeping 1002 hides the other two orders", setOf(3, 5), session.hidden)
    }

    /** A title in the cell directly above the headings, with no blank row between them, is not the header. */
    @Test fun aTitleDirectlyAboveTheHeadingsIsNotTheHeader() {
        val session = SampleSession(
            SampleSheet(
                "Report",
                listOf("Order", "Customer"),
                listOf(listOf("1001", "Ada"), listOf("1002", "Bo")),
                originRow = 1,
                title = "Orders",
            ),
        )
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
            grid.startFiltering()
        }
        assertEquals("the headings are row 2, the data rows 3 and 4", "A2:B4", session.lastFilterRange)
    }

    /**
     * The shape of the workbook he sent: five sheets, the headings on row 1, 30 to 66 columns and 10
     * to 106 rows, the first sheet's column A empty in its data rows. Each sheet's filter has to
     * take a value and hide the rows that are not it, and clearing it has to bring them back.
     */
    @Test fun everySheetOfHisWorkbookFiltersAndClears() {
        fun sheet(name: String, cols: Int, rows: Int, emptyFirstColumn: Boolean = false) = SampleSheet(
            name,
            List(cols) { "Heading ${'A' + (it % 26)}${it / 26 + 1}" },
            List(rows) { r -> List(cols) { c -> if (emptyFirstColumn && c == 0) "" else "v${r % 7}" } },
        )
        val session = SampleSession(
            sheet("Inbound", 66, 50, emptyFirstColumn = true),
            sheet("CDM", 30, 9),
            sheet("OB Sales", 34, 43),
            sheet("OB Survey", 30, 105),
            sheet("WhatsApp", 40, 18),
        )
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            for (i in session.books.indices) {
                grid.show(i)
                grid.loadLayout()
                assertTrue("sheet ${session.books[i].name} has a table to filter", grid.startFiltering())
                assertEquals(
                    "sheet ${session.books[i].name}: the filter covers the whole table",
                    "A1:${columnName(session.books[i].width - 1)}${session.books[i].height}",
                    session.lastFilterRange,
                )
                grid.applyFilter(grid.filter?.keeping(1, setOf("v1")))
                grid.loadLayout()
                val rows = session.books[i].rows.size
                // the value of the data row at grid row r is "v" + (r - 1) % 7: keeping v1 hides the rest
                val expected = (1..rows).filter { (it - 1) % 7 != 1 }.toSet()
                val hidden = session.hidden(i)
                assertTrue("sheet ${session.books[i].name}: the rows that are not v1 are hidden", hidden.isNotEmpty())
                assertEquals("sheet ${session.books[i].name}: only the v1 rows are left", expected, hidden)
                grid.applyFilter(grid.filter?.cleared())
                grid.loadLayout()
                assertEquals("sheet ${session.books[i].name}: clearing brings every row back", emptySet<Int>(), session.hidden(i))
            }
        }
    }

    /**
     * The filter's arrows on a phone-width, phone-density canvas: a 30-column sheet with 15pt rows,
     * which is the shape that showed no arrows at all on his workbook.
     */
    @Test
    @Config(sdk = [35], qualifiers = "w393dp-h852dp-xxhdpi", application = android.app.Application::class)
    fun theArrowsShowOnAPhoneCanvas() {
        val session = SampleSession(
            SampleSheet("Inbound", List(30) { "Heading ${it + 1}" }, List(20) { r -> List(30) { c -> "v${(r + c) % 5}" } }),
            rowHeight = 14.4f,
        )
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
        }
        val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        activity.setContent {
            ClearTheme(ThemeChoice.Light) { PdfcraftTheme { Box(Modifier.fillMaxSize()) { SheetGrid(grid, Modifier.fillMaxSize()) } } }
        }
        ui.runOnIdle { grid.filtering = true }
        ui.waitForIdle()

        val l = grid.layout
        assertNotNull("the sheet is laid out", l)
        val px = activity.resources.displayMetrics.density
        val box = filterArrowBox(l!!, grid, px * grid.scale, px, 0, grid.filter!!.headerRow)
        assertNotNull("the heading row shows a filter arrow on a phone", box)
        assertTrue("the arrow is big enough to see and press: ${box!!.height / px}dp", box.height >= 11f * px)
        shoot(activity, "10-arrows-on-a-phone.png")
    }

    /** A sheet scrolled past its heading row: switching the filter on brings the arrows into sight. */
    @Test
    fun theHeadingRowComesIntoViewWhenTheFilterGoesOn() {
        val session = SampleSession(
            SampleSheet("Long", listOf("Order", "Customer"), List(200) { listOf("10${it}", "name ${it}") }),
        )
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
        }
        val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        activity.setContent {
            ClearTheme(ThemeChoice.Light) { PdfcraftTheme { Box(Modifier.fillMaxSize()) { SheetGrid(grid, Modifier.fillMaxSize()) } } }
        }
        ui.runOnIdle {
            grid.pan = Offset(0f, -3000f)
            grid.filtering = true
        }
        ui.waitForIdle()
        assertEquals("the heading row is back at the top of the sheet", 0f, grid.pan.y, 0.5f)
    }

    /**
     * The arrow on a short row, zoomed out, on the densities phones really use: it used to be 62% of
     * the cell, so a 12pt row gave 7.4dp and the arrow was dropped, which is how a whole workbook
     * came to show no arrows at all.
     */
    @Test
    fun theArrowSurvivesAShortRowAndAZoomedOutSheet() {
        val session = SampleSession(
            SampleSheet("Inbound", List(12) { "Heading ${it + 1}" }, List(6) { r -> List(12) { c -> "v${(r + c) % 3}" } }),
            rowHeight = 12f,
        )
        val engine = Engine::class.java.getDeclaredConstructor(MobileSession::class.java).apply { isAccessible = true }.newInstance(session)
        val grid = SheetGridState(engine, 1u)
        runBlocking {
            grid.loadSheets()
            grid.loadLayout()
        }
        val l = grid.layout!!
        for (density in listOf(2f, 2.75f, 3f, 3.5f)) {
            for (scale in listOf(1f, 0.8f, 0.6f)) {
                val box = filterArrowBox(l, grid, density * scale, density, 0, grid.filter!!.headerRow)
                assertNotNull("an arrow at density $density, zoom $scale", box)
                assertTrue(
                    "the arrow is there at density $density, zoom $scale: ${box!!.height / density}dp",
                    box.height >= 5f * density,
                )
            }
        }
    }
}
