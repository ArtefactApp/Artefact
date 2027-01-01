package com.chethan616.clearpdf.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/*
 * Larger screens (#157): a tablet or an unfolded phone is not a wider phone. Everything here leaves a
 * phone exactly as it is: each rule only starts past the widest phone.
 */

/** The widest a screen of rows and text grows (dp) before it is held to a column in the middle. */
val ReadableWidth: Dp = 720.dp

/** The widest a phone is in dp, as Android's own window size classes have it (compact < 600). */
const val PhoneMaxWidthDp = 600

/**
 * A tablet, or a phone unfolded: the window's shorter side is past the widest phone's (Android's own
 * large-screen line, sw600dp). A phone is never one, upright or turned on its side, so a rule that
 * starts here leaves every phone layout exactly as it is, either way up.
 */
@Composable
fun largeScreen(): Boolean = LocalConfiguration.current.smallestScreenWidthDp >= PhoneMaxWidthDp
