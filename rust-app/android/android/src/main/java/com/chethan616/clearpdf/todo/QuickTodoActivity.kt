package com.chethan616.clearpdf.todo

import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.chethan616.artefact.rustui.R
import com.chethan616.clearpdf.notes.CheckItem
import com.chethan616.clearpdf.notes.Note
import com.chethan616.clearpdf.notes.NoteKind
import com.chethan616.clearpdf.preview.previewTheme
import com.chethan616.clearpdf.ui.AppLock
import com.chethan616.clearpdf.ui.glass.GlassSettings
import java.io.File
import kotlin.random.Random
import org.json.JSONObject

/**
 * Quick to-do (the Kotlin app's #206) over the Rust app's lists: one list in a small floating card over
 * whatever was on screen, opened from the launcher icon's shortcut (through [QuickTodoRelay]) or the
 * Quick Settings tile. Tick, add and delete items, switch lists or start a new one, without opening
 * the app; Open in Artefact goes to the list shown.
 *
 * The lists are read from `widgets.json`, which the app writes, and every change is left for the app
 * in [TickBox] (the widget's way in), so neither writes over the other. App lock is asked first when
 * it is on; a locked list asks before it shows its items.
 */
class QuickTodoActivity : ComponentActivity() {
    internal val notes by lazy { QuickNotes(filesDir) }
    private val prefs by lazy { getSharedPreferences("app", MODE_PRIVATE) }

    /** False while App lock still has to be passed: nothing of the lists shows until it is. */
    internal var ready by mutableStateOf(false)
        private set

    /** The list shown, as last chosen here (null: the most recently changed one). */
    internal var chosen by mutableStateOf<String?>(null)
        private set

    /** Locked lists opened in this visit (the panel closes when left, so this is short lived). */
    internal val unlocked = mutableStateListOf<String>()

    /**
     * Locked lists whose fingerprint or PIN was turned down: only these show their Locked face. While
     * the check is still out the card keeps its room empty (no Locked flash before the items).
     */
    internal val declined = mutableStateListOf<String>()

    /** Android's lock prompt is up: leaving for it (a PIN screen) is not leaving the panel. */
    private var asking = false

    override fun onCreate(savedInstanceState: Bundle?) {
        // From the Quick Settings tile the wallpaper is drawn behind this see-through card (a phone
        // left nothing drawn behind it there). Over the home screen (the launcher shortcut, through
        // QuickTodoRelay) the home screen itself shows: asking for the wallpaper would cover its icons.
        if (!intent.getBooleanExtra(EXTRA_OVER_HOME, false)) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WALLPAPER)
        }
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.auto(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.auto(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
        )
        window.isNavigationBarContrastEnforced = false
        super.onCreate(savedInstanceState)
        // (not in Recents at all, so App lock needs no blank Recents card here, as the app does)
        val appLock = AppLock.isOn(this)
        GlassSettings.load(this)
        notes.reload()
        chosen = prefs.getString(PREF_LIST, null)
        // the theme chosen in the app's Settings (QuickTodoScreen reads it from here)
        prefs.edit().putString("theme", previewTheme(this).name).apply()
        setContent { QuickTodoScreen(this, onClose = ::finishQuietly, setBlur = ::setBlur) }
        if (!appLock) {
            ready = true
        } else {
            // asked once the window is up (the prompt wants a resumed activity); backing out closes the panel
            window.decorView.post {
                ask(getString(R.string.lock_unlock_title), cancelled = ::finishQuietly) {
                    // the same proof a locked list asks for: the list it opens on shows at once
                    current()?.id?.let { if (notes.isLocked(it)) unlocked.add(it) }
                    ready = true
                }
            }
        }
    }

    /** The user's lists: pinned first, then newest first (a stable order: ticking doesn't move them). */
    internal fun lists(): List<Note> = notes.all.sortedWith(compareByDescending<Note> { it.pinned }.thenByDescending { it.created })

    /** The list on show: the one chosen here last time, else the most recently changed. */
    internal fun current(): Note? {
        val all = lists()
        return all.firstOrNull { it.id == chosen } ?: all.maxByOrNull { it.updated }
    }

    internal fun isLocked(n: Note) = notes.isLocked(n.id) && n.id !in unlocked

    internal fun choose(id: String) {
        chosen = id
        prefs.edit().putString(PREF_LIST, id).apply()
    }

    /** Asks for the fingerprint or PIN to show locked list [id]. */
    internal fun unlock(id: String) {
        declined.remove(id)
        ask(getString(R.string.lock_note_open), cancelled = { declined.add(id) }) { unlocked.add(id) }
    }

    private fun ask(title: String, cancelled: () -> Unit = {}, then: () -> Unit) {
        if (asking) return
        asking = true
        AppLock.ask(this, title, cancelled = { asking = false; cancelled() }) { asking = false; then() }
    }

    internal fun toggle(listId: String, itemId: String) = notes.toggle(listId, itemId)
    internal fun add(listId: String, text: String) = notes.add(listId, text.trim())
    internal fun remove(listId: String, itemId: String) = notes.remove(listId, itemId)

    /** A new, empty list called [name], shown at once. */
    internal fun newList(name: String) {
        notes.create(name.trim())?.let(::choose)
    }

    /**
     * To the list in the app (it asks for App lock itself when it is due), and the panel steps aside.
     * The app takes the panel's changes in before it opens the list, so a list just made is there.
     */
    internal fun openInApp(listId: String?) {
        val go = listId?.toLongOrNull()?.let { "todo:$it" } ?: "todo"
        val i = Intent().setClassName(this, INTERNAL_ENTRY)
            .setAction("com.chethan616.artefact.QUICK_TODO_OPEN")
            .putExtra(EXTRA_GO, go)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(i) }
        finish()
    }

    /** Left for something else (Home, another app): the panel is done, not kept in the background. */
    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations && !asking && !isFinishing) finish()
    }

    /** The card has animated away: finish with no window animation of the system's. */
    private fun finishQuietly() {
        finish()
        if (Build.VERSION.SDK_INT >= 34) overrideActivityTransition(Activity.OVERRIDE_TRANSITION_CLOSE, 0, 0)
        else @Suppress("DEPRECATION") overridePendingTransition(0, 0)
    }

    /** Blur what's behind the window, Android 12 and later where the phone allows it (as Quick Preview). */
    private fun setBlur(radius: Int) {
        if (Build.VERSION.SDK_INT < 31) return
        val wm = getSystemService(WindowManager::class.java) ?: return
        if (!wm.isCrossWindowBlurEnabled) return
        val lp = window.attributes
        val want = if (radius > 0) WindowManager.LayoutParams.FLAG_BLUR_BEHIND else 0
        // only when something changes: a window attributes update is a trip to the window manager
        if (lp.blurBehindRadius == radius && (lp.flags and WindowManager.LayoutParams.FLAG_BLUR_BEHIND) == want) return
        // the flag and the radius in one update (addFlags would be a trip of its own)
        lp.flags = (lp.flags and WindowManager.LayoutParams.FLAG_BLUR_BEHIND.inv()) or want
        lp.blurBehindRadius = radius
        window.attributes = lp
    }

    companion object {
        private const val PREF_LIST = "quickTodoList"

        /** Opened over the home screen, from the launcher shortcut by way of [QuickTodoRelay]. */
        const val EXTRA_OVER_HOME = "over_home"

        /** Where the app is told to go (read by the library and ArtefactActivity). */
        private const val EXTRA_GO = "RUST_GLASS_ARTEFACT_GO"

        /** The app's own way in (not exported): only it may hand the app files and places. */
        private const val INTERNAL_ENTRY = "com.chethan616.artefact.rustui.ArtefactInternal"
    }
}

/** The app's lists as the panel sees them: the last export with the changes not yet taken in. */
internal class QuickNotes(private val dir: File) {
    var all by mutableStateOf<List<Note>>(emptyList())
        private set
    var loaded by mutableStateOf(false)
        private set

    /** Lists the app keeps locked (their items show after the fingerprint or PIN). */
    private var locked: Set<String> = emptySet()

    /** Ids for items added here, never used twice in a visit (they key the list's rows). */
    private var made = 0

    fun isLocked(id: String) = id in locked

    fun reload() {
        val json = runCatching { JSONObject(File(dir, "widgets.json").readText()) }.getOrElse { JSONObject() }
        val lists = json.optJSONArray("lists")
        val lockedNow = HashSet<String>()
        var read = (0 until (lists?.length() ?: 0)).mapNotNull { n ->
            val l = lists?.optJSONObject(n) ?: return@mapNotNull null
            val id = l.optLong("id").takeIf { it > 0 } ?: return@mapNotNull null
            val items = l.optJSONArray("items")
            if (l.optBoolean("locked")) lockedNow += id.toString()
            Note(
                id = id.toString(),
                kind = NoteKind.List,
                title = l.optString("title"),
                items = (0 until (items?.length() ?: 0)).mapNotNull { i ->
                    val it = items?.optJSONObject(i) ?: return@mapNotNull null
                    CheckItem("i$i", it.optString("text"), it.optBoolean("done"))
                },
                created = id,
                updated = l.optLong("updated"),
                pinned = l.optBoolean("pinned"),
            )
        }
        locked = lockedNow
        TickBox.pending(dir).forEach { read = apply(read, it.split('\t')) }
        all = read
        loaded = true
    }

    /** One line applied as the app applies it (`widgets.rs`: `take_change`, `take_ticks`). */
    private fun apply(lists: List<Note>, p: List<String>): List<Note> {
        val now = System.currentTimeMillis()
        // an item's words as a line carries them (cleaned), as the app compares them
        fun same(item: CheckItem?, text: String) = item != null && TickBox.clean(item.text) == text
        fun at(l: Note, place: Int?, text: String): Int =
            place?.takeIf { same(l.items.getOrNull(it), text) } ?: l.items.indexOfFirst { same(it, text) }
        return when {
            p.size >= 3 && p[0] == "n" -> {
                val id = p[1].toLongOrNull() ?: return lists
                if (lists.any { it.id == p[1] }) lists
                else lists + Note(p[1], NoteKind.List, title = p[2], created = id, updated = now)
            }
            p.size >= 3 && p[0] == "+" -> if (p[2].isBlank()) lists else lists.map {
                if (it.id != p[1]) it
                else it.copy(items = it.items.filter { i -> i.text.isNotBlank() } + CheckItem("a${made++}", p[2], false), updated = now)
            }
            p.size >= 3 && p[0] == "-" -> lists.map { l ->
                if (l.id != p[1]) l
                else at(l, p.getOrNull(3)?.toIntOrNull(), p[2]).let { i -> if (i < 0) l else l.copy(items = l.items.filterIndexed { n, _ -> n != i }, updated = now) }
            }
            p.size >= 3 -> lists.map { l ->
                if (l.id != p[0]) l
                else {
                    val i = if (p.size >= 4) at(l, p[1].toIntOrNull(), p[3]) else p[1].toIntOrNull()?.takeIf { it in l.items.indices } ?: -1
                    if (i < 0) l else l.copy(items = l.items.mapIndexed { n, it -> if (n == i) it.copy(done = p[2] == "1") else it }, updated = now)
                }
            }
            else -> lists
        }
    }

    /** Leaves the change for the app and shows it here; nothing changes when it couldn't be kept. */
    private fun leave(vararg parts: String): Boolean {
        val line = TickBox.line(*parts)
        if (!TickBox.leave(dir, line)) return false
        all = apply(all, line.split('\t'))
        return true
    }

    fun toggle(listId: String, itemId: String) {
        val list = all.firstOrNull { it.id == listId } ?: return
        val at = list.items.indexOfFirst { it.id == itemId }
        if (at >= 0) leave(listId, at.toString(), if (list.items[at].done) "0" else "1", list.items[at].text)
    }

    fun add(listId: String, text: String) {
        if (text.isNotBlank()) leave("+", listId, text)
    }

    fun remove(listId: String, itemId: String) {
        val list = all.firstOrNull { it.id == listId } ?: return
        val at = list.items.indexOfFirst { it.id == itemId }
        if (at >= 0) leave("-", listId, list.items[at].text, at.toString())
    }

    /** A new list called [name], with a number no list has (the app keeps it); null when it couldn't be kept. */
    fun create(name: String): String? {
        val taken = all.mapTo(HashSet()) { it.id }
        var id: String
        do {
            id = Random.nextInt(1_000_000_000, 2_000_000_000).toString()
        } while (id in taken)
        return if (leave("n", id, name)) id else null
    }
}
