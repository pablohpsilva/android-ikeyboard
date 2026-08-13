package com.featherkey.keyboard.render

/*
 * The emoji page: its own geometry, draw and tap-vs-drag scroll model, all
 * independent of the cell grid. Extracted from KeyboardView unchanged.
 *
 * The `emoji*` scroll state stays on the view — an extension property cannot
 * carry a backing field — and so, with it, does the `emojiCategories` setter
 * that clamps `emojiTab` against the live category count (BR-44).
 */

import android.graphics.Canvas
import android.graphics.RectF
import android.view.MotionEvent
import com.featherkey.keyboard.FunctionKey
import com.featherkey.keyboard.KeyboardView

/** Tab glyph for the emoji page's recents tab (system emoji font). */
internal const val RECENTS_GLYPH = "🕙" // 🕙

/**
 * The emoji page's geometry, computed once and shared by its draw and touch
 * paths so both agree on where the tabs, grid cells and control bar sit.
 */
internal class EmojiLayout(
    val tabCount: Int, val tabBottom: Float,
    val gridTop: Float, val gridBottom: Float,
    val cols: Int, val cellW: Float, val cellH: Float, val contentH: Float,
    val abc: RectF, val recents: RectF, val backspace: RectF,
)

internal val KeyboardView.emojiTabHeight get() = dp(44f)
internal val KeyboardView.emojiDragThreshold get() = dp(8f)

/** The active tab's emoji: recents for tab 0, else the category's list. */
internal fun KeyboardView.emojiList(): List<String> =
    if (emojiTab == 0) recents else emojiCategories[emojiTab - 1].emojis

/** The glyph for tab [i] — a clock for recents (0), else the category's tab glyph. */
internal fun KeyboardView.emojiTabGlyph(i: Int): String =
    if (i == 0) RECENTS_GLYPH else emojiCategories[i - 1].tabGlyph

internal fun KeyboardView.emojiLayout(): EmojiLayout {
    val w = width.toFloat(); val h = height.toFloat()
    val tabCount = 1 + emojiCategories.size
    val tabBottom = emojiTabHeight
    // A single control bar sits at the bottom, above the band held clear for the
    // system's IME nav buttons; the grid fills everything between it and the tab
    // band. Uses the same [bottomBand] as the key grid so the emoji page's
    // backspace cannot end up under the switcher when the letter page's is clear.
    val barTop = h - bottomBand - funcRowHeight
    val gridW = w - sideMargin * 2
    val cols = maxOf(1, (gridW / dp(46f)).toInt())
    val cellW = gridW / cols
    val cellH = cellW
    val rows = (emojiList().size + cols - 1) / cols
    val contentH = rows * cellH
    // Control bar: [ABC] [recents] … [backspace], keys sized like a func row.
    val baseKeyW = (gridW - keyGap * 9) / 10f
    val fSideW = baseKeyW * 2f
    val barKt = barTop + rowGap / 2f
    val barKb = h - bottomBand - rowGap / 2f
    val abc = RectF(sideMargin, barKt, sideMargin + fSideW, barKb)
    val recLeft = sideMargin + fSideW + keyGap
    val recents = RectF(recLeft, barKt, recLeft + fSideW, barKb)
    val backspace = RectF(w - sideMargin - fSideW, barKt, w - sideMargin, barKb)
    return EmojiLayout(tabCount, tabBottom, tabBottom, barTop, cols, cellW, cellH, contentH, abc, recents, backspace)
}

internal fun KeyboardView.drawEmojiPage(canvas: Canvas, c: Palette): Unit = with(painter) {
    val L = emojiLayout()
    val maxScroll = maxOf(0f, L.contentH - (L.gridBottom - L.gridTop))
    emojiScrollY = emojiScrollY.coerceIn(0f, maxScroll)

    // Category tab band + its baseline divider, active tab underlined in accent.
    canvas.drawLine(0f, L.tabBottom, width.toFloat(), L.tabBottom, dividerPaint)
    labelPaint.color = c.label
    labelPaint.textSize = emojiTabHeight * 0.5f
    val tabW = width / L.tabCount.toFloat()
    val tabCy = L.tabBottom / 2f - (labelPaint.ascent() + labelPaint.descent()) / 2f
    for (i in 0 until L.tabCount) {
        canvas.drawText(emojiTabGlyph(i), tabW * (i + 0.5f), tabCy, labelPaint)
    }
    iconFill.color = c.accent
    canvas.drawRect(tabW * emojiTab + tabW * 0.3f, L.tabBottom - dp(3f),
        tabW * emojiTab + tabW * 0.7f, L.tabBottom - dp(1f), iconFill)

    // The scrollable grid, clipped to its band; skip rows scrolled out of view.
    val emojis = emojiList()
    canvas.save()
    canvas.clipRect(0f, L.gridTop, width.toFloat(), L.gridBottom)
    if (emojis.isEmpty()) {
        labelPaint.color = c.hint
        labelPaint.textSize = dp(15f)
        val my = (L.gridTop + L.gridBottom) / 2f - (labelPaint.ascent() + labelPaint.descent()) / 2f
        canvas.drawText("No recent emoji yet", width / 2f, my, labelPaint)
    } else {
        labelPaint.color = c.label
        labelPaint.textSize = minOf(L.cellW, L.cellH) * 0.62f
        for (i in emojis.indices) {
            val cx = sideMargin + (i % L.cols) * L.cellW + L.cellW / 2f
            val cy = L.gridTop - emojiScrollY + (i / L.cols) * L.cellH + L.cellH / 2f
            if (cy + L.cellH / 2f < L.gridTop || cy - L.cellH / 2f > L.gridBottom) continue
            val by = cy - (labelPaint.ascent() + labelPaint.descent()) / 2f
            canvas.drawText(emojis[i], cx, by, labelPaint)
        }
    }
    canvas.restore()

    // Control bar: return-to-letters, jump-to-recents, backspace.
    labelPaint.color = c.label
    drawTextKey(canvas, L.abc, c, false, "ABC", L.abc.height() * 0.34f)
    keyBg(canvas, L.recents, c, emojiTab == 0)
    iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.6f)
    drawIcon(canvas, ICON_CLOCK, L.recents, ICON_FRAC, iconPaint)
    keyBg(canvas, L.backspace, c, false)
    drawBackspace(canvas, L.backspace, c)
}

/**
 * The emoji page's touch model: a press that moves past [emojiDragThreshold]
 * inside the grid scrolls it; anything else is a tap, dispatched on UP to a
 * tab, an emoji cell, or a control-bar key.
 */
internal fun KeyboardView.onEmojiTouch(event: MotionEvent): Boolean {
    val L = emojiLayout()
    when (event.actionMasked) {
        MotionEvent.ACTION_DOWN -> {
            emojiDownX = event.x; emojiDownY = event.y
            emojiStartScroll = emojiScrollY
            emojiDragging = false
            emojiDownInGrid = event.y >= L.gridTop && event.y < L.gridBottom
            // Backspace on the emoji control bar holds-to-repeat like the main page.
            if (L.backspace.contains(event.x, event.y)) {
                keyPressFeedback()
                onFunctionKey?.invoke(FunctionKey.BACKSPACE)
                startBackspaceRepeat()
                emojiBackspaceHeld = true
            }
        }
        MotionEvent.ACTION_MOVE -> {
            if (emojiBackspaceHeld || !emojiDownInGrid) return true
            val dy = event.y - emojiDownY
            if (!emojiDragging &&
                kotlin.math.hypot(event.x - emojiDownX, dy) > emojiDragThreshold) {
                emojiDragging = true
            }
            if (emojiDragging) {
                val maxScroll = maxOf(0f, L.contentH - (L.gridBottom - L.gridTop))
                emojiScrollY = (emojiStartScroll - dy).coerceIn(0f, maxScroll)
                invalidate()
            }
        }
        MotionEvent.ACTION_UP -> {
            if (emojiBackspaceHeld) {
                stopBackspaceRepeat(); emojiBackspaceHeld = false
            } else if (!emojiDragging) {
                keyPressFeedback(); onEmojiTap(L, event.x, event.y)
            }
            emojiDragging = false
        }
        MotionEvent.ACTION_CANCEL -> {
            stopBackspaceRepeat(); emojiBackspaceHeld = false; emojiDragging = false
        }
    }
    return true
}

internal fun KeyboardView.onEmojiTap(L: EmojiLayout, x: Float, y: Float) {
    when {
        y < L.tabBottom -> {
            val idx = ((x / width.toFloat()) * L.tabCount).toInt().coerceIn(0, L.tabCount - 1)
            if (idx != emojiTab) { emojiTab = idx; emojiScrollY = 0f; invalidate() }
        }
        y < L.gridBottom -> {
            val col = ((x - sideMargin) / L.cellW).toInt()
            if (col in 0 until L.cols) {
                val row = ((y - L.gridTop + emojiScrollY) / L.cellH).toInt()
                emojiList().getOrNull(row * L.cols + col)?.let { onEmoji?.invoke(it) }
            }
        }
        L.abc.contains(x, y) -> { page = Page.ALPHA; requestLayout(); invalidate() }
        L.recents.contains(x, y) -> if (emojiTab != 0) { emojiTab = 0; emojiScrollY = 0f; invalidate() }
        L.backspace.contains(x, y) -> onFunctionKey?.invoke(FunctionKey.BACKSPACE)
    }
}
