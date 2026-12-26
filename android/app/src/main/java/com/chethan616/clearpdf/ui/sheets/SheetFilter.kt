package com.chethan616.clearpdf.ui.sheets

/**
 * One value a column of the table holds, and how many of its rows show it.
 */
internal class FilterValue(val text: String, val count: Int)

/**
 * What a cell of a column shows, as a filter reads it: the text it lists, the fill behind it and the
 * colour of its ink.
 */
internal class FilterCell(val text: String, val fill: UInt?, val ink: UInt)

/**
 * A colour a column really uses, and how many of its rows show it: the cell's fill, or the colour of
 * its text ([font]).
 */
internal class FilterColour(val rgb: UInt, val font: Boolean, val count: Int)

/**
 * A filter over a sheet's table, as Excel keeps one in the file: the range it covers, whose first
 * row holds the titles, the values each of its columns keeps, and the colour a column may keep
 * instead. The rows it leaves out are hidden, never removed, so clearing it shows them again.
 */
internal class SheetFilter(
    val headerRow: Int,
    val firstRow: Int,
    val lastRow: Int,
    val firstCol: Int,
    val lastCol: Int,
    /** The values each column keeps. A column that is absent keeps all of them. */
    val keep: Map<Int, Set<String>> = emptyMap(),
    /** The colour each column keeps, where a column is filtered by colour rather than by values. */
    val colour: Map<Int, FilterColour> = emptyMap(),
) {
    /** Whether the filter leaves anything out. */
    val active: Boolean get() = keep.isNotEmpty() || colour.isNotEmpty()

    /** Whether [col] keeps every one of its values. */
    fun keepsAll(col: Int): Boolean = keep[col] == null && colour[col] == null

    /** The values [col] keeps, or null for all of them. */
    fun kept(col: Int): Set<String>? = keep[col]

    /** The colour [col] keeps, or null when it keeps values instead. */
    fun colourOf(col: Int): FilterColour? = colour[col]

    /** The same filter with [col] keeping [values] (null: all of them); a colour on it goes. */
    fun keeping(col: Int, values: Set<String>?): SheetFilter =
        SheetFilter(headerRow, firstRow, lastRow, firstCol, lastCol, if (values == null) keep - col else keep + (col to values), colour - col)

    /** The same filter with [col] keeping [c]'s colour; the values it kept go. */
    fun byColour(col: Int, c: FilterColour): SheetFilter =
        SheetFilter(headerRow, firstRow, lastRow, firstCol, lastCol, keep - col, colour + (col to c))

    /** The same filter keeping everything: the sheet's own rows, shown again. */
    fun cleared(): SheetFilter = SheetFilter(headerRow, firstRow, lastRow, firstCol, lastCol)

    /** The columns, in table order. */
    val columns: IntRange get() = firstCol..lastCol
}

/** Which of two values comes first in a filter's list: numbers as numbers, the rest as text. */
internal fun compareFilterValues(a: String, b: String): Int {
    val na = filterNumber(a)
    val nb = filterNumber(b)
    if (na != null && nb != null) return na.compareTo(nb)
    // blank sorts after every value, as Excel puts it at the foot of the list
    if (a.isEmpty() != b.isEmpty()) return if (a.isEmpty()) 1 else -1
    return a.compareTo(b, ignoreCase = true)
}

/** [text] as a number when it is one, else null. */
internal fun filterNumber(text: String): Double? {
    val t = text.trim().removeSuffix("%").replace(",", "").trim()
    if (t.isEmpty()) return null
    return t.toDoubleOrNull()
}

/**
 * The values [col] holds between [firstRow] and [lastRow], counted, in the order a filter's list
 * shows them. [textOf] gives the text a cell shows.
 */
internal fun distinctValues(
    firstRow: Int,
    lastRow: Int,
    col: Int,
    textOf: (Int, Int) -> String,
): List<FilterValue> {
    val counts = LinkedHashMap<String, Int>()
    for (r in firstRow..lastRow) {
        val t = textOf(r, col)
        counts[t] = (counts[t] ?: 0) + 1
    }
    return counts.entries
        .map { FilterValue(it.key, it.value) }
        .sortedWith { a, b -> compareFilterValues(a.text, b.text) }
}

/**
 * The table a sheet's filter should cover, worked out from which cells hold anything, the way
 * Excel works out a block for its AutoFilter: the rows of one block run without a blank row between
 * them and its columns without a blank column between them. A title above the table, or a merged
 * banner over its headings, sits in a block of its own when a blank row separates it, and is skipped
 * when it does not: the header is the block's first row that holds more than one value, since a
 * single cell on a row of its own is a title, not headings.
 *
 * [seedRow] and [seedCol] are the chosen cell, when one is chosen: a table the user is standing in
 * is the one filtered, rather than the biggest block on the sheet. Null when the sheet holds no
 * table with data under its header.
 */
internal fun tableBlock(
    rows: Int,
    cols: Int,
    filled: (Int, Int) -> Boolean,
    seedRow: Int? = null,
    seedCol: Int? = null,
): SheetFilter? {
    if (rows < 2 || cols < 1) return null
    val seen = BooleanArray(rows * cols)
    val blocks = ArrayList<IntArray>()
    val queue = ArrayDeque<Int>()
    for (r in 0 until rows) {
        for (c in 0 until cols) {
            val start = r * cols + c
            if (seen[start] || !filled(r, c)) continue
            var top = r
            var bottom = r
            var left = c
            var right = c
            var count = 0
            seen[start] = true
            queue.addLast(start)
            while (queue.isNotEmpty()) {
                val at = queue.removeFirst()
                val ar = at / cols
                val ac = at % cols
                count++
                if (ar < top) top = ar
                if (ar > bottom) bottom = ar
                if (ac < left) left = ac
                if (ac > right) right = ac
                for (d in 0 until 4) {
                    val nr = ar + if (d == 0) -1 else if (d == 1) 1 else 0
                    val nc = ac + if (d == 2) -1 else if (d == 3) 1 else 0
                    if (nr < 0 || nr >= rows || nc < 0 || nc >= cols) continue
                    val next = nr * cols + nc
                    if (seen[next] || !filled(nr, nc)) continue
                    seen[next] = true
                    queue.addLast(next)
                }
            }
            blocks.add(intArrayOf(top, bottom, left, right, count))
        }
    }
    if (blocks.isEmpty()) return null
    fun inRow(block: IntArray, row: Int): Int {
        var n = 0
        for (c in block[2]..block[3]) if (filled(row, c)) n++
        return n
    }
    // a block with nothing under its first row is not a table
    val tables = blocks.filter { it[1] > it[0] }
    if (tables.isEmpty()) return null
    val chosen = if (seedRow != null && seedCol != null) {
        tables.firstOrNull { seedRow in it[0]..it[1] && seedCol in it[2]..it[3] }
    } else {
        null
    }
    val block = chosen ?: tables.maxWithOrNull(compareBy<IntArray> { it[4] }.thenByDescending { it[0] }) ?: return null
    var header = block[0]
    while (header < block[1] && inRow(block, header) <= 1 && inRow(block, header + 1) > 1) header++
    if (header >= block[1]) return null
    var left = block[3]
    var right = block[2]
    for (c in block[2]..block[3]) {
        var any = false
        for (r in header..block[1]) {
            if (filled(r, c)) {
                any = true
                break
            }
        }
        if (any) {
            if (c < left) left = c
            if (c > right) right = c
        }
    }
    if (left > right) return null
    return SheetFilter(header, header + 1, block[1], left, right)
}
