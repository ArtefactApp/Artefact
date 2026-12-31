package com.chethan616.clearpdf.ui.glass

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.isSpecified
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.chethan616.clearpdf.ui.theme.clear
import com.kyant.backdrop.drawBackdrop
import com.kyant.backdrop.effects.blur
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The ink drawn on a glass control: white on a candy tint, else the theme's ink. */
val LocalGlassInk = androidx.compose.runtime.compositionLocalOf { Color.Unspecified }

/**
 * The pressable glass both buttons share: refracts [LocalBackdrop], swells, leans, blooms and jiggles,
 * ticks once. A long-press only arms [onLongClick]; it runs when the finger lifts.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Modifier.glassControl(
    shape: Shape,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)?,
    tint: Color,
    surface: Color,
    blur: Dp,
    label: String?,
    fill: (() -> Color)? = null,
    tap: Feel? = Feel.Tap,
    bloom: Boolean = true,
    tintAt: (() -> Color)? = null,
    candyBase: Boolean = true,
    adaptWash: Boolean = true,
    /** Told the control's surround reading (the morph that grows out of a round button carries it on). */
    aroundOut: ((SurroundLuminance?) -> Unit)? = null,
    /** A hairline round it ([InkProbe.edge]), read while drawing. */
    edge: () -> Color = { Color.Unspecified },
    /** How much it is over light print ([InkProbe.lift]): its glass is lifted to white, read while drawing. */
    lift: () -> Float = { 0f },
): Modifier {
    val backdrop = LocalBackdrop.current
    if (solidGlass) {
        val panel = clear.solidPanel
        return clip(shape).drawBehind {
            val accent = tintAt?.invoke() ?: tint
            drawRect(if (accent.isSpecified) accent.compositeOver(panel) else panel)
            if (surface.isSpecified) drawRect(surface)
            fill?.invoke()?.let { drawRect(it) }
        }.pressable(onClick, onLongClick, feel = tap)
            .then(if (label == null) Modifier else Modifier.semantics { contentDescription = label })
    }
    // Adaptive luminance on: the glass reads the screen around it and turns to suit, its frost,
    // colour and tint set by that instead of the glass preset. [adaptWash] false keeps the milk or
    // smoke off a control whose ink is the caller's (a chip's label), where only the glass adapts.
    val around = rememberSurroundLuminance()
    aroundOut?.invoke(around)
    val scope = rememberCoroutineScope()
    val haptics = LocalHaptics.current
    val currentHaptics by rememberUpdatedState(haptics)
    val hasLongClick by rememberUpdatedState(onLongClick != null)
    val highlight = remember(scope, bloom) {
        InteractiveHighlight(scope, longPressExpand = bloom, onLongPressExpand = {
            if (!hasLongClick) currentHaptics?.play(Feel.Bloom)
        })
    }
    // an overlay opening (often by this very press) settles the press at once, so the scene under the
    // overlay stops changing and isn't redrawn under it frame after frame
    val overlays = LocalGlassOverlayHost.current
    if (overlays != null) LaunchedEffect(overlays, highlight) {
        androidx.compose.runtime.snapshotFlow { overlays.entries.isNotEmpty() }.collect { if (it) highlight.settle() }
    }
    val source = remember { MutableInteractionSource() }
    val armed = remember { booleanArrayOf(false) }
    val currentLongClick by rememberUpdatedState(onLongClick)
    LaunchedEffect(source) {
        source.interactions.collect { i ->
            when (i) {
                is PressInteraction.Release -> if (armed[0]) { armed[0] = false; currentLongClick?.invoke() }
                is PressInteraction.Cancel -> armed[0] = false
            }
        }
    }
    val style = if (around != null) GlassSettings.style.adaptiveBase else GlassSettings.style
    return this
        .then(around?.modifier ?: Modifier)
        .drawBackdrop(
            backdrop = backdrop,
            shape = { shape },
            shadow = null,
            effects = {
                if (around != null) adaptiveGlassEffects(style, around.value, blur.toPx(), 12f.dp.toPx(), 24f.dp.toPx())
                else glassEffects(style, blur.toPx(), 12f.dp.toPx(), 24f.dp.toPx())
                // over a white page of print: a little frost and lifted to white glass, not grey smudges
                lift().let { if (it > 0.01f) { blur(6.dp.toPx() * it); pageLift(it) } }
            },
            highlight = { glassHighlight(style) },
            layerBlock = { liquidPressTransform(highlight) },
            onDrawSurface = {
                // tintAt is read here, while drawing, so a colour that follows a pager recomposes nothing
                val t = tintAt?.invoke() ?: tint
                if (t.isSpecified) {
                    // a soft white base first, so the candy comes out vivid over dark and light alike
                    if (candyBase) drawRect(Color.White.copy(alpha = 0.42f))
                    drawRect(t, blendMode = BlendMode.Hue)
                    drawRect(t.copy(alpha = if (candyBase) 0.8f else 0.75f))
                } else if (around != null && adaptWash) {
                    drawRect(adaptiveWash(around.value).let { it.copy(alpha = it.alpha * 0.7f) })
                }
                if (surface.isSpecified) drawRect(surface.glassTint(style))
                // read here, while drawing, so a colour animating in changes pixels and recomposes nothing
                val f = fill?.invoke()
                if (f != null && f.alpha > 0f) drawRect(f)
                drawGlassEdge(shape, edge())
            },
        )
        .focusRing(source, corner = 100.dp)
        .combinedClickable(
            interactionSource = source,
            indication = null,
            role = Role.Button,
            onClick = { if (tap != null && highlight.expandProgress < 0.5f) haptics?.play(tap); onClick() },
            onLongClick = if (onLongClick != null) ({ armed[0] = true; haptics?.play(Feel.Bloom) }) else null,
        )
        .then(highlight.modifier)
        .then(highlight.gestureModifier)
        .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier)
}

/**
 * A glass capsule. With [tint] it's the vivid candy button (white ink); without, a neutral pill.
 */
@Composable
fun GlassPill(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = Color.Unspecified,
    surface: Color = Color.Unspecified,
    height: Dp = 48.dp,
    blur: Dp = 2.dp,
    horizontalPadding: Dp = 16.dp,
    onLongClick: (() -> Unit)? = null,
    label: String? = null,
    tintAt: (() -> Color)? = null,
    tap: Feel? = Feel.Tap,
    content: @Composable RowScope.() -> Unit,
) {
    val candy = tint.isSpecified || tintAt != null
    val probe = if (candy) InkProbe(Modifier, Color.White) else rememberGlassInk(clear.ink)
    CompositionLocalProvider(LocalGlassInk provides probe.color) {
        Row(
            modifier
                .then(probe.modifier)
                .glassControl(ChromeCapsule, onClick, onLongClick, tint, if (tintAt != null) Color.Unspecified else surface, blur, label, tap = tap, bloom = true, tintAt = tintAt, edge = { probe.edge }, lift = { probe.lift })
                .height(height)
                .padding(horizontal = horizontalPadding),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
            content = content,
        )
    }
}

/**
 * The old app's capsule, continuous corners and all, for chrome that stays put (pills, bars): a path
 * clip costs nothing there. Chips and cards that scroll use the circular [Capsule].
 */
val ChromeCapsule = com.kyant.shapes.Capsule

/** The old app's header circle: 40 dp of natural glass (no wash), so every header reads the same. */
val HeaderButtonSize = 40.dp

/** A round glass button, usually an icon. */
@Composable
fun GlassCircle(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = HeaderButtonSize,
    tint: Color = Color.Unspecified,
    surface: Color = Color.Unspecified,
    onLongClick: (() -> Unit)? = null,
    label: String? = null,
    ink: Color = Color.Unspecified,
    tap: Feel? = Feel.Tap,
    /** [tint] painted solid over the glass instead of blended into it, so a white glyph keeps its contrast over a white page. */
    solid: Boolean = false,
    content: @Composable () -> Unit,
) {
    // over a document the glyph takes dark or white ink from the page around it, as the old app's
    val probe = if (tint.isSpecified) InkProbe(Modifier, Color.White) else rememberGlassInk(if (ink.isSpecified) ink else clear.ink)
    // where it is, so a menu it opens can grow out of it (MorphButtonSurface) and it can step aside meanwhile
    var at by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    val glyph by androidx.compose.runtime.rememberUpdatedState(content)
    val inkNow = probe.color
    // its adaptive reading, for the morph to wear the very same glass at the button's end
    val around = androidx.compose.runtime.remember { arrayOfNulls<SurroundLuminance>(1) }
    androidx.compose.runtime.DisposableEffect(at, GlassSettings.adaptive) {
        val r = at
        if (r != null) {
            MorphAnchors.register(r) { CompositionLocalProvider(LocalGlassInk provides inkNow) { glyph() } }
            MorphAnchors.setTint(r, tint, solid)
            MorphAnchors.setSurround(r, around[0])
        }
        onDispose { if (r != null) { MorphAnchors.unregister(r); MorphAnchors.setSurround(r, null) } }
    }
    CompositionLocalProvider(LocalGlassInk provides probe.color) {
        Box(
            modifier.then(probe.modifier)
                .onGloballyPositioned { at = it.boundsInWindow() }
                // stepped aside while its glass is a menu: not drawn at all (a layer's alpha alone left it in
                // the copy of the screen the menu's glass bends, where the lens smeared its glyph)
                .drawWithContent { if (at?.let { MorphAnchors.hides(it) } != true) drawContent() }
                .size(size).glassControl(CircleShape, onClick, onLongClick, tint, surface, 2.dp, label, fill = if (solid && tint.isSpecified) ({ tint }) else null, tap = tap, bloom = true, candyBase = false, aroundOut = { around[0] = it }, edge = { probe.edge }, lift = { probe.lift }),
            contentAlignment = Alignment.Center,
        ) { content() }
    }
}

/**
 * A small glass capsule that holds anything (a filter, a count, a checklist row, a fan item): the very
 * glass of [GlassPill], Back and the menu buttons, so it swells, leans and blooms the same way.
 * [fill] is an optional colour over the glass (a chosen chip's lemon, a ticked row), read while
 * drawing so it can animate for free. [tap] is the haptic on a tap; null leaves it to the caller.
 * [bloom] false keeps a long press from growing a control that has no long-press job.
 */
@Composable
fun GlassChip(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    height: Dp = 40.dp,
    // natural glass, as the header circles and the old app's chips: no wash of its own
    surface: Color = Color.Unspecified,
    fill: (() -> Color)? = null,
    blur: Dp = 2.dp,
    contentPadding: PaddingValues = PaddingValues(horizontal = 16.dp),
    horizontalArrangement: Arrangement.Horizontal = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
    tap: Feel? = Feel.Tap,
    bloom: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    label: String? = null,
    ink: Color = clear.ink,
    // [height] as the least, the chip growing with its words (large text in Settings ▸ Display)
    grow: Boolean = false,
    content: @Composable RowScope.() -> Unit,
) {
    CompositionLocalProvider(LocalGlassInk provides ink) {
        Row(
            modifier
                .glassControl(Capsule, onClick, onLongClick, Color.Unspecified, surface, blur, label, fill, tap, bloom, adaptWash = false)
                .then(if (grow) Modifier.heightIn(min = height) else Modifier.height(height))
                .padding(contentPadding),
            horizontalArrangement = horizontalArrangement,
            verticalAlignment = Alignment.CenterVertically,
            content = content,
        )
    }
}
