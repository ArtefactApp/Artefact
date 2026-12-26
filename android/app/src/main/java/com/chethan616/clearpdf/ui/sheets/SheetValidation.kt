package com.chethan616.clearpdf.ui.sheets

import androidx.compose.runtime.Composable
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.core.CellValidation
import com.chethan616.clearpdf.ui.LucideIcons
import com.chethan616.clearpdf.ui.glass.GlassMenuItem
import com.chethan616.clearpdf.ui.glass.GlassMenuLayout
import com.chethan616.clearpdf.ui.glass.MenuRows

/** What a list validation makes of a value typed into its cell. */
internal enum class ValidationVerdict {
    /** The value is one of the list's options, or the cell takes anything. */
    Ok,

    /** Excel would ask before keeping it (warning or information); the app keeps it and says why. */
    Warn,

    /** Excel would refuse it (stop); the cell keeps what it had. */
    Refuse,
}

/**
 * What a list validation makes of [text]: one of its options passes, an empty cell passes when the
 * validation allows blanks, and anything else is refused or warned about as the file's error style
 * says. A cell with no list validation takes anything.
 */
internal fun listValidationVerdict(validation: CellValidation?, text: String): ValidationVerdict {
    if (validation == null || validation.kind != "list" || validation.options.isEmpty()) return ValidationVerdict.Ok
    if (text.isEmpty() && validation.allowBlank) return ValidationVerdict.Ok
    if (validation.options.any { it == text }) return ValidationVerdict.Ok
    return if (validation.errorStyle == "stop") ValidationVerdict.Refuse else ValidationVerdict.Warn
}

/**
 * The list a cell's validation offers, as a menu under the cell: every option with a tick on the one
 * the cell holds, and a pick written into the cell.
 */
@Composable
internal fun CellListMenu(
    options: List<String>,
    current: String,
    anchor: Rect,
    onPick: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    GlassMenuLayout(anchor, onDismiss, width = 240.dp, maxHeight = 420.dp) {
        MenuRows(
            buildList {
                for (o in options) {
                    add(
                        GlassMenuItem(
                            if (o.isEmpty()) stringResource(R.string.sheet_filter_blanks) else o,
                            if (o == current) LucideIcons.Check else null,
                        ) { onPick(o); onDismiss() },
                    )
                }
            },
        ) { item -> item.onClick() }
    }
}
