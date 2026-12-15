package com.chethan616.clearpdf.ui

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.chethan616.clearpdf.R
import com.chethan616.clearpdf.ui.glass.GlassDialog
import com.chethan616.clearpdf.ui.home.scannedWebLink
import com.chethan616.clearpdf.ui.theme.clear
import java.net.URI

internal fun previewAddress(text: String): String? = scannedWebLink(text)?.takeIf {
    URI(it).rawUserInfo == null && it.none { ch -> Character.getType(ch) == Character.FORMAT.toInt() }
}

private val webAddress = Regex("""\bhttps?://[^\s<>"“”]+""", RegexOption.IGNORE_CASE)

internal fun noteWebLinks(text: String): List<Pair<IntRange, String>> =
    webAddress.findAll(text).mapNotNull { match ->
        var candidate = match.value.trimEnd('.', ',', ';', ':', '!', '?', '\'', '’')
        val unmatched = (candidate.count { it == ')' } - candidate.count { it == '(' }).coerceAtLeast(0)
        candidate = candidate.dropLast(minOf(unmatched, candidate.takeLastWhile { it == ')' }.length))
        previewAddress(candidate)?.let { (match.range.first until match.range.first + candidate.length) to it }
    }.toList()

/** Open a previously validated web address through Android. */
internal fun openWebLink(context: Context, url: String, chooseApp: Boolean = false): Boolean {
    val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE)
    return try {
        context.startActivity(if (chooseApp) Intent.createChooser(intent, null) else intent)
        true
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(context, R.string.web_no_browser, Toast.LENGTH_SHORT).show()
        false
    }
}

internal fun copyWebLink(context: Context, url: String) {
    context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("URL", url))
}

@Composable
internal fun WebLinkPreview(url: String, close: () -> Unit) {
    val context = LocalContext.current
    GlassDialog(
        onDismiss = close, title = URI(url).host,
        confirm = stringResource(R.string.web_open),
        onConfirm = {
            if (openWebLink(context, url)) close()
        },
        dismiss = stringResource(R.string.web_copy),
        onDismissButton = {
            copyWebLink(context, url)
            close()
        },
    ) {
        Text(url, color = clear.ink)
    }
}
