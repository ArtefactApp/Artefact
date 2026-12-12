package com.chethan616.clearpdf.ui

import android.content.ClipboardManager
import android.content.Intent
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.lifecycle.SavedStateHandle
import com.chethan616.clearpdf.ArtefactApplication
import com.chethan616.clearpdf.notes.NoteKind
import com.chethan616.clearpdf.ui.glass.GlassStage
import com.chethan616.clearpdf.ui.notes.NoteEditor
import com.chethan616.clearpdf.ui.theme.ClearTheme
import com.chethan616.clearpdf.ui.viewer.SelectionLinkAction
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w411dp-h891dp")
class WebLinkPreviewTest {
    @get:Rule val ui = createEmptyComposeRule()
    private val url = "https://example.org/notes?q=1#week2"

    @Test fun cleanNote() = exercise(true, true)
    @Test fun glassNote() = exercise(false, true)
    @Test fun cleanSelection() = exercise(true, false)
    @Test fun glassSelection() = exercise(false, false)

    private fun exercise(clean: Boolean, note: Boolean) {
        val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        val app = RuntimeEnvironment.getApplication() as ArtefactApplication
        val vm = AppViewModel(app, SavedStateHandle())
        ui.waitUntil(10000) {
            shadowOf(Looper.getMainLooper()).idle()
            vm.notes.loaded
        }
        val entry = vm.notes.create(NoteKind.Text, title = "Lecture", body = url)
        activity.setContent {
            ClearTheme(ThemeChoice.Light, cleanAppearance = clean) {
                GlassStage(wallpaper = {}, screens = {
                    if (note) NoteEditor(vm, entry.id) else SelectionLinkAction { url }
                }, chrome = {})
            }
        }
        if (note) {
            // Hit the actual link in the note with a finger, including the editor's gesture handling.
            val text = ui.onAllNodesWithText(url, useUnmergedTree = true).fetchSemanticsNodes()
                .first { it.boundsInRoot.width > 0 }
            val point = text.boundsInRoot.topLeft + androidx.compose.ui.geometry.Offset(15f, 15f)
            ui.onRoot().performTouchInput { click(point) }
        } else ui.onNodeWithText("Preview link").performClick()
        ui.onNodeWithText("example.org").assertExists()
        assertNull(shadowOf(activity).peekNextStartedActivity())
        if (note) {
            ui.onNodeWithText("Copy link").performClick()
            assertEquals(url, activity.getSystemService(ClipboardManager::class.java).primaryClip!!.getItemAt(0).text)
        } else {
            ui.onNodeWithText("Open in browser").performClick()
            val intent = shadowOf(activity).nextStartedActivity
            assertEquals(Intent.ACTION_VIEW, intent.action)
            assertEquals(url, intent.dataString)
        }
    }

    @Test fun recognizesWholeWebAddressesAndPreservesBalancedParentheses() {
        val text = "Read (https://example.org/a_(b)). Then https://example.org/two."
        assertEquals(listOf("https://example.org/a_(b)", "https://example.org/two"),
            noteWebLinks(text).map { (range, _) -> text.substring(range) })
        for (value in listOf("javascript:alert(1)", "see https://example.org", "https://name@example.org"))
            assertNull(previewAddress(value))
    }
}
