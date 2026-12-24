package com.chethan616.clearpdf.preview

import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import com.chethan616.artefact.rustui.R

private const val KEY = "quickPreviewPreferredApps"

internal fun preferredApps(context: Context): Set<String> =
    context.getSharedPreferences("app", Context.MODE_PRIVATE).getStringSet(KEY, emptySet()).orEmpty()

private fun viewers(context: Context, mime: String): Map<String, String> {
    val pm = context.packageManager
    val query = Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse("content://${context.packageName}.files/document"), mime)
    return pm.queryIntentActivities(query, PackageManager.MATCH_DEFAULT_ONLY)
        .filter { it.activityInfo.exported }
        .associate { it.activityInfo.packageName to it.activityInfo.applicationInfo.loadLabel(pm).toString() }
        .plus(context.packageName to context.getString(R.string.app_name))
        .entries.sortedBy { it.value.lowercase() }.associate { it.toPair() }
}

internal fun preferredTargets(context: Context, selected: Set<String>, mime: String) =
    viewers(context, mime).filterKeys { it in selected }

internal fun openInPreferredApp(uri: Uri, mime: String, pkg: String): Intent =
    Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime).setPackage(pkg)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
