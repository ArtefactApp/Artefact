package com.chethan616.clearpdf.ui.notes

import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.chethan616.clearpdf.core.MdAlign
import com.chethan616.clearpdf.core.MdBlock
import com.chethan616.clearpdf.core.MdDocument
import com.chethan616.clearpdf.core.MdKind
import com.chethan616.clearpdf.core.MdSpan
import com.chethan616.clearpdf.ui.LucideIcons
import com.chethan616.clearpdf.ui.glass.Capsule
import com.chethan616.clearpdf.ui.glass.GlassMotion
import com.chethan616.clearpdf.ui.glass.RoundedRectangle
import com.chethan616.clearpdf.ui.glass.glass
import com.chethan616.clearpdf.ui.glass.pressable
import com.chethan616.clearpdf.ui.theme.Candy
import com.chethan616.clearpdf.ui.theme.ClearType
import com.chethan616.clearpdf.ui.theme.clear
import java.io.File
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** A Markdown file's blocks as list items, to look at only (Quick Preview). */
internal fun LazyListScope.markdownBlocks(doc: MdDocument, folder: File?, onLink: (String) -> Unit) {
    itemsIndexed(doc.blocks) { _, b -> MarkdownBlock(b, folder, Modifier, onTick = null, onLink = onLink) }
}

/** The body text's style on the page. */
@Composable
private fun bodyStyle(): TextStyle = ClearType.Body.copy(fontSize = 17.sp, lineHeight = 27.sp, color = clear.ink.copy(alpha = 0.94f), shadow = legibleShadow(clear))

@Composable
private fun headingStyle(level: Int): TextStyle {
    val base = bodyStyle()
    return when (level) {
        1 -> base.copy(fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.ExtraBold, color = clear.ink)
        2 -> base.copy(fontSize = 23.sp, lineHeight = 30.sp, fontWeight = FontWeight.Bold, color = clear.ink)
        3 -> base.copy(fontSize = 20.sp, lineHeight = 27.sp, fontWeight = FontWeight.Bold, color = clear.ink)
        else -> base.copy(fontSize = 18.sp, lineHeight = 26.sp, fontWeight = FontWeight.SemiBold, color = clear.ink)
    }
}

private val CodeStyle = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 14.sp, lineHeight = 21.sp)

/** How far in a block sits for each list it is in. */
private val ListIndent = 22.dp

/** The blocks' spacing: what comes between one and the next. */
private fun gapAbove(b: MdBlock) = when (b.kind) {
    MdKind.HEADING -> if (b.level <= 2u) 20.dp else 14.dp
    MdKind.ITEM -> 2.dp
    else -> 10.dp
}

/** The spans' words with their styles; links tap through [onLink]. */
private fun styled(spans: List<MdSpan>, ink: Color, onLink: ((String) -> Unit)?): AnnotatedString = buildAnnotatedString {
    spans.forEach { s ->
        val deco = listOfNotNull(
            TextDecoration.LineThrough.takeIf { s.strike },
            TextDecoration.Underline.takeIf { s.link != null },
        ).takeIf { it.isNotEmpty() }?.let { TextDecoration.combine(it) }
        val style = SpanStyle(
            fontWeight = if (s.bold) FontWeight.Bold else null,
            fontStyle = if (s.italic) FontStyle.Italic else null,
            fontFamily = if (s.code) FontFamily.Monospace else null,
            background = if (s.code) ink.copy(alpha = 0.1f) else Color.Unspecified,
            color = if (s.link != null) Candy.Sky else Color.Unspecified,
            textDecoration = deco,
        )
        val link = s.link
        if (link != null && onLink != null) {
            withLink(LinkAnnotation.Clickable(link) { onLink(link) }) { withStyle(style) { append(s.text) } }
        } else {
            withStyle(style) { append(s.text) }
        }
    }
}

/** One block drawn as the page shows it. [onTick] ticks a task (none: it can't be ticked here). */
@Composable
internal fun MarkdownBlock(b: MdBlock, folder: File?, modifier: Modifier, onTick: (() -> Unit)?, onLink: (String) -> Unit) {
    val c = clear
    val ink = c.ink
    val inset = ListIndent * b.depth.toInt().coerceAtMost(8)
    Box(Modifier.fillMaxWidth().padding(top = gapAbove(b), start = inset).then(modifier)) {
        when (b.kind) {
            MdKind.HEADING -> Text(styled(b.spans, ink, onLink), style = headingStyle(b.level.toInt()), modifier = Modifier.fillMaxWidth())
            MdKind.PARAGRAPH -> Text(styled(b.spans, ink, onLink), style = bodyStyle(), modifier = Modifier.fillMaxWidth())
            MdKind.ITEM -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
                ItemMark(b, onTick)
                Spacer(Modifier.width(12.dp))
                val done = b.checked == true
                val itemInk by animateColorAsState(if (done) ink.copy(alpha = 0.45f) else ink.copy(alpha = 0.94f), GlassMotion.settle(), label = "ink")
                Text(
                    styled(b.spans, ink, onLink),
                    style = bodyStyle().copy(color = itemInk, textDecoration = if (done) TextDecoration.LineThrough else null),
                    modifier = Modifier.weight(1f).padding(top = 2.dp),
                )
            }
            MdKind.QUOTE -> Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                Box(Modifier.width(3.dp).fillMaxHeight().clip(Capsule).background(Candy.Sky.copy(alpha = 0.7f)))
                Spacer(Modifier.width(14.dp))
                Text(styled(b.spans, ink, onLink), style = bodyStyle().copy(color = ink.copy(alpha = 0.8f), fontStyle = FontStyle.Italic), modifier = Modifier.weight(1f))
            }
            MdKind.CODE, MdKind.RAW -> Box(
                Modifier.fillMaxWidth().clip(RoundedRectangle(16.dp)).background(ink.copy(alpha = if (c.dark) 0.1f else 0.06f))
                    .horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 12.dp),
            ) {
                Text(b.spans.joinToString("") { it.text }, style = CodeStyle.copy(color = ink.copy(alpha = if (b.kind == MdKind.RAW) 0.7f else 0.9f)), softWrap = false)
            }
            MdKind.TABLE -> MdTable(b, onLink)
            MdKind.IMAGE -> MdPicture(b, folder)
            MdKind.RULE -> Box(Modifier.fillMaxWidth().padding(vertical = 8.dp).height(1.dp).background(ink.copy(alpha = 0.2f)))
        }
    }
}

/** An item's mark: a round tick for a task (as the notes' lists), else its bullet or number. */
@Composable
private fun ItemMark(b: MdBlock, onTick: (() -> Unit)?) {
    val c = clear
    val checked = b.checked
    if (checked != null) {
        val tick by animateFloatAsState(if (checked) 1f else 0f, com.chethan616.clearpdf.ui.glass.Fluid.quick(), label = "tick")
        val label = b.spans.joinToString("") { it.text }
        Box(
            Modifier.size(28.dp).then(if (onTick != null) Modifier.pressable(onTick, pressedScale = 0.8f) else Modifier).semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(24.dp).border(2.dp, c.ink.copy(alpha = 0.5f * (1f - tick)), CircleShape))
            Box(Modifier.size(24.dp).graphicsLayer { scaleX = tick; scaleY = tick }.clip(CircleShape).background(Candy.Mint), contentAlignment = Alignment.Center) {
                Icon(LucideIcons.Check, null, tint = Color.White, modifier = Modifier.size(15.dp))
            }
        }
    } else {
        val n = b.number
        Box(Modifier.width(28.dp).padding(top = 2.dp), contentAlignment = Alignment.TopCenter) {
            if (n != null) {
                Text("$n.", style = bodyStyle().copy(fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center))
            } else {
                Box(Modifier.padding(top = 10.dp).size(if (b.depth == 0u) 7.dp else 6.dp).clip(CircleShape).background(c.ink.copy(alpha = if (b.depth == 0u) 0.75f else 0.5f)))
            }
        }
    }
}

/** A table: its header row bold, each column as wide as it reads well, scrolling sideways when wide. */
@Composable
private fun MdTable(b: MdBlock, onLink: (String) -> Unit) {
    val c = clear
    val rows = b.cells.groupBy { it.row }.toSortedMap()
    val cols = b.columns.toInt().coerceAtLeast(1)
    Column(
        Modifier.clip(RoundedRectangle(16.dp)).border(1.dp, c.ink.copy(alpha = 0.14f), RoundedRectangle(16.dp)).horizontalScroll(rememberScrollState()),
    ) {
        rows.values.forEachIndexed { r, cells ->
            val header = cells.any { it.header }
            Row(Modifier.height(IntrinsicSize.Min).background(if (header) c.ink.copy(alpha = 0.08f) else if (r % 2 == 0) Color.Transparent else c.ink.copy(alpha = 0.03f))) {
                for (col in 0 until cols) {
                    val cell = cells.firstOrNull { it.col.toInt() == col }
                    val align = when (b.aligns.getOrNull(col)) {
                        MdAlign.CENTER -> TextAlign.Center
                        MdAlign.RIGHT -> TextAlign.End
                        else -> TextAlign.Start
                    }
                    Text(
                        styled(cell?.spans.orEmpty(), c.ink, onLink),
                        style = bodyStyle().copy(fontSize = 15.sp, lineHeight = 21.sp, fontWeight = if (header) FontWeight.Bold else null, textAlign = align),
                        modifier = Modifier.width(132.dp).fillMaxHeight().padding(horizontal = 12.dp, vertical = 9.dp),
                    )
                }
            }
        }
    }
}

/**
 * A picture the note shows: a data: picture, or a file beside the note when the note is a file the
 * app can see the folder of. A web picture isn't fetched (the app stays offline): its words show.
 */
@Composable
private fun MdPicture(b: MdBlock, folder: File?) {
    val c = clear
    val image by produceState<ImageBitmap?>(null, b.src, folder) {
        value = withContext(Dispatchers.IO) { runCatching { loadPicture(b.src, folder) }.getOrNull() }
    }
    val bmp = image
    if (bmp != null) {
        Image(
            bmp, b.alt,
            modifier = Modifier.fillMaxWidth().aspectRatio(bmp.width.toFloat() / bmp.height.coerceAtLeast(1)).clip(RoundedRectangle(18.dp)),
            contentScale = ContentScale.Fit,
        )
    } else {
        Row(
            Modifier.fillMaxWidth().clip(RoundedRectangle(16.dp)).background(c.ink.copy(alpha = 0.06f)).padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(LucideIcons.Images, null, tint = c.ink.copy(alpha = 0.6f), modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(10.dp))
            Text(b.alt.ifBlank { b.src }, style = bodyStyle().copy(fontSize = 15.sp, color = c.ink.copy(alpha = 0.7f)), maxLines = 2)
        }
    }
}

/** The picture at [src] (a data: address, or a path from [folder]), decoded no larger than a page needs. */
internal fun loadPicture(src: String, folder: File?): ImageBitmap? {
    val bytes: ByteArray? = when {
        src.startsWith("data:", ignoreCase = true) -> {
            val comma = src.indexOf(',')
            if (comma < 0 || !src.substring(0, comma).contains(";base64", ignoreCase = true)) null
            else android.util.Base64.decode(src.substring(comma + 1), android.util.Base64.DEFAULT)
        }
        src.contains("://") && !src.startsWith("file://", ignoreCase = true) -> null
        else -> {
            val path = android.net.Uri.decode(src.removePrefix("file://").substringBefore('?').substringBefore('#'))
            val f = File(path).takeIf { it.isAbsolute } ?: folder?.let { File(it, path) }
            f?.takeIf { it.isFile && it.canRead() && it.length() < 32L shl 20 }?.readBytes()
        }
    }
    bytes ?: return null
    val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
    android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    var sample = 1
    while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= 1600) sample *= 2
    return android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, android.graphics.BitmapFactory.Options().apply { inSampleSize = sample })?.asImageBitmap()
}
