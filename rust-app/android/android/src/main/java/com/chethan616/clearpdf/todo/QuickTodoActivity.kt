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
import com.chethan616.artefact.rustui.ArtefactActivity
import com.chethan616.clearpdf.notes.CheckItem
import com.chethan616.clearpdf.notes.Note
import com.chethan616.clearpdf.notes.NoteKind
import com.chethan616.clearpdf.ui.glass.GlassSettings
import java.io.File
import kotlin.random.Random
import org.json.JSONObject

/**
 * The Kotlin app's Quick to-do window over the Rust app's lists: they are read
 * from `widgets.json`, and every change is a line in `widget_ticks.txt` that the
 * app takes in (the widgets' way in), so neither writes over the other.
 */
class QuickTodoActivity : ComponentActivity() {
    internal val notes by lazy { QuickNotes(filesDir) }
    private val prefs by lazy { getSharedPreferences("app", MODE_PRIVATE) }

    internal var ready by mutableStateOf(true)
        private set
    internal var chosen by mutableStateOf<String?>(null)
        private set
    internal val unlocked = mutableStateListOf<String>()
    internal val declined = mutableStateListOf<String>()

    override fun onCreate(savedInstanceState: Bundle?) {
        if (!intent.getBooleanExtra(EXTRA_OVER_HOME, false)) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WALLPAPER)
        }
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.auto(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.auto(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
        )
        window.isNavigationBarContrastEnforced = false
        super.onCreate(savedInstanceState)
        GlassSettings.load(this)
        notes.reload()
        chosen = prefs.getString(PREF_LIST, null)
        prefs.edit().putString("theme", if (notes.dark) "Dark" else "Light").apply()
        setContent { QuickTodoScreen(this, onClose = ::finishQuietly, setBlur = ::setBlur) }
    }

    internal fun lists(): List<Note> = notes.all.sortedWith(compareByDescending<Note> { it.pinned }.thenByDescending { it.created })

    internal fun current(): Note? {
        val all = lists()
        return all.firstOrNull { it.id == chosen } ?: all.maxByOrNull { it.updated }
    }

    internal fun isLocked(n: Note) = false
    internal fun unlock(id: String) {}

    internal fun choose(id: String) {
        chosen = id
        prefs.edit().putString(PREF_LIST, id).apply()
    }

    internal fun toggle(listId: String, itemId: String) = notes.toggle(listId, itemId)
    internal fun add(listId: String, text: String) = notes.add(listId, text.trim())
    internal fun remove(listId: String, itemId: String) = notes.remove(listId, itemId)
    internal fun newList(name: String) = choose(notes.create(name.trim()))

    internal fun openInApp(listId: String?) {
        val i = Intent(this, ArtefactActivity::class.java)
            .putExtra("RUST_GLASS_ARTEFACT_GO", "todo")
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(i) }
        finish()
    }

    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations && !isFinishing) finish()
    }

    private fun finishQuietly() {
        finish()
        if (Build.VERSION.SDK_INT >= 34) overrideActivityTransition(Activity.OVERRIDE_TRANSITION_CLOSE, 0, 0)
        else @Suppress("DEPRECATION") overridePendingTransition(0, 0)
    }

    private fun setBlur(radius: Int) {
        if (Build.VERSION.SDK_INT < 31) return
        val wm = getSystemService(WindowManager::class.java) ?: return
        if (!wm.isCrossWindowBlurEnabled) return
        val lp = window.attributes
        if (radius > 0) window.addFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND) else window.clearFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND)
        if (lp.blurBehindRadius != radius) {
            lp.blurBehindRadius = radius
            window.attributes = lp
        }
    }

    companion object {
        private const val PREF_LIST = "quickTodoList"
        const val EXTRA_OVER_HOME = "over_home"
    }
}

/** The app's lists as the panel sees them: the last export with the changes not yet taken in. */
internal class QuickNotes(private val dir: File) {
    var all by mutableStateOf<List<Note>>(emptyList())
        private set
    var loaded by mutableStateOf(false)
        private set
    var dark = false
        private set

    private val changes get() = File(dir, "widget_ticks.txt")

    fun reload() {
        val json = runCatching { JSONObject(File(dir, "widgets.json").readText()) }.getOrElse { JSONObject() }
        dark = json.optBoolean("dark")
        val lists = json.optJSONArray("lists")
        var read = (0 until (lists?.length() ?: 0)).map { n ->
            val l = lists!!.getJSONObject(n)
            val items = l.optJSONArray("items")
            Note(
                id = l.optLong("id").toString(),
                kind = NoteKind.List,
                title = l.optString("title"),
                items = (0 until (items?.length() ?: 0)).map { i ->
                    val it = items!!.getJSONObject(i)
                    CheckItem("i$i", it.optString("text"), it.optBoolean("done"))
                },
                created = l.optLong("id"),
                updated = l.optLong("updated"),
                pinned = l.optBoolean("pinned"),
            )
        }
        runCatching { changes.readLines() }.getOrDefault(emptyList()).forEach { read = apply(read, it.split('\t')) }
        all = read
        loaded = true
    }

    private fun apply(lists: List<Note>, p: List<String>): List<Note> = when {
        p.size >= 3 && p[0] == "n" -> if (lists.any { it.id == p[1] }) lists
            else lists + Note(p[1], NoteKind.List, title = p[2], created = p[1].toLong(), updated = System.currentTimeMillis())
        p.size >= 3 && p[0] == "+" -> lists.map {
            if (it.id != p[1]) it else it.copy(items = it.items + CheckItem("a${it.items.size}-${p[2].hashCode()}", p[2], false), updated = System.currentTimeMillis())
        }
        p.size >= 3 && p[0] == "-" -> lists.map { l ->
            if (l.id != p[1]) l else l.items.indexOfFirst { it.text == p[2] }.let { at -> if (at < 0) l else l.copy(items = l.items.filterIndexed { i, _ -> i != at }) }
        }
        p.size >= 4 -> lists.map { l ->
            if (l.id != p[0]) l else l.copy(items = l.items.map { if (it.text == p[3]) it.copy(done = p[2] == "1") else it })
        }
        else -> lists
    }

    private fun leave(vararg parts: String) {
        val line = parts.joinToString("\t") { it.replace('\t', ' ').replace('\n', ' ') }
        runCatching { changes.appendText(line + "\n") }
        all = apply(all, line.split('\t'))
    }

    fun toggle(listId: String, itemId: String) {
        val list = all.firstOrNull { it.id == listId } ?: return
        val at = list.items.indexOfFirst { it.id == itemId }
        if (at >= 0) leave(listId, at.toString(), if (list.items[at].done) "0" else "1", list.items[at].text)
    }

    fun add(listId: String, text: String) {
        if (text.isNotEmpty()) leave("+", listId, text)
    }

    fun remove(listId: String, itemId: String) {
        val item = all.firstOrNull { it.id == listId }?.items?.firstOrNull { it.id == itemId } ?: return
        leave("-", listId, item.text)
    }

    /** A new list, with a number the app keeps. */
    fun create(name: String): String {
        val id = Random.nextInt(1_000_000_000, 2_000_000_000).toString()
        leave("n", id, name)
        return id
    }
}
