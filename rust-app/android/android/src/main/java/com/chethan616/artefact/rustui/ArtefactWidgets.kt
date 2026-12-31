package com.chethan616.artefact.rustui

import android.app.Activity
import android.app.AlertDialog
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.RectF
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.os.Build
import android.os.Bundle
import android.os.VibrationEffect
import android.os.Vibrator
import android.util.TypedValue
import android.widget.RemoteViews
import com.chethan616.clearpdf.notes.CheckItem
import com.chethan616.clearpdf.notes.Note
import com.chethan616.clearpdf.notes.NoteKind
import com.chethan616.clearpdf.widget.WidgetCards
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * The home-screen widgets of the Rust app: To-Do, Notes, Recent and Starred, drawn as the desk's
 * cards (WidgetCards, the Kotlin app's hand-painted cards) from what the app writes in
 * `files/widgets.json` (see `rust-app/app/src/widgets.rs`). Taps open the app through
 * [HostBridge.EXTRA_GO]: `todo:<id>`, `note:<id>`, `doc:<id>`, `files:recent`, `files:starred`.
 * A tick on the list is drawn at once and left for the app in `files/widget_ticks/` (TickBox).
 */
object ArtefactWidgets {
    const val ACTION_TOGGLE = "com.chethan616.artefact.widget.TOGGLE"
    const val ACTION_NEXT = "com.chethan616.artefact.widget.NEXT"
    private const val EXTRA_WIDGET = "widget"
    private const val EXTRA_LIST = "list"
    private const val EXTRA_ITEM = "item"
    private const val EXTRA_TEXT = "text"
    private const val EXTRA_DONE = "done"
    private val ROWS = intArrayOf(R.id.row0, R.id.row1, R.id.row2, R.id.row3, R.id.row4, R.id.row5, R.id.row6, R.id.row7)

    enum class Shelf(val cls: Class<out AppWidgetProvider>) {
        Todo(TodoWidget::class.java), Note(NoteWidget::class.java), Recent(RecentWidget::class.java), Starred(StarredWidget::class.java)
    }

    /** Redraws every widget (the app wrote new content). */
    @JvmStatic
    fun refresh(context: Context) {
        val app = context.applicationContext
        val manager = AppWidgetManager.getInstance(app)
        for (shelf in Shelf.values()) {
            val ids = runCatching { manager.getAppWidgetIds(ComponentName(app, shelf.cls)) }.getOrNull() ?: continue
            for (id in ids) draw(app, manager, id, shelf)
        }
    }

    private fun content(ctx: Context): JSONObject =
        runCatching { JSONObject(File(ctx.filesDir, "widgets.json").readText()) }.getOrElse { JSONObject() }

    private fun save(ctx: Context, json: JSONObject) {
        runCatching {
            // a temporary name of its own: the app writes widgets.json.tmp, and the two mustn't share one
            val tmp = File(ctx.filesDir, "widgets.json.widget.tmp")
            tmp.writeText(json.toString())
            tmp.renameTo(File(ctx.filesDir, "widgets.json"))
        }
    }

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("widgets", Context.MODE_PRIVATE)

    /** The list or note widget [id] shows (picked, or -1 for the latest). */
    fun picked(ctx: Context, id: Int): Long = prefs(ctx).getLong("pick_$id", -1L)

    fun pick(ctx: Context, id: Int, what: Long) = prefs(ctx).edit().putLong("pick_$id", what).apply()

    private fun open(ctx: Context, go: String): PendingIntent {
        val intent = Intent(ctx, ArtefactActivity::class.java)
            .setAction("com.chethan616.artefact.widget.OPEN/$go")
            .putExtra(HostBridge.EXTRA_GO, go)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        return PendingIntent.getActivity(ctx, go.hashCode(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun broadcast(ctx: Context, shelf: Shelf, action: String, key: String, extras: Intent.() -> Unit): PendingIntent {
        val intent = Intent(ctx, shelf.cls).setAction(action).apply(extras)
        return PendingIntent.getBroadcast(ctx, "$action/$key".hashCode(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    /** The widget's size in pixels (portrait: the narrow width and the tall height). */
    private fun size(ctx: Context, manager: AppWidgetManager, id: Int): Pair<Int, Int> {
        val o = manager.getAppWidgetOptions(id)
        val portrait = ctx.resources.configuration.orientation != android.content.res.Configuration.ORIENTATION_LANDSCAPE
        val wDp = o.getInt(if (portrait) AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH else AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, 160).coerceAtLeast(80)
        val hDp = o.getInt(if (portrait) AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT else AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 220).coerceAtLeast(80)
        val d = ctx.resources.displayMetrics.density
        return (wDp * d).toInt() to (hDp * d).toInt()
    }

    private fun place(views: RemoteViews, view: Int, left: Int, top: Int, width: Int, height: Int) {
        if (Build.VERSION.SDK_INT < 31) return
        views.setViewLayoutWidth(view, width.toFloat(), TypedValue.COMPLEX_UNIT_PX)
        views.setViewLayoutHeight(view, height.toFloat(), TypedValue.COMPLEX_UNIT_PX)
        views.setViewLayoutMargin(view, RemoteViews.MARGIN_LEFT, left.toFloat(), TypedValue.COMPLEX_UNIT_PX)
        views.setViewLayoutMargin(view, RemoteViews.MARGIN_TOP, top.toFloat(), TypedValue.COMPLEX_UNIT_PX)
    }

    private fun lists(json: JSONObject): List<JSONObject> = json.optJSONArray("lists").objects()
    private fun notes(json: JSONObject): List<JSONObject> = json.optJSONArray("notes").objects()
    private fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }

    /** The entry widget [id] shows: the picked one if it is still there, else the first. */
    private fun chosen(ctx: Context, id: Int, all: List<JSONObject>): JSONObject? {
        val want = picked(ctx, id)
        return all.firstOrNull { it.optLong("id") == want } ?: all.firstOrNull()
    }

    /**
     * The card as last drawn for a to-do widget, with its "twin": the same card with every item flipped.
     * A tick then swaps the pill's pixels between the two (the Kotlin app's instant tick), no render.
     */
    private class Twin(val sig: String, val shown: Bitmap, val twin: Bitmap?, val spots: List<WidgetCards.Spot>, val stamp: Long = 0L)

    private val twins = HashMap<Int, Twin>()

    private fun signature(w: Int, h: Int, dark: Boolean, note: Note): String =
        "$w|$h|$dark|${note.id}|${note.title}|" + note.items.joinToString(",") { "${it.id}:${it.text.hashCode()}:${it.done}" }

    /** The picture the app drew of a list or note (its real glass desk card), fitted whole into the widget. */
    private fun fit(path: String, w: Int, h: Int): Pair<Bitmap, FloatArray>? {
        val src = runCatching { BitmapFactory.decodeFile(path) }.getOrNull() ?: return null
        val s = minOf(w / src.width.toFloat(), h / src.height.toFloat())
        val dw = src.width * s
        val dh = src.height * s
        val ox = (w - dw) / 2f
        val oy = (h - dh) / 2f
        val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        Canvas(out).drawBitmap(src, null, RectF(ox, oy, ox + dw, oy + dh), Paint(Paint.FILTER_BITMAP_FLAG))
        return out to floatArrayOf(s, ox, oy)
    }

    private fun cardOf(entry: JSONObject?): JSONObject? =
        entry?.optJSONObject("card")?.takeIf { File(it.optString("file")).isFile }

    private fun todoCard(cards: WidgetCards, id: Int, w: Int, h: Int, dark: Boolean, note: Note, none: Boolean, entry: JSONObject? = null): WidgetCards.Drawn {
        val sig = signature(w, h, dark, note)
        val card = cardOf(entry)
        val stamp = card?.let { File(it.optString("file")).lastModified() } ?: 0L
        twins[id]?.takeIf { it.sig == sig && it.stamp == stamp }?.let { return WidgetCards.Drawn(it.shown, it.spots) }
        if (card != null) {
            val shown = fit(card.optString("file"), w, h)
            if (shown != null) {
                val (s, ox, oy) = shown.second.let { Triple(it[0], it[1], it[2]) }
                val twin = fit(card.optString("flip"), w, h)?.first
                val spots = card.optJSONArray("spots").let { a ->
                    (0 until (a?.length() ?: 0)).mapNotNull { k ->
                        val e = a!!.optJSONArray(k) ?: return@mapNotNull null
                        val item = note.items.firstOrNull { it.id == e.optInt(0).toString() } ?: return@mapNotNull null
                        WidgetCards.Spot(item, (oy + e.optInt(1) * s).toInt(), (e.optInt(2) * s).toInt())
                    }
                }
                twins[id] = Twin(sig, shown.first, twin, spots, stamp)
                return WidgetCards.Drawn(shown.first, spots)
            }
        }
        val empty = if (none) "Make a list in Artefact" else "Nothing to do"
        val drawn = cards.list(note, "To-do", empty, { n -> "+$n more" })
        // the flipped card is drawn once, for the taps after this one
        val flipped = note.copy(items = note.items.map { it.copy(done = !it.done) })
        val twin = if (drawn.spots.isEmpty()) null else runCatching { cards.list(flipped, "To-do", empty, { n -> "+$n more" }).bitmap }.getOrNull()
        twins[id] = Twin(sig, drawn.bitmap, twin?.takeIf { it.width == drawn.bitmap.width && it.height == drawn.bitmap.height }, drawn.spots, 0L)
        return drawn
    }

    /** Item [at] ticked: its pill taken from the twin picture. True when it could be done without a render. */
    private fun flipNow(ctx: Context, id: Int, w: Int, h: Int, dark: Boolean, before: Note, at: Int): Boolean {
        val t = twins[id] ?: return false
        val twin = t.twin ?: return false
        if (t.sig != signature(w, h, dark, before)) return false
        val spot = t.spots.firstOrNull { it.item.id == at.toString() } ?: return false
        val pad = (12 * ctx.resources.displayMetrics.density).toInt()
        // a pixel or two round the pill: its rim and the shade it casts on the card
        val r = android.graphics.Rect(0, spot.top - 2, w, spot.top + spot.height + 3)
            .apply { intersect(0, 0, t.shown.width, t.shown.height) }
        val newShown = t.shown.copy(Bitmap.Config.ARGB_8888, true)
        val newTwin = twin.copy(Bitmap.Config.ARGB_8888, true)
        val plain = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC) }
        Canvas(newShown).drawBitmap(twin, r, r, plain)
        Canvas(newTwin).drawBitmap(t.shown, r, r, plain)
        val items = before.items.map { if (it.id == at.toString()) it.copy(done = !it.done) else it }
        val after = before.copy(items = items)
        twins[id] = Twin(signature(w, h, dark, after), newShown, newTwin,
            t.spots.map { if (it.item.id == at.toString()) WidgetCards.Spot(it.item.copy(done = !it.item.done), it.top, it.height) else it }, 0L)
        return true
    }

    fun draw(ctx: Context, manager: AppWidgetManager, id: Int, shelf: Shelf) {
        val json = content(ctx)
        val dark = json.optBoolean("dark", false)
        val (w, h) = size(ctx, manager, id)
        val cards = WidgetCards(ctx, w, h, dark)
        val views = RemoteViews(ctx.packageName, R.layout.widget_card)
        for (r in ROWS) views.setViewVisibility(r, android.view.View.GONE)
        views.setViewVisibility(R.id.card_next, android.view.View.GONE)
        place(views, R.id.card_open, 0, 0, w, h)
        when (shelf) {
            Shelf.Todo -> {
                val all = lists(json)
                val list = chosen(ctx, id, all)
                val items = list?.optJSONArray("items").objects().mapIndexed { i, o ->
                    CheckItem(i.toString(), o.optString("text"), o.optBoolean("done"))
                }
                val note = Note(id = list?.optLong("id")?.toString() ?: "", kind = NoteKind.List, title = list?.optString("title") ?: "", items = items)
                val drawn = todoCard(cards, id, w, h, dark, note, list == null, list)
                views.setImageViewBitmap(R.id.card_image, drawn.bitmap)
                views.setContentDescription(R.id.card_image, note.title.ifBlank { "To-do" })
                views.setOnClickPendingIntent(R.id.card_open, open(ctx, if (list != null) "todo:${list.optLong("id")}" else "todo"))
                if (list != null) {
                    // Each item's id is its place in the list (the blank ones are not drawn).
                    for ((k, spot) in drawn.spots.withIndex()) {
                        if (k >= ROWS.size) break
                        val at = spot.item.id.toIntOrNull() ?: continue
                        val row = ROWS[k]
                        views.setViewVisibility(row, android.view.View.VISIBLE)
                        val pad = (12 * ctx.resources.displayMetrics.density).toInt()
                        place(views, row, pad, spot.top, w - 2 * pad, spot.height)
                        views.setOnClickPendingIntent(row, broadcast(ctx, shelf, ACTION_TOGGLE, "$id/$at") {
                            putExtra(EXTRA_WIDGET, id); putExtra(EXTRA_LIST, list.optLong("id")); putExtra(EXTRA_ITEM, at)
                            putExtra(EXTRA_TEXT, spot.item.text); putExtra(EXTRA_DONE, !spot.item.done)
                        })
                    }
                    if (all.size > 1) next(ctx, views, shelf, id, w)
                }
            }
            Shelf.Note -> {
                val all = notes(json)
                val n = chosen(ctx, id, all)
                val note = if (n == null) {
                    Note(id = "", kind = NoteKind.Text, title = "Thought of the day", body = "Write down what you're thinking about, and it shows here.")
                } else {
                    Note(id = n.optLong("id").toString(), kind = NoteKind.Text, title = n.optString("title"), body = n.optString("body"),
                        images = listOfNotNull(n.optString("image").takeIf { it.isNotBlank() && it != "null" }), updated = n.optLong("updated"))
                }
                val card = cardOf(n)
                val bmp = card?.let { fit(it.optString("file"), w, h)?.first } ?: cards.note(note, "Untitled note") { path -> File(path) }
                views.setImageViewBitmap(R.id.card_image, bmp)
                views.setContentDescription(R.id.card_image, note.title.ifBlank { "Note" })
                views.setOnClickPendingIntent(R.id.card_open, open(ctx, if (n != null) "note:${n.optLong("id")}" else "files"))
                if (all.size > 1) next(ctx, views, shelf, id, w)
            }
            Shelf.Recent, Shelf.Starred -> {
                val starred = shelf == Shelf.Starred
                val docs = json.optJSONArray(if (starred) "starred" else "recent").objects()
                // the desk's own Recent / document card, as the app drew it (the hand-painted card is the fallback)
                val pic = json.optJSONObject(if (starred) "starred_card" else "recent_card")
                    ?.takeIf { File(it.optString("file")).isFile }?.let { fit(it.optString("file"), w, h)?.first }
                val drawn = if (pic != null) WidgetCards.DrawnDocs(pic, emptyList()) else cards.docs(if (starred) "Starred" else "Recent", docs.map { WidgetCards.Doc(it.optString("name"), it.optString("kind"), it.optString("page").takeIf { p -> p.isNotBlank() && p != "null" }) },
                    if (starred) "Star a file and it shows here" else "The documents you open show here", starred)
                views.setImageViewBitmap(R.id.card_image, drawn.bitmap)
                views.setContentDescription(R.id.card_image, if (starred) "Starred" else "Recent")
                views.setOnClickPendingIntent(R.id.card_open, open(ctx, if (starred) "files:starred" else "files:recent"))
                for (r in drawn.rows) {
                    if (r.index >= ROWS.size) break
                    val row = ROWS[r.index]
                    val pad = (10 * ctx.resources.displayMetrics.density).toInt()
                    views.setViewVisibility(row, android.view.View.VISIBLE)
                    place(views, row, pad, r.top, w - 2 * pad, r.height)
                    views.setOnClickPendingIntent(row, open(ctx, "doc:${docs[r.index].optLong("id")}"))
                }
            }
        }
        runCatching { manager.updateAppWidget(id, views) }
    }

    /** The "next list / next note" circle in the top right corner. */
    private fun next(ctx: Context, views: RemoteViews, shelf: Shelf, id: Int, w: Int) {
        val d = ctx.resources.displayMetrics.density
        val side = (34 * d).toInt()
        val inset = (10 * d).toInt()
        views.setViewVisibility(R.id.card_next, android.view.View.VISIBLE)
        place(views, R.id.card_next, w - inset - side, inset, side, side)
        views.setContentDescription(R.id.card_next, if (shelf == Shelf.Todo) "Next list" else "Next note")
        views.setOnClickPendingIntent(R.id.card_next, broadcast(ctx, shelf, ACTION_NEXT, "$id") { putExtra(EXTRA_WIDGET, id) })
    }

    /** A tap on a list's row or on the next circle. */
    fun receive(ctx: Context, intent: Intent, shelf: Shelf) {
        val id = intent.getIntExtra(EXTRA_WIDGET, AppWidgetManager.INVALID_APPWIDGET_ID)
        if (id == AppWidgetManager.INVALID_APPWIDGET_ID) return
        val manager = AppWidgetManager.getInstance(ctx)
        when (intent.action) {
            ACTION_TOGGLE -> {
                val list = intent.getLongExtra(EXTRA_LIST, -1)
                val item = intent.getIntExtra(EXTRA_ITEM, -1)
                val done = intent.getBooleanExtra(EXTRA_DONE, true)
                val text = intent.getStringExtra(EXTRA_TEXT) ?: ""
                val json = content(ctx)
                lists(json).firstOrNull { it.optLong("id") == list }?.also { it.remove("card") }?.optJSONArray("items")?.optJSONObject(item)?.put("done", done)
                // the tick shows at once: the pill's pixels swapped with the twin's (else the card is drawn again)
                runCatching {
                    val (w, h) = size(ctx, manager, id)
                    val dark = json.optBoolean("dark", false)
                    val l = lists(json).first { it.optLong("id") == list }
                    val after = l.optJSONArray("items").objects().mapIndexed { i, o -> CheckItem(i.toString(), o.optString("text"), o.optBoolean("done")) }
                    val before = after.map { if (it.id == item.toString()) it.copy(done = !done) else it }
                    flipNow(ctx, id, w, h, dark, Note(id = list.toString(), kind = NoteKind.List, title = l.optString("title"), items = before), item)
                }
                save(ctx, json)
                // left for the app as a file of its own (see TickBox): never lost while the app reads
                com.chethan616.clearpdf.todo.TickBox.leave(
                    ctx.filesDir,
                    com.chethan616.clearpdf.todo.TickBox.line(list.toString(), item.toString(), if (done) "1" else "0", text),
                )
                feel(ctx, done)
                draw(ctx, manager, id, shelf)
            }
            ACTION_NEXT -> {
                val json = content(ctx)
                val all = if (shelf == Shelf.Todo) lists(json) else notes(json)
                if (all.isEmpty()) return
                val now = all.indexOfFirst { it.optLong("id") == picked(ctx, id) }.coerceAtLeast(0)
                pick(ctx, id, all[(now + 1) % all.size].optLong("id"))
                draw(ctx, manager, id, shelf)
            }
        }
    }

    /** The desk's ToggleOn / ToggleOff: a firm click on, a light tick off. */
    private fun feel(ctx: Context, on: Boolean) {
        runCatching {
            val v = ctx.getSystemService(Vibrator::class.java) ?: return
            v.vibrate(VibrationEffect.createPredefined(if (on) VibrationEffect.EFFECT_CLICK else VibrationEffect.EFFECT_TICK))
        }
    }
}

abstract class ShelfWidget(private val shelf: ArtefactWidgets.Shelf) : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) ArtefactWidgets.draw(context, manager, id, shelf)
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        ArtefactWidgets.draw(context, manager, id, shelf)
    }

    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            ArtefactWidgets.ACTION_TOGGLE, ArtefactWidgets.ACTION_NEXT -> ArtefactWidgets.receive(context, intent, shelf)
            else -> super.onReceive(context, intent)
        }
    }
}

class TodoWidget : ShelfWidget(ArtefactWidgets.Shelf.Todo)
class NoteWidget : ShelfWidget(ArtefactWidgets.Shelf.Note)
class RecentWidget : ShelfWidget(ArtefactWidgets.Shelf.Recent)
class StarredWidget : ShelfWidget(ArtefactWidgets.Shelf.Starred)

/** Which list or note a widget shows (the launcher opens this when it is placed or reconfigured). */
class WidgetPickActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = intent?.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID) ?: AppWidgetManager.INVALID_APPWIDGET_ID
        if (id == AppWidgetManager.INVALID_APPWIDGET_ID) return finish()
        val manager = AppWidgetManager.getInstance(this)
        // Exported (the launcher opens it): only a widget of the app's own is set up here, so another
        // app can't open the list of note and list names over itself with a made-up id.
        val info = manager.getAppWidgetInfo(id)
        if (info == null || info.provider?.packageName != packageName) return finish()
        val provider = info.provider.className
        val todo = provider.endsWith("TodoWidget")
        val shelf = if (todo) ArtefactWidgets.Shelf.Todo else ArtefactWidgets.Shelf.Note
        val json = runCatching { JSONObject(File(filesDir, "widgets.json").readText()) }.getOrElse { JSONObject() }
        val all = json.optJSONArray(if (todo) "lists" else "notes")
        val ids = ArrayList<Long>()
        val names = ArrayList<String>()
        ids.add(-1); names.add("The latest, always")
        for (i in 0 until (all?.length() ?: 0)) {
            val o = all!!.optJSONObject(i) ?: continue
            ids.add(o.optLong("id"))
            val t = o.optString("title").ifBlank { o.optString("body").lineSequence().firstOrNull { it.isNotBlank() }?.trim() ?: "" }
            names.add(t.ifBlank { if (todo) "Untitled list" else "Untitled note" })
        }
        val done = { which: Int ->
            ArtefactWidgets.pick(this, id, ids[which])
            ArtefactWidgets.draw(this, manager, id, shelf)
            setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))
            finish()
        }
        if (names.size <= 1) return done(0)
        AlertDialog.Builder(this)
            .setTitle(if (todo) "Which list?" else "Which note?")
            .setItems(names.toTypedArray()) { _, which -> done(which) }
            .setOnCancelListener { done(0) }
            .show()
    }
}
