package com.chethan616.clearpdf.ui.viewer

import androidx.compose.ui.geometry.Offset

/** Smooths sampled freehand ink while keeping its endpoints and deliberate sharp turns. */
internal fun smoothInkStroke(points: List<Offset>): List<Offset> {
    if (points.size < 3) return points.toList()

    val once = smoothInkPass(points, 0.18f)
    val twice = smoothInkPass(once, 0.10f)
    return twice.mapIndexed { index, point ->
        if (index == 0 || index == points.lastIndex) return@mapIndexed point
        val incoming = points[index] - points[index - 1]
        val outgoing = points[index + 1] - points[index]
        val lengths = incoming.getDistance() * outgoing.getDistance()
        if (lengths < 0.001f) return@mapIndexed point
        val direction = (incoming.x * outgoing.x + incoming.y * outgoing.y) / lengths
        val deliberateCorner = direction < 0.5f &&
            incoming.getDistance() >= 5f &&
            outgoing.getDistance() >= 5f
        if (deliberateCorner) points[index] else point
    }
}

private fun smoothInkPass(points: List<Offset>, strength: Float): List<Offset> {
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
        val weight = strength * (1f - cornerPreservation)
        Offset(
            point.x * (1f - 2f * weight) + (previous.x + next.x) * weight,
            point.y * (1f - 2f * weight) + (previous.y + next.y) * weight,
        )
    }
}

/** Smooth the newest live point without waiting for the gesture to finish. */
internal fun smoothLiveInkPoint(points: MutableList<Offset>) {
    if (points.size < 3) return
    val recent = points.takeLast(3)
    val smoothed = smoothInkStroke(recent)
    points[points.lastIndex - 1] = smoothed[1]
}
