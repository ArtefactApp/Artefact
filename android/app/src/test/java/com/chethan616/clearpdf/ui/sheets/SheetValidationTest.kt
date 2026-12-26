package com.chethan616.clearpdf.ui.sheets

import com.chethan616.clearpdf.core.CellValidation
import org.junit.Assert.assertEquals
import org.junit.Test

/** What a list validation makes of a typed value, as Excel's error style says. */
class SheetValidationTest {
    private fun list(vararg options: String, blank: Boolean = false, style: String = "stop", message: String = "") = CellValidation(
        kind = "list",
        options = options.toList(),
        allowBlank = blank,
        dropdown = true,
        inputTitle = "",
        inputMessage = "",
        showInput = false,
        errorTitle = "",
        errorMessage = message,
        errorStyle = style,
        showError = true,
        formula = "",
    )

    @Test fun anOptionOfTheListPasses() {
        assertEquals(ValidationVerdict.Ok, listValidationVerdict(list("Cairo", "Giza"), "Giza"))
        assertEquals(ValidationVerdict.Ok, listValidationVerdict(list("Cairo", "Giza"), "Cairo"))
    }

    @Test fun anythingElseIsRefusedWhenTheStyleIsStop() {
        assertEquals(ValidationVerdict.Refuse, listValidationVerdict(list("Cairo", "Giza"), "Alexandria"))
        assertEquals(ValidationVerdict.Refuse, listValidationVerdict(list("Cairo", "Giza"), "cairo"))
    }

    @Test fun aWarningOrInformationStyleKeepsTheValueAndSaysSo() {
        assertEquals(ValidationVerdict.Warn, listValidationVerdict(list("Cairo", "Giza", style = "warning"), "Alexandria"))
        assertEquals(ValidationVerdict.Warn, listValidationVerdict(list("Cairo", "Giza", style = "information"), "Alexandria"))
    }

    @Test fun aBlankCellPassesOnlyWhenTheValidationAllowsBlanks() {
        assertEquals(ValidationVerdict.Ok, listValidationVerdict(list("Cairo", blank = true), ""))
        assertEquals(ValidationVerdict.Refuse, listValidationVerdict(list("Cairo", blank = false), ""))
    }

    @Test fun aCellWithNoListTakesAnything() {
        assertEquals(ValidationVerdict.Ok, listValidationVerdict(null, "whatever"))
        val notAList = list().let { it.copy(kind = "whole") }
        assertEquals(ValidationVerdict.Ok, listValidationVerdict(notAList, "12"))
    }
}
