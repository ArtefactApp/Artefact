package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset

/** Smooths sampled freehand ink while keeping its endpoints and deliberate sharp turns. */
internal fun smoothInkStroke(points: List<Offset>): List<Offset> {
    if (points.size < 3) return points.toList()

    return points.mapIndexed { index, point ->
        if (index == 0 || index == points.lastIndex) return@mapIndexed point
        val previous = points[index - 1]
        val next = points[index + 1]
        val incoming = point - previous
        val outgoing = next - point
        val lengths = incoming.getDistance() * outgoing.getDistance()
        if (lengths < 0.001f) return@mapIndexed point

        val direction = (incoming.x * outgoing.x + incoming.y * outgoing.y) / lengths
        val cornerPreservation = ((0.5f - direction) / 1.5f).coerceIn(0f, 1f)
        val weight = 0.18f * (1f - cornerPreservation)
        Offset(
            point.x * (1f - 2f * weight) + (previous.x + next.x) * weight,
            point.y * (1f - 2f * weight) + (previous.y + next.y) * weight,
        )
    }
}
