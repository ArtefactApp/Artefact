package com.chethan616.clearpdf.notes

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** What a note is: words, a checklist, a voice memo, or a mind map. */
enum class NoteKind { Text, List, Voice, Map }

@Immutable
data class CheckItem(val id: String, val text: String, val done: Boolean, val completedAt: Long? = null) {
    fun toggled(now: Long = System.currentTimeMillis()) =
        copy(done = !done, completedAt = if (done) null else now)
}

/**
 * A note on the desk. Text notes have a [title] and a [body] (light Markdown: `**bold**`, `# `),
 * lists their [items], voice notes their [audio] with a [wave] to draw. Any of them can hold
 * [images]. Media files live in the notes folder under their own names.
 */
@Immutable
data class Note(
    val id: String,
    val kind: NoteKind,
    val title: String = "",
    val body: String = "",
    val items: List<CheckItem> = emptyList(),
    val images: List<String> = emptyList(),
    val audio: String? = null,
    val durationMs: Long = 0,
    val wave: List<Float> = emptyList(),
    val created: Long = System.currentTimeMillis(),
    val updated: Long = created,
    val pinned: Boolean = false,
    /** The epoch day this is the "Thought of the day" for, or 0 for an ordinary note. */
    val thought: Long = 0,
    /** A mind map's ideas (JSON, see ui/notes/MindMap.kt); its [title] is the centre, its [body] the outline. */
    val map: String = "",
    /** The folder it is kept in (#192: a [Folder]'s id), or "" when it lies on the desk. */
    val folder: String = "",
    val archived: List<CheckItem> = emptyList(),
) {
    fun archiveCompleted(): Note = copy(
        items = items.filterNot { it.done },
        archived = items.filter { it.done } + archived,
    )

    /** Restore only this clear, keeping edits and additions made since. */
    fun undoArchive(previousItems: List<CheckItem>): Note {
        val active = items.mapTo(HashSet()) { it.id }
        val byId = archived.associateBy { it.id }
        val after = mutableMapOf<String?, MutableList<CheckItem>>()
        val restored = mutableSetOf<String>()
        var anchor: String? = null
        for (item in previousItems) {
            if (item.id in active) anchor = item.id
            else if (item.done) byId[item.id]?.let {
                after.getOrPut(anchor) { mutableListOf() }.add(it)
                restored.add(it.id)
            }
        }
        if (restored.isEmpty()) return this
        val merged = buildList {
            addAll(after[null].orEmpty())
            for (item in items) {
                add(item)
                addAll(after[item.id].orEmpty())
            }
        }
        return copy(items = merged, archived = archived.filterNot { it.id in restored })
    }

    val isEmpty: Boolean get() = archived.isEmpty() && title.isBlank() && body.isBlank() && items.none { it.text.isNotBlank() } && images.isEmpty() && audio == null

    /** Plain-text clipboard contents, keeping the note's Markdown intact. */
    internal fun clipboardText(locked: Boolean): String? {
        if (locked || kind != NoteKind.Text) return null
        return listOf(title, body).filter { it.isNotBlank() }.joinToString("\n\n").ifEmpty { null }
    }

    /** What a locked note shows outside itself (#187): its title, and [label] for what's in it. */
    fun lockedFace(label: String): Note = copy(kind = NoteKind.Text, body = label, items = emptyList(), archived = emptyList(), images = emptyList(), map = "")
}
