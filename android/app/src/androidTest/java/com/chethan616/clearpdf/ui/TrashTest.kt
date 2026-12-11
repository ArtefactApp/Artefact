package com.chethan616.clearpdf.ui

import android.net.Uri
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.lifecycle.SavedStateHandle
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.engine.RecentlyDeleted
import com.chethan616.clearpdf.ui.home.FileRow
import java.io.File
import java.util.concurrent.TimeUnit
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test

class TrashTest {
    @get:Rule val ui = createAndroidComposeRule<ComponentActivity>()
    @Test fun clean() = roundTrip(true)
    @Test fun liquidGlass() = roundTrip(false)

    private fun roundTrip(clean: Boolean) {
        val vm = ui.runOnUiThread {
            AppViewModel(ui.activity.application, SavedStateHandle()).apply { finishOnboarding(); updateCleanAppearance(clean) }
        }
        val file = File.createTempFile("lecture", ".pdf", vm.files.createdDir)
        try {
            file.writeText("original content")
            val row = FileRow(Uri.fromFile(file).toString(), file.name, null, "", 0, file.length(), false) {}
            ui.setContent { ClearApp(vm, {}, {}) }
            ui.runOnIdle { vm.fileDeleting = row }
            ui.onAllNodesWithText(ui.activity.getString(R.string.trash_move))[1].performClick()
            ui.waitUntil(15000) { vm.trashEntries.any { it.name == file.name } }
            assertFalse(file.exists())
            ui.onNodeWithText(ui.activity.getString(R.string.common_undo)).performClick()
            ui.waitUntil(10000) { file.exists() && vm.trashEntries.none { it.name == file.name } }
            ui.runOnIdle { vm.deleteFile(row) }
            ui.waitUntil(10000) { vm.trashEntries.any { it.name == file.name } }
            ui.onNodeWithContentDescription(ui.activity.getString(R.string.common_more_options)).performClick()
            ui.onNodeWithText(ui.activity.getString(R.string.trash_title_count, vm.trashEntries.size)).performClick()
            ui.onNodeWithText(ui.activity.getString(R.string.trash_restore)).performClick()
            ui.waitUntil(10000) { file.exists() }
            assertEquals("original content", file.readText())
        } finally { file.delete() }
    }

    @Test fun downloadsCanBeRestoredAndPurged() {
        val activity = ui.activity
        val files = com.chethan616.clearpdf.engine.DocumentFiles(activity)
        val temp = File.createTempFile("archive", ".pdf", activity.cacheDir)
        val store = RecentlyDeleted(files.createdDir, File(activity.noBackupFilesDir, "trash"), activity.contentResolver)
        temp.writeText("download bytes")
        val uri = files.saveToDownloads(temp, temp.name)
        try {
            val entry = store.move(uri, null, false, temp.name)
            assertTrue(store.entries().contains(entry))
            assertEquals(uri, store.restore(entry))
            assertArrayEquals(temp.readBytes(), activity.contentResolver.openInputStream(uri)!!.use { it.readBytes() })
            store.delete(store.move(uri, null, false, temp.name))
            assertFalse(store.entries().any { it.media == uri })
        } finally {
            activity.contentResolver.delete(uri, null, null)
            temp.delete()
        }
    }

    @Test fun expiryAndNameCollision() {
        val dir = File(ui.activity.cacheDir, java.util.UUID.randomUUID().toString())
        try {
            val created = File(dir, "Created").apply { mkdirs() }
            val root = File(dir, "trash")
            var now = 0L
            fun store() = RecentlyDeleted(created, root) { now }
            val source = File(created, "paper.pdf").apply { writeText("first") }
            val entry = store().move(Uri.fromFile(source), null, false)
            source.writeText("replacement")
            now = TimeUnit.DAYS.toMillis(30) - 1
            assertEquals(entry, store().entries().single())
            assertEquals("first", File(store().restore(entry).path!!).readText())
            assertEquals("replacement", source.readText())
            val expired = store().move(Uri.fromFile(source), null, false)
            now = expired.expires
            assertTrue(store().entries().isEmpty())
            assertFalse(File(root, expired.id).exists())
        } finally { dir.deleteRecursively() }
    }
}
