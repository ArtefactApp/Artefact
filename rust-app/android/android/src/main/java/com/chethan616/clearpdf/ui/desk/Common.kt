package com.chethan616.clearpdf.ui.desk

import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.chethan616.clearpdf.ui.theme.Candy
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The badge a file without a picture wears: its own extension (XLSX, CSV, DOCX, PPT, TXT) on its
 * kind's colour, as the office suites colour them; PDF on tomato for a PDF or a name that says nothing.
 */
internal fun kindBadge(name: String?): Pair<String, Color> {
    val ext = name?.substringAfterLast('.', "")?.uppercase().orEmpty()
    return when (name?.let { com.chethan616.clearpdf.engine.DocumentTypes.kindOf(it) }) {
        com.chethan616.clearpdf.engine.DocumentTypes.Kind.Sheets -> ext to Color(0xFF1E9E5A)
        com.chethan616.clearpdf.engine.DocumentTypes.Kind.Word -> ext to Color(0xFF2F6FED)
        com.chethan616.clearpdf.engine.DocumentTypes.Kind.Slides -> ext to Color(0xFFE8672C)
        com.chethan616.clearpdf.engine.DocumentTypes.Kind.Text -> ext to Color(0xFF6B7280)
        com.chethan616.clearpdf.engine.DocumentTypes.Kind.Images -> ext to Candy.Grape
        com.chethan616.clearpdf.engine.DocumentTypes.Kind.MindMaps -> ext to Candy.Bubblegum
        else -> "PDF" to Candy.Tomato
    }
}
