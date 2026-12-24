package com.chethan616.clearpdf.ui.glass

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.util.lerp
import com.chethan616.clearpdf.ui.LucideIcons
import com.chethan616.clearpdf.ui.theme.Candy
import com.chethan616.clearpdf.ui.theme.ClearType
import com.chethan616.clearpdf.ui.theme.clear
import com.kyant.backdrop.floatingLayer
import kotlin.math.roundToInt
import kotlin.math.tanh
import kotlinx.coroutines.launch

/** An item of a [GlassMenu]. */
data class GlassMenuItem(
    val label: String,
    val icon: ImageVector? = null,
    val destructive: Boolean = false,
    /** A small heading above this row, drawn when it differs from the row before it. */
    val section: String? = null,
    /** What the row's right edge shows: nothing, a chevron, or a switch. */
    val trail: MenuTrail = MenuTrail.None,
    val onClick: () -> Unit,
)

/** What a menu row shows at its right edge. */
sealed interface MenuTrail {
    /** Nothing: the row itself is the action. */
    object None : MenuTrail

    /** The row opens a sheet or a panel of its own. */
    object Chevron : MenuTrail

    /** An on/off, drawn as the app's glass switch; the row's action flips it. */
    data class Switch(val on: Boolean) : MenuTrail
}

/**
 * A popover menu anchored to [anchor] (window bounds of its trigger): unfolds from the trigger's
 * corner, width first then height, and folds away on a tap outside or Back.
 */
/** How long a chosen menu item waits for the menu to fold away (its dismiss tween, about 260 ms). */
private const val MenuGoneMillis = 220L

// Menus are their own glass material.  A neutral wash lets a PDF, picture, or wallpaper supply the
// reflected colour instead of imposing the app theme's blue frost over every context.
// Lighter than before (0.72 / 0.58 over a ×3 blur read as a painted card): the menu is glass again,
// what is behind it showing through as soft colour, in both themes.
private val MenuLightWash = Color.White.copy(alpha = 0.50f)

private val MenuDarkWash = Color(0xFF101014).copy(alpha = 0.54f)

/**
 * The card every menu and popover is made of (the desk's menus, the viewer's selection and page
 * menus, More tools): one frosted glass, whatever the user's glass preset, so no menu comes out
 * clear, prismatic or painted where the others are frosted. With Settings ▸ Liquid glass ▸ Adaptive
 * luminance it reads what is behind it and takes light glass and dark ink, or dark glass and white
 * ink, to suit; its rows take their ink from [LocalGlassInk] / [LocalMenuInk].
 */
@Composable
fun MenuCard(modifier: Modifier = Modifier, shape: androidx.compose.ui.graphics.Shape = RoundedRectangle(24.dp), content: @Composable ColumnScope.() -> Unit) {
    val c = clear
    val luminance = rememberGlassLuminance()
    GlassCard(
        // unseen for the frame or two it takes to read what is behind it (see [GlassLuminance]);
        // a hairline rim and a soft shadow keep its edge where the card crosses from a white page
        // onto the dark ground behind it, where a wash alone has no edge at all
        modifier
            .graphicsLayer {
                alpha = if (luminance == null || luminance.measured) 1f else 0f
                shadowElevation = 10.dp.toPx()
                this.shape = shape
                clip = false
            }
            .border(1.dp, if (c.dark) Color.White.copy(alpha = 0.16f) else c.ink.copy(alpha = 0.10f), shape),
        shape = shape,
        wash = if (c.dark) MenuDarkWash else MenuLightWash,
        blur = 16.dp,
        // the user's own glass (Settings ▸ Liquid glass), lifted or dimmed a touch for its ink, as every
        // other surface (it used to be a fixed frost of its own); Adaptive luminance adds the rest
        styleOverride = GlassSettings.style.copy(brightness = GlassSettings.style.brightness + if (c.dark) -0.3f else 0.08f),
        luminance = luminance,
    ) {
        val ink = adaptiveInk(luminance, c.ink)
        CompositionLocalProvider(LocalGlassInk provides ink, LocalMenuInk provides ink) { content() }
    }
}

/** The small heading that starts a menu's section: [GlassMenuItem.section] puts one above its row. */
@Composable
internal fun MenuSectionLabel(text: String) {
    Text(
        text,
        style = ClearType.Eyebrow,
        color = LocalGlassInk.current.copy(alpha = 0.55f),
        modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 2.dp),
    )
}

/**
 * A menu row's face, the same in every menu: the glyph first, its words beside it, then whatever the
 * row's right edge shows ([GlassMenuItem.trail]) — a chevron for a row that opens its own sheet, the
 * glass switch for an on/off, nothing for a row that simply acts.
 *
 * The row's own press belongs to the caller — or, when its right edge is the control ([onPress]),
 * to the glyph and the words alone: a switch never consumes a tap, so a pressable row around one
 * would run the row's action too and flip the setting twice (which is no flip at all).
 */
@Composable
internal fun RowScope.MenuRowFace(item: GlassMenuItem, onPress: (() -> Unit)? = null) {
    val ink = LocalGlassInk.current
    val face: @Composable RowScope.() -> Unit = {
        if (item.icon != null) {
            Icon(
                item.icon, null,
                tint = if (item.destructive) Candy.Tomato else ink.copy(alpha = 0.85f),
                modifier = Modifier.size(20.dp),
            )
            Spacer(Modifier.width(12.dp))
        }
        Text(
            item.label,
            style = ClearType.Body,
            color = if (item.destructive) Candy.Tomato else ink,
            modifier = Modifier.weight(1f),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
    if (onPress != null) {
        Row(Modifier.weight(1f).pressable(onPress), verticalAlignment = Alignment.CenterVertically, content = face)
    } else {
        face()
    }
    when (val trail = item.trail) {
        MenuTrail.None -> Unit
        MenuTrail.Chevron -> {
            Spacer(Modifier.width(8.dp))
            Icon(LucideIcons.ChevronRight, null, tint = ink.copy(alpha = 0.4f), modifier = Modifier.size(16.dp))
        }
        is MenuTrail.Switch -> {
            Spacer(Modifier.width(10.dp))
            GlassToggle(trail.on, { item.onClick() }, accent = Candy.Sky)
        }
    }
}

/** [items] as menu rows, each section's rows under its own small heading. */
@Composable
internal fun MenuRows(items: List<GlassMenuItem>, onChoose: (GlassMenuItem) -> Unit) {
    var section: String? = null
    items.forEach { item ->
        item.section?.let { if (it != section) MenuSectionLabel(it) }
        section = item.section
        // a row whose switch is its right edge is pressed on its words alone (see [MenuRowFace])
        val switching = item.trail is MenuTrail.Switch
        Row(
            Modifier.fillMaxWidth()
                .then(if (switching) Modifier else Modifier.pressable({ onChoose(item) }))
                .heightIn(min = 48.dp)
                .padding(horizontal = 16.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            MenuRowFace(item, onPress = if (switching) ({ item.onClick() }) else null)
        }
    }
}

/**
 * Whether the window has changed size since the caller was first composed: turned between portrait
 * and landscape, or resized in split screen (#157). A menu is placed by where its button was, so from
 * then on it is out of place (beside where the button used to be, or off the screen altogether).
 */
@Composable
internal fun windowResized(): Boolean {
    val config = androidx.compose.ui.platform.LocalConfiguration.current
    val now = config.screenWidthDp to config.screenHeightDp
    val first = remember { now }
    return now != first
}

@Composable
fun GlassMenu(
    anchor: Rect,
    onDismiss: () -> Unit,
    items: List<GlassMenuItem>,
) {
    // opened from a round glass button: that button's glass becomes the menu (MorphButtonSurface)
    if (isMorphAnchor(anchor, LocalDensity.current)) {
        MorphButtonSurface(anchor, open = true, onDismiss = onDismiss, onGone = {}, items = items)
        return
    }
    var closing by remember { mutableStateOf(false) }
    GlassMenuLayout(anchor, onDismiss) {
        Spacer(Modifier.height(6.dp))
        MenuRows(items) { item ->
            if (!closing) {
                closing = true
                onDismiss()
                android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ item.onClick() }, MenuGoneMillis)
            }
        }
        Spacer(Modifier.height(6.dp))
    }
}

/** Same anchored frost and rounded shape as [GlassMenu], with room for a preserved custom layout. */
@Composable
fun GlassMenuLayout(
    anchor: Rect,
    onDismiss: () -> Unit,
    width: Dp = 236.dp,
    maxHeight: Dp = 480.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    GlassMenuLayoutContent(anchor, onDismiss, width, menuMaxHeight(maxHeight)) { content() }
}

@Composable
private fun GlassMenuLayoutContent(
    anchor: Rect,
    onDismiss: () -> Unit,
    width: Dp,
    maxHeight: Dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = clear
    GlassOverlay(animatesOut = true) {
        val leaving = LocalOverlayPresence.current?.leaving == true
        BackHandler(enabled = !leaving, onBack = onDismiss)
        // the window turned under it (#157): its button is elsewhere now, so it goes at once
        val resized = windowResized()
        LaunchedEffect(resized) { if (resized) onDismiss() }
        val host = LocalGlassOverlayHost.current ?: return@GlassOverlay
        val bars = WindowInsets.systemBars
        val view = LocalView.current
        // unfolds out of its button like a drop of gel: width first, the height a beat behind, each on
        // a glass spring (Settings ▸ Motion) that swells a little past rest and settles;
        // folding back into the button is quick and never bounces
        // (a spring both ways: closed mid-swing it carries its speed on instead of starting a new
        // curve from a standstill, and the screens' curve from Settings no longer reaches the glass)
        val appear = rememberOverlayAppear(enter = GlassMotion.unfold(), exit = GlassMotion.fold())
        val lag = remember { Animatable(0f) }
        LaunchedEffect(leaving) {
            if (!leaving) lag.animateTo(1f, GlassMotion.unfoldLag()) else lag.animateTo(0f, GlassMotion.fold())
        }
        Box(Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onDismiss))
        val local = Rect(host.windowToLocal(anchor.topLeft), host.windowToLocal(anchor.bottomRight))
        val margin = with(LocalDensity.current) { 12.dp.toPx() }
        var fromRight by remember { mutableStateOf(true) }
        var fromBelow by remember { mutableStateOf(true) }
        Layout(
            content = {
                MenuCard(
                    Modifier
                        .width(width)
                        .floatingLayer {
                            val p = appear.value
                            scaleX = lerp(0.5f, 1f, p).coerceAtLeast(0.2f)
                            scaleY = lerp(0.35f, 1f, lag.value).coerceAtLeast(0.2f)
                            transformOrigin = TransformOrigin(if (fromRight) 1f else 0f, if (fromBelow) 0f else 1f)
                            alpha = if (resized) 0f else (p * 1.6f).coerceIn(0f, 1f)
                        },
                ) {
                    Column(Modifier.heightIn(max = maxHeight).fadingVerticalScroll(), content = content)
                }
            },
            modifier = Modifier.fillMaxSize(),
        ) { measurables, constraints ->
            val p = measurables.first().measure(Constraints(maxWidth = constraints.maxWidth, maxHeight = constraints.maxHeight))
            // the system bars are in the way only where this portal reaches under them: the app's does,
            // a card's (Quick Preview) doesn't. Positions stay in the portal's own space, unshifted.
            val origin = host.originInWindow
            val root = view.rootView
            val barTop = (bars.getTop(this) - origin.y).coerceAtLeast(0f)
            val barBottom = (bars.getBottom(this) - (root.height - origin.y - constraints.maxHeight)).coerceAtLeast(0f)
            val barLeft = (bars.getLeft(this, layoutDirection) - origin.x).coerceAtLeast(0f)
            val barRight = (bars.getRight(this, layoutDirection) - (root.width - origin.x - constraints.maxWidth)).coerceAtLeast(0f)
            layout(constraints.maxWidth, constraints.maxHeight) {
                val right = local.center.x > constraints.maxWidth / 2f
                fromRight = right
                val x = if (right) (local.right - p.width) else local.left
                val below = local.bottom + 6f + p.height < constraints.maxHeight - barBottom - margin
                fromBelow = below
                val y = if (below) local.bottom + 6f else local.top - 6f - p.height
                val minX = barLeft + margin
                val maxX = (constraints.maxWidth - barRight - p.width - margin).coerceAtLeast(minX)
                val minY = barTop + margin
                val maxY = (constraints.maxHeight - barBottom - p.height - margin).coerceAtLeast(minY)
                p.place(IntOffset(x.coerceIn(minX, maxX).roundToInt(), y.coerceIn(minY, maxY).roundToInt()))
            }
        }
    }
}

/**
 * A toast: a glass capsule that rises in above the dock, with an optional candy action.
 *
 * A toast lands on anything (the wallpaper, a white page, a black slide), so it always reads what is
 * behind it and takes light glass with dark ink or dark glass with white ink, whatever the theme and
 * the Adaptive luminance setting: the theme's frost over a black page came out a grey slab. Its lens
 * is the buttons' own (Back, More), so it bends its edges as they do.
 */
@Composable
fun GlassToast(text: String, action: String?, onAction: () -> Unit, modifier: Modifier = Modifier) {
    val c = clear
    val appear = remember { Animatable(0f) }
    LaunchedEffect(Unit) { appear.animateTo(1f, GlassMotion.morph()) }
    val luminance = rememberGlassLuminance(enabled = true)
    val ink = adaptiveInk(luminance, c.ink)
    Row(
        modifier
            .floatingLayer {
                val p = appear.value
                translationY = (1f - p) * 24.dp.toPx()
                alpha = p.coerceIn(0f, 1f)
            }
            .widthIn(max = 520.dp)
            .glass(Capsule, c.frost, blur = 12.dp, lensHeight = 12.dp, lensAmount = 24.dp, luminance = luminance)
            .padding(start = 20.dp, end = if (action != null) 6.dp else 20.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, style = ClearType.Label, color = ink, modifier = Modifier.weight(1f, fill = false).padding(vertical = 8.dp), maxLines = 3)
        if (action != null) {
            Spacer(Modifier.width(10.dp))
            GlassPill(onClick = onAction, tint = Candy.Sky, height = 38.dp, horizontalPadding = 14.dp) {
                Text(action, style = ClearType.Label, color = Color.White)
            }
        }
    }
}
