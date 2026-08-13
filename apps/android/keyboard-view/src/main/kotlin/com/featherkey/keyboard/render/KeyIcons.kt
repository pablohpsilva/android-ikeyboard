package com.featherkey.keyboard.render

/*
 * The vector-icon layer: the Lucide paths, the stroke/fill paints that draw
 * them, and the six special-key icons. Extracted from KeyboardView unchanged.
 *
 * This is a class rather than a set of extensions because the two paints and
 * the scratch Matrix/Path are per-view drawing state used by nothing outside
 * the icon code. [KeyPainter] extends it so the key-drawing code can keep
 * calling `drawIcon`/`iconPaint`/`iconFill` unqualified, exactly as before.
 */

import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import androidx.core.graphics.PathParser
import com.featherkey.keyboard.KeyboardView
import com.featherkey.keyboard.ShiftMode

// Special-key glyphs from the Lucide icon set (ISC-licensed), each on a
// 24×24 grid; multi-part icons use absolute coordinates so the subpaths
// concatenate safely. Rendered at half a key so they stay light and small.
internal const val ICON_FRAC = 0.5f
internal val ICON_SHIFT: Path = PathParser.createPathFromPathData(
    "M9 19a1 1 0 0 0 1 1h4a1 1 0 0 0 1-1v-6a1 1 0 0 1 1-1h3.293a.707.707 0 0 0 " +
        ".5-1.207l-7.086-7.086a1 1 0 0 0-1.414 0l-7.086 7.086a.707.707 0 0 0 .5 1.207H8a1 1 0 0 1 1 1z",
)
/** The caps-lock underscore, drawn under [ICON_SHIFT] (which ends at y=20)
 *  on the same 24×24 grid, so both share one transform and stay aligned.
 *  A filled rect rather than a stroked line — the locked arrow is filled. */
internal val ICON_SHIFT_BAR: Path = PathParser.createPathFromPathData("M9 21.6h6v2.2H9z")
internal val ICON_BACKSPACE: Path = PathParser.createPathFromPathData(
    "M10 5a2 2 0 0 0-1.344.519l-6.328 5.74a1 1 0 0 0 0 1.481l6.328 5.741A2 2 0 0 0 " +
        "10 19h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2z M12 9L18 15 M18 9L12 15",
)
internal val ICON_RETURN: Path =
    PathParser.createPathFromPathData("M20 4v7a4 4 0 0 1-4 4H4 M9 10L4 15L9 20")
/**
 * The strip's left key opens FeatherKey's settings, so it draws a gear.
 *
 * It used to draw a globe, which was wrong twice over: the key has never
 * switched keyboards, and the system paints its *own* globe — the real IME
 * switcher — a few px below ours inside the same window. Two identical glyphs,
 * two different actions, on one keyboard.
 *
 * Lucide's `settings` — the lobed gear and its r=3 hub — so this stays part of
 * the same icon set as every other glyph here rather than a hand-rolled shape.
 */
internal val ICON_GEAR: Path = PathParser.createPathFromPathData(
    "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 " +
        "0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 " +
        "2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 " +
        "2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 " +
        "2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 " +
        "2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 " +
        "1-1-1.73V4a2 2 0 0 0-2-2z " +
        "M12 9A3 3 0 1 1 12 15A3 3 0 1 1 12 9Z",
)
internal val ICON_MIC: Path = PathParser.createPathFromPathData(
    "M9 5A3 3 0 0 1 15 5V12A3 3 0 0 1 9 12Z M19 10v2a7 7 0 0 1-14 0v-2 M12 19v3",
)
// Emoji-entry (a smile) and the recents (clock) key on the emoji control
// bar. The eyes are round-capped zero-length strokes, so they draw as dots.
internal val ICON_SMILE: Path = PathParser.createPathFromPathData(
    "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12Z " +
        "M8 14c1.333 1.333 6.667 1.333 8 0 M9 9L9.01 9 M15 9L15.01 9",
)
internal val ICON_CLOCK: Path = PathParser.createPathFromPathData(
    "M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12Z M12 6v6l4 2",
)

internal open class KeyIcons {

    val iconPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND
    }
    val iconFill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }

    // Icons are the Lucide set (ISC-licensed), authored on a 24×24 grid as
    // stroked outlines, parsed once and scaled small into each key.
    private val matrix = Matrix()
    private val scaledIcon = Path()

    /** Stroke [icon] (a 24×24 path) into [r], centred, at [frac] of the key size. */
    fun drawIcon(canvas: Canvas, icon: Path, r: RectF, frac: Float, paint: Paint) {
        val size = minOf(r.width(), r.height()) * frac
        val scale = size / 24f
        matrix.setScale(scale, scale)
        matrix.postTranslate(r.centerX() - size / 2f, r.centerY() - size / 2f)
        icon.transform(matrix, scaledIcon)
        canvas.drawPath(scaledIcon, paint)
    }

    fun KeyboardView.drawShift(canvas: Canvas, r: RectF, c: Palette) {
        when (shiftMode) {
            // Idle: the outlined arrow.
            ShiftMode.OFF -> {
                iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.7f)
                drawIcon(canvas, ICON_SHIFT, r, ICON_FRAC, iconPaint)
            }
            // One-shot: a solid arrow in the normal icon colour (not the accent).
            ShiftMode.ONE_SHOT -> {
                iconFill.color = c.icon
                drawIcon(canvas, ICON_SHIFT, r, ICON_FRAC, iconFill)
            }
            // Locked: the same solid arrow underlined, and in the accent colour.
            // Caps lock is a *sticky* mode — it survives letters, spaces and page
            // switches — so unlike the one-shot it has to be unmistakable at a
            // glance, or the user types a whole sentence in capitals by accident.
            ShiftMode.LOCKED -> {
                iconFill.color = c.accent
                drawIcon(canvas, ICON_SHIFT, r, ICON_FRAC, iconFill)
                drawIcon(canvas, ICON_SHIFT_BAR, r, ICON_FRAC, iconFill)
            }
        }
    }

    fun KeyboardView.drawBackspace(canvas: Canvas, r: RectF, c: Palette) {
        iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.7f)
        drawIcon(canvas, ICON_BACKSPACE, r, ICON_FRAC, iconPaint)
    }

    fun KeyboardView.drawReturn(canvas: Canvas, r: RectF, c: Palette) {
        // Same colour as the other key icons (backspace/shift/settings) — the return
        // key is not de-emphasised.
        iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.7f)
        drawIcon(canvas, ICON_RETURN, r, ICON_FRAC, iconPaint)
    }

    fun KeyboardView.drawSettings(canvas: Canvas, r: RectF, c: Palette) {
        iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.6f)
        drawIcon(canvas, ICON_GEAR, r, ICON_FRAC, iconPaint)
    }

    fun KeyboardView.drawMic(canvas: Canvas, r: RectF, c: Palette) {
        iconPaint.color = c.icon; iconPaint.strokeWidth = dp(1.6f)
        drawIcon(canvas, ICON_MIC, r, ICON_FRAC, iconPaint)
    }
}
