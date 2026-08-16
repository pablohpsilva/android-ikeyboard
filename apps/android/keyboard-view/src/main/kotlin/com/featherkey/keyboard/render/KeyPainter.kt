package com.featherkey.keyboard.render

/*
 * Everything that puts pixels on the key grid: the per-draw paints and the
 * functions that stroke a key, a dialpad key, the accent popup, a special key
 * and the board as a whole. Extracted from KeyboardView unchanged.
 *
 * A class, not a set of extensions, because the paints are drawing state used
 * by nothing else. It extends [KeyIcons] so the icon paints and `drawIcon` stay
 * in scope unqualified. Its drawing functions are *member extensions* on
 * KeyboardView: that keeps both the paints and the view's geometry/state in
 * scope with no qualifier, so the moved bodies are byte-for-byte the originals.
 *
 * The view calls in via `with(painter) { drawBoard(canvas) }`.
 */

import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import com.featherkey.keyboard.KeyboardView
import com.featherkey.keyboard.keyCap

internal class KeyPainter : KeyIcons() {

    // --- Paints (colours set per-draw from the active theme). ---
    private val keyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val shadowPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val pressedPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create("sans-serif", Typeface.NORMAL)
    }
    private val hintPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.RIGHT
        typeface = Typeface.create("sans-serif", Typeface.NORMAL)
    }
    val dividerPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val trailPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND
    }
    private val path = Path()

    fun KeyboardView.drawBoard(canvas: Canvas) {
        val dark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
            Configuration.UI_MODE_NIGHT_YES
        val c = if (dark) Palette.DARK else Palette.LIGHT
        canvas.drawColor(c.bg)

        keyPaint.color = c.key
        shadowPaint.color = c.shadow
        pressedPaint.color = c.pressed
        labelPaint.color = c.label
        dividerPaint.color = c.divider
        hintPaint.color = c.hint

        // The emoji page renders itself (tabs + scrollable grid + control bar) and
        // takes no part in the cell grid or the prediction strip below.
        if (page == Page.EMOJI) { cells = emptyList(); drawEmojiPage(canvas, c); return }

        cells = layoutCells()

        drawStrip(canvas, c)
        drawKeys(canvas, c)
        drawTrail(canvas, c)

        if (accentActive()) drawAccentPopup(canvas, c)
    }

    /** Suggestion strip. The band is a constant height; only its contents (the
     *  words and the dividers between them) come and go, so nothing here resizes
     *  the view. */
    private fun KeyboardView.drawStrip(canvas: Canvas, c: Palette) {
        if (suggestions.isEmpty()) return
        val band = stripBand
        labelPaint.color = c.suggestion
        labelPaint.textSize = stripHeight * 0.42f
        for (cell in cells.filterIsInstance<Cell.Suggest>()) {
            val word = suggestions.getOrNull(cell.index) ?: continue
            val cy = cell.rect.centerY() - (labelPaint.ascent() + labelPaint.descent()) / 2
            canvas.drawText(word, cell.rect.centerX(), cy, labelPaint)
        }
        for (i in 1 until 3) if (i < suggestions.size) {
            val x = width / 3f * i
            canvas.drawLine(x, band * 0.28f, x, band * 0.72f, dividerPaint)
        }
        labelPaint.color = c.label
    }

    private fun KeyboardView.drawKeys(canvas: Canvas, c: Palette) {
        for (cell in cells) when (cell) {
            // The letter shown is the letter that will commit: keyCap is the same
            // rule TouchHandler applies on commit (BR-76). The single-char guard
            // predates it and stays — a multi-character label is a word, not a
            // letter, and casing it whole would be wrong.
            is Cell.Letter -> drawTextKey(canvas, cell.rect, c, cell === pressed,
                if (cell.label.length == 1) shiftMode.keyCap(cell.label) else cell.label, rowHeight * 0.44f)
            is Cell.Char ->
                // On the dialpad every digit renders through drawDialKey so 1/0/./,
                // (no letters) match the size and baseline of 2-9 (an empty sub draws
                // nothing beneath). Other pages keep the standard centered char key.
                if (page == Page.PHONE) drawDialKey(canvas, cell.rect, c, cell === pressed, cell.label, cell.sub)
                else drawTextKey(canvas, cell.rect, c, cell === pressed, cell.label, cell.rect.height() * 0.5f)
            is Cell.Special -> drawSpecial(canvas, cell, c)
            is Cell.Suggest -> Unit
        }
    }

    private fun KeyboardView.drawTrail(canvas: Canvas, c: Palette) {
        if (!gesturing || trail.size <= 1) return
        trailPaint.color = c.accent
        trailPaint.alpha = 150
        trailPaint.strokeWidth = dp(5f)
        path.reset()
        path.moveTo(trail[0].x, trail[0].y)
        for (i in 1 until trail.size) path.lineTo(trail[i].x, trail[i].y)
        canvas.drawPath(path, trailPaint)
    }

    fun KeyboardView.keyBg(canvas: Canvas, r: RectF, c: Palette, isPressed: Boolean) {
        canvas.drawRoundRect(r.left, r.top + dp(1f), r.right, r.bottom + dp(1.5f), keyRadius, keyRadius, shadowPaint)
        canvas.drawRoundRect(r, keyRadius, keyRadius, if (isPressed) pressedPaint else keyPaint)
        // "Key outlines" setting: a hairline border for users who want defined keys.
        if (keyOutlines) {
            borderPaint.color = c.border
            borderPaint.strokeWidth = dp(1f)
            canvas.drawRoundRect(r, keyRadius, keyRadius, borderPaint)
        }
    }

    fun KeyboardView.drawTextKey(canvas: Canvas, r: RectF, c: Palette, isPressed: Boolean, text: String, size: Float) {
        keyBg(canvas, r, c, isPressed)
        labelPaint.textSize = size
        val cy = r.centerY() - (labelPaint.ascent() + labelPaint.descent()) / 2
        canvas.drawText(text, r.centerX(), cy, labelPaint)
    }

    /** A dialpad key: the digit in the upper half, its telephone letters small and
     *  dim below. Uses labelPaint (center-aligned) for both, swapping color/size —
     *  never hintPaint, which is right-aligned for the space-bar hint. */
    fun KeyboardView.drawDialKey(canvas: Canvas, r: RectF, c: Palette, isPressed: Boolean, digit: String, sub: String) {
        keyBg(canvas, r, c, isPressed)
        // Both labels size off the key's SHORT side, not its height. A dialpad
        // key is three-across and therefore very wide; deriving the text size
        // from the height alone made the E.161 letters 7.4dp on the reference
        // device, below the size small caps stay readable at.
        val u = minOf(r.width(), r.height())
        labelPaint.color = c.label
        labelPaint.textSize = u * 0.34f
        canvas.drawText(digit, r.centerX(), r.centerY() - r.height() * 0.04f, labelPaint)
        labelPaint.color = c.hint
        labelPaint.textSize = u * 0.20f
        canvas.drawText(sub, r.centerX(), r.centerY() + r.height() * 0.28f, labelPaint)
        labelPaint.color = c.label // restore for subsequent keys
    }

    fun KeyboardView.drawAccentPopup(canvas: Canvas, c: Palette) {
        val rect = accentPopup ?: return
        val variants = accentSession.variants
        val n = variants.size
        if (n == 0) return
        val cellW = rect.width() / n
        // Shadow + base plate.
        canvas.drawRoundRect(rect.left, rect.top + dp(1f), rect.right, rect.bottom + dp(1.5f),
            keyRadius, keyRadius, shadowPaint)
        canvas.drawRoundRect(rect, keyRadius, keyRadius, keyPaint)
        labelPaint.textSize = rowHeight * 0.44f
        for (i in 0 until n) {
            val cell = RectF(rect.left + i * cellW, rect.top, rect.left + (i + 1) * cellW, rect.bottom)
            if (i == accentSession.index) {
                iconFill.color = c.accent
                canvas.drawRoundRect(cell, keyRadius, keyRadius, iconFill)
                labelPaint.color = Color.WHITE
            } else {
                labelPaint.color = c.label
            }
            val text = shiftMode.keyCap(variants[i])
            val cy = cell.centerY() - (labelPaint.ascent() + labelPaint.descent()) / 2
            canvas.drawText(text, cell.centerX(), cy, labelPaint)
        }
        labelPaint.color = c.label
    }

    fun KeyboardView.drawSpecial(canvas: Canvas, cell: Cell.Special, c: Palette) {
        val r = cell.rect; val p = cell === pressed
        when (cell.kind) {
            Sp.GLOBE -> drawSettings(canvas, r, c)
            Sp.MIC -> drawMic(canvas, r, c)
            Sp.SHIFT -> { keyBg(canvas, r, c, p); drawShift(canvas, r, c) }
            Sp.BACKSPACE -> { keyBg(canvas, r, c, p); drawBackspace(canvas, r, c) }
            Sp.ENTER -> { keyBg(canvas, r, c, p); drawReturn(canvas, r, c) }
            Sp.SPACE -> {
                keyBg(canvas, r, c, p)
                hintPaint.textSize = funcRowHeight * 0.26f
                canvas.drawText(spaceHint, r.right - dp(12f), r.bottom - dp(10f), hintPaint)
            }
            Sp.TO_NUMBERS -> drawTextKey(canvas, r, c, p, "123", r.height() * 0.34f)
            Sp.TO_SYMBOLS -> drawTextKey(canvas, r, c, p, "#+=", r.height() * 0.34f)
            Sp.TO_ALPHA -> drawTextKey(canvas, r, c, p, "ABC", r.height() * 0.34f)
            Sp.TO_EMOJI -> {
                keyBg(canvas, r, c, p)
                iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.6f)
                drawIcon(canvas, ICON_SMILE, r, ICON_FRAC, iconPaint)
            }
        }
    }
}
