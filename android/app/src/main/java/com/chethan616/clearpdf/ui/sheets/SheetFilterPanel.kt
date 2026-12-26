package com.chethan616.clearpdf.ui.sheets

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.ui.LucideIcons
import com.chethan616.clearpdf.ui.glass.GlassIcon
import com.chethan616.clearpdf.ui.glass.GlassMenuItem
import com.chethan616.clearpdf.ui.glass.GlassMenuLayout
import com.chethan616.clearpdf.ui.glass.GlassTextField
import com.chethan616.clearpdf.ui.glass.LocalGlassInk
import com.chethan616.clearpdf.ui.glass.MenuRows
import com.chethan616.clearpdf.ui.glass.MenuSectionLabel
import com.chethan616.clearpdf.ui.glass.pressable
import com.chethan616.clearpdf.ui.theme.ClearType

/**
 * A column's filter, as a spreadsheet shows it: a search over the values, the two ways to order the
 * rows, every value the column holds with its tick, the colours the column really uses, and the way
 * to take the filter off.
 *
 * A tick is what the column keeps, and it takes effect at once: the rows whose value is not ticked
 * are hidden in the sheet, and shown again when their value is ticked. Nothing ticked is no filter
 * at all, and so is every value ticked. Typing in the search narrows the list as it is typed; the
 * ticks it does not show are left as they are, and "select all" then means the values the search
 * shows.
 *
 * A tick has to mean "keep": with the other reading — everything ticked until it is taken off —
 * typing an order number into the search and tapping the one row it shows takes that order *out*
 * of the table, which is the opposite of what the search was for.
 */
@Composable
internal fun SheetFilterPanel(
    state: SheetGridState,
    col: Int,
    anchor: Rect,
    onApply: (SheetFilter?) -> Unit,
    onSort: (Boolean) -> Unit,
    onColour: (Int, FilterColour) -> Unit,
    onDismiss: () -> Unit,
) {
    val filter = state.filter ?: return
    var values by remember(col) { mutableStateOf<List<FilterValue>?>(null) }
    var colours by remember(col) { mutableStateOf<List<FilterColour>>(emptyList()) }
    var query by remember(col) { mutableStateOf("") }
    LaunchedEffect(col, filter.firstRow, filter.lastRow, state.current) {
        state.readColumn(col)
        values = distinctValues(filter.firstRow, filter.lastRow, col) { r, c -> state.columnText(c, r) }
        colours = state.columnColours(col, filter.firstRow, filter.lastRow)
    }
    val ink = LocalGlassInk.current
    val kept = filter.kept(col)
    val chosen = filter.colourOf(col)
    val all = values
    val wanted = query.trim()
    val matching = all?.filter { wanted.isEmpty() || it.text.contains(wanted, ignoreCase = true) }
    fun ticked(text: String) = kept?.contains(text) == true
    val everyMatchTicked = matching != null && matching.isNotEmpty() && matching.all { ticked(it.text) }

    // what the column keeps, after a tick or an untick: nothing ticked, or every value ticked, is
    // no filter on the column at all (an empty value list would mean "keep only the blanks")
    fun keep(next: Set<String>?) {
        val now = state.filter ?: return
        val every = next == null || next.isEmpty() || (all != null && all.all { it.text in next })
        onApply(now.keeping(col, if (every) null else next))
    }
    // the "select all" row: with a search it is the values the search shows that it ticks or unticks
    fun toggleAll() {
        val now = state.filter ?: return
        val list = matching ?: return
        val base = now.kept(col).orEmpty().toMutableSet()
        if (everyMatchTicked) list.forEach { base.remove(it.text) } else list.forEach { base.add(it.text) }
        keep(base)
    }

    GlassMenuLayout(anchor, onDismiss, width = 292.dp, maxHeight = 640.dp) {
        // the search: typing narrows the list under it as it is typed
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlassIcon(LucideIcons.Search, null, Modifier.size(18.dp), tint = ink.copy(alpha = 0.5f))
            GlassTextField(
                query, { query = it }, stringResource(R.string.sheet_filter_search),
                Modifier.weight(1f).padding(start = 8.dp).testTag("sheet_filter_search"),
            )
            if (query.isNotEmpty()) {
                Box(
                    Modifier.size(30.dp).pressable({ query = "" }),
                    contentAlignment = Alignment.Center,
                ) { GlassIcon(LucideIcons.X, stringResource(R.string.sheet_filter_search_clear), Modifier.size(16.dp)) }
            }
        }
        Text(
            stringResource(R.string.sheet_filter_of, columnName(col)),
            style = ClearType.Caption, color = ink.copy(alpha = 0.62f), maxLines = 1, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        MenuRows(
            buildList {
                add(
                    GlassMenuItem(
                        stringResource(R.string.sheet_filter_sort_asc), LucideIcons.ArrowDownWideNarrow,
                        section = stringResource(R.string.sheet_filter_order),
                    ) { onSort(true); onDismiss() },
                )
                add(
                    GlassMenuItem(stringResource(R.string.sheet_filter_sort_desc), LucideIcons.ArrowUpDown) {
                        onSort(false)
                        onDismiss()
                    },
                )
            },
        ) { item -> item.onClick() }

        // the colours the column really uses, before the values: a column can hold hundreds of
        // values and scroll, but only a handful of colours
        if (colours.isNotEmpty()) {
            MenuSectionLabel(stringResource(R.string.sheet_filter_colours))
            for (c in colours) {
                ColourRow(
                    colour = c,
                    chosen = chosen != null && chosen.rgb == c.rgb && chosen.font == c.font,
                    onClick = { onColour(col, c); onDismiss() },
                )
            }
        }

        MenuRows(
            buildList {
                add(
                    GlassMenuItem(
                        if (wanted.isEmpty()) stringResource(R.string.sheet_filter_select_all)
                        else stringResource(R.string.sheet_filter_select_matching, wanted),
                        if (everyMatchTicked) LucideIcons.Check else null,
                        section = stringResource(R.string.sheet_filter_values),
                    ) { toggleAll() },
                )
                val list = matching
                if (list == null) {
                    add(GlassMenuItem(stringResource(R.string.sheet_filter_reading), null) {})
                } else if (list.isEmpty()) {
                    add(
                        GlassMenuItem(
                            if (wanted.isEmpty()) stringResource(R.string.sheet_filter_no_values)
                            else stringResource(R.string.sheet_filter_no_match, wanted),
                            null,
                        ) {},
                    )
                } else {
                    for (v in list) {
                        val isTicked = ticked(v.text)
                        val name = if (v.text.isEmpty()) stringResource(R.string.sheet_filter_blanks) else v.text
                        add(
                            GlassMenuItem(name, if (isTicked) LucideIcons.Check else null) {
                                val now = state.filter
                                if (now != null) {
                                    val have = now.kept(col).orEmpty().toMutableSet()
                                    if (!have.add(v.text)) have.remove(v.text)
                                    keep(have)
                                }
                            },
                        )
                    }
                }
            },
        ) { item -> item.onClick() }

        MenuRows(
            listOf(
                GlassMenuItem(stringResource(R.string.sheet_filter_clear), LucideIcons.X) {
                    onApply(state.filter?.cleared())
                    onDismiss()
                },
            ),
        ) { item -> item.onClick() }
    }
}

/** One colour a column uses: its swatch, what it colours, how many rows show it, and a tick when it is the filter. */
@Composable
private fun ColourRow(colour: FilterColour, chosen: Boolean, onClick: () -> Unit) {
    val ink = LocalGlassInk.current
    Row(
        Modifier.fillMaxWidth().pressable(onClick).heightIn(min = 48.dp).padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(18.dp)
                .clip(RoundedCornerShape(5.dp))
                .background(rgb(colour.rgb))
                .border(1.dp, ink.copy(alpha = 0.18f), RoundedCornerShape(5.dp)),
        )
        Text(
            stringResource(if (colour.font) R.string.sheet_filter_font_colour else R.string.sheet_filter_fill_colour),
            style = ClearType.Body, color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(start = 12.dp),
        )
        Text("${colour.count}", style = ClearType.Caption, color = ink.copy(alpha = 0.55f))
        if (chosen) GlassIcon(LucideIcons.Check, null, Modifier.size(18.dp).padding(start = 10.dp))
    }
}
