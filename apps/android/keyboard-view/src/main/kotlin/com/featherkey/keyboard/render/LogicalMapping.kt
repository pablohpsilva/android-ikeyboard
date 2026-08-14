package com.featherkey.keyboard.render

/*
 * Mapping between the board's pixels and the core's logical key space.
 *
 * Extracted from KeyboardView so the file stays under the 500-line fitness
 * limit (ARCH §4), the same reason render/HeightAnimation.kt exists. Both
 * functions read `cells` and nothing else mutable, so unlike the height
 * animation they need no state left behind on the view.
 */

import android.graphics.PointF
import com.featherkey.keyboard.KeyboardView

/**
 * The finger's pixel x, mapped to a logical-space point by piecewise-linear
 * interpolation across [cell]'s letter row (through each key's logical
 * centre), extrapolating past the end keys. This keeps the map continuous
 * across key boundaries — a touch between two keys resolves to a logical
 * point between their centres — so the core's adaptive tap model can decide
 * the winner. The logical y is the row's, since taps rarely cross rows.
 */
internal fun KeyboardView.logicalTouch(cell: Cell.Letter, tx: Float): PointF {
    val row = cells.asSequence()
        .filterIsInstance<Cell.Letter>()
        .filter { kotlin.math.abs(it.rect.top - cell.rect.top) < 1f }
        .sortedBy { it.rect.centerX() }
        .toList()
    if (row.size < 2) {
        val sx = if (cell.rect.width() > 0f) cell.lw / cell.rect.width() else 1f
        return PointF(cell.lx + (tx - cell.rect.centerX()) * sx, cell.ly)
    }
    var i = 0
    while (i < row.size - 2 && tx >= row[i + 1].rect.centerX()) i++
    val lo = row[i]; val hi = row[i + 1]
    val cxLo = lo.rect.centerX(); val cxHi = hi.rect.centerX()
    val t = if (cxHi != cxLo) (tx - cxLo) / (cxHi - cxLo) else 0f
    return PointF(lo.lx + t * (hi.lx - lo.lx), cell.ly)
}

internal fun KeyboardView.letterCenters(): Map<Char, PointF> {
    val m = HashMap<Char, PointF>()
    for (cell in cells) if (cell is Cell.Letter && cell.label.length == 1) {
        m[cell.label.first().lowercaseChar()] = PointF(cell.rect.centerX(), cell.rect.centerY())
    }
    return m
}
