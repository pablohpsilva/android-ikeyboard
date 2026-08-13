package com.featherkey.keyboard.render

/*
 * The touch state machine for the standard (non-emoji) pages: hit-testing,
 * tap-vs-glide arbitration, the long-press accent popup, the shift double-tap
 * and backspace auto-repeat. Extracted from KeyboardView unchanged.
 *
 * These stay extensions on the view rather than a class of their own because
 * every one of them reads or writes view state (the trail, the pressed cell,
 * the pointer that owns the press) that the View lifecycle also touches.
 */

import android.graphics.PointF
import android.graphics.RectF
import android.os.SystemClock
import android.view.MotionEvent
import com.featherkey.keyboard.KeyRepeat
import com.featherkey.keyboard.KeyboardView
import com.featherkey.keyboard.ShiftKey

/** A shift tap: single toggles the one-shot, a second within
 *  [ShiftKey.DOUBLE_TAP_MS] locks caps, and the next tap releases the lock. */
internal fun KeyboardView.onShiftTap() {
    val now = SystemClock.uptimeMillis()
    val gap = if (lastShiftTapAt == 0L) Long.MAX_VALUE else now - lastShiftTapAt
    shiftMode = ShiftKey.onTap(shiftMode, gap)
    lastShiftTapAt = now
}

internal fun KeyboardView.startBackspaceRepeat() {
    backspaceDelay = KeyRepeat.START_MS
    postDelayed(backspaceRepeat, KeyRepeat.INITIAL_MS)
}
internal fun KeyboardView.stopBackspaceRepeat() = removeCallbacks(backspaceRepeat)

/**
 * [KeyboardView.onTouchEvent]'s body. Returns true when the event was consumed
 * here; false where the original fell through to `super.onTouchEvent` — the
 * view makes that call, since only it can reach `super`.
 */
internal fun KeyboardView.handleTouch(event: MotionEvent): Boolean {
    // The emoji page has its own tap-vs-drag scroll model; keep it off the
    // letter/gesture path entirely.
    if (page == Page.EMOJI) return onEmojiTouch(event)
    when (event.actionMasked) {
        MotionEvent.ACTION_DOWN -> {
            // A finger between keys lands in the small gap between two rects and
            // used to hit nothing — the tap vanished ("I typed but got nothing").
            // Fall back to the nearest cell so no in-area tap is ever dropped;
            // for letters, decode + the per-user tap model then resolve which
            // key was meant. The threshold keeps a tap on the empty strip (a
            // whole row away) from snapping to a letter.
            val hit = cells.firstOrNull { it.rect.contains(event.x, event.y) }
                ?: nearestCell(event.x, event.y)
            if (hit != null) keyPressFeedback()
            // A letter press may become a swipe: defer its commit to UP and
            // start tracking a path. Everything else fires immediately.
            if (page == Page.ALPHA && hit is Cell.Letter) {
                gestureCell = hit
                gesturePointerId = event.getPointerId(0)
                gesturing = false
                trailLen = 0f
                trail.clear(); trail.add(PointF(event.x, event.y))
                pressed = hit; invalidate()
                if (onAccentAlternates(hit.label.firstOrNull() ?: ' ').isNotEmpty()) {
                    postDelayed(longPressRunnable, longPressTimeoutMs())
                }
            } else {
                gestureCell = null
                pressed = hit; invalidate()
                if (hit != null) fire(hit, event.x, event.y)
                // Holding backspace repeats the delete until the finger lifts.
                if (hit is Cell.Special && hit.kind == Sp.BACKSPACE) startBackspaceRepeat()
            }
            return true
        }
        MotionEvent.ACTION_POINTER_DOWN -> {
            // A second finger arrived. A swipe is single-touch: if the first
            // finger is a pending letter that has NOT yet become a glide,
            // commit it as a tap now and hand the press to the new finger
            // (true two-finger fast typing). If a glide is already under way,
            // or the accent popup is open, ignore the extra finger.
            val g = gestureCell
            if (page == Page.ALPHA && g != null && !gesturing && !accentActive()) {
                val down = trail.firstOrNull()
                removeCallbacks(longPressRunnable)
                fire(g, down?.x ?: g.rect.centerX(), down?.y ?: g.rect.centerY())
                val ai = event.actionIndex
                val nx = event.getX(ai); val ny = event.getY(ai)
                val hit = cells.firstOrNull { it.rect.contains(nx, ny) } ?: nearestCell(nx, ny)
                if (hit is Cell.Letter) {
                    keyPressFeedback()
                    gestureCell = hit
                    gesturePointerId = event.getPointerId(ai)
                    gesturing = false; trailLen = 0f
                    trail.clear(); trail.add(PointF(nx, ny))
                    pressed = hit; invalidate()
                    if (onAccentAlternates(hit.label.firstOrNull() ?: ' ').isNotEmpty()) {
                        postDelayed(longPressRunnable, longPressTimeoutMs())
                    }
                } else {
                    resetGesture()
                }
            }
            return true
        }
        MotionEvent.ACTION_MOVE -> {
            if (accentActive()) { updateAccentSelection(event.x); return true }
            val g = gestureCell ?: return true
            val idx = event.findPointerIndex(gesturePointerId)
            if (idx < 0) return true // the owning finger isn't in this event
            val p = PointF(event.getX(idx), event.getY(idx))
            val last = trail.lastOrNull()
            if (last != null) trailLen += kotlin.math.hypot(p.x - last.x, p.y - last.y)
            trail.add(p)
            if (!gesturing && trailLen > gestureStartThreshold()) {
                gesturing = true; pressed = null
                removeCallbacks(longPressRunnable) // finger moved: it's a swipe
            }
            if (gesturing) invalidate()
            return true
        }
        MotionEvent.ACTION_POINTER_UP -> {
            // The finger that owns the current press lifted: finalize it now.
            // A non-owning finger lifting (e.g. one already committed as a
            // tap) is a no-op — only the owner drives the gesture.
            if (event.getPointerId(event.actionIndex) == gesturePointerId) {
                removeCallbacks(longPressRunnable)
                finalizeGestureOrTap()
            }
            return true
        }
        MotionEvent.ACTION_UP -> {
            removeCallbacks(longPressRunnable)
            stopBackspaceRepeat()
            if (accentActive()) {
                val chosen = accentSession.release()
                if (chosen != null) {
                    lastShiftTapAt = 0L // a letter: breaks the shift double-tap window
                    onAccentKey?.invoke(chosen)
                }
                resetAccent(); resetGesture()
                return true
            }
            finalizeGestureOrTap()
            return true
        }
        MotionEvent.ACTION_CANCEL -> {
            removeCallbacks(longPressRunnable); stopBackspaceRepeat()
            resetAccent(); resetGesture(); return true
        }
    }
    return false
}

/** Commit the current press: a glide of ≥3 points fires a swipe; anything
 *  shorter is reported as a tap at its finger-down point (so the core can
 *  learn this user's offset for the key). Always resets gesture state. */
internal fun KeyboardView.finalizeGestureOrTap() {
    val g = gestureCell
    if (g != null) {
        if (gesturing && trail.size >= 3) {
            lastShiftTapAt = 0L // a glided word: breaks the shift double-tap window
            onGesture?.invoke(ArrayList(trail), letterCenters())
        } else {
            val down = trail.firstOrNull()
            fire(g, down?.x ?: g.rect.centerX(), down?.y ?: g.rect.centerY())
        }
    }
    resetGesture()
}

internal fun KeyboardView.gestureStartThreshold() = dp(26f)

/** The cell nearest to (x,y) if it is within a key's reach — used to rescue a
 *  tap that fell in an inter-key gap. Returns null when the point is far from
 *  every cell (e.g. deep in the empty suggestion strip), so such taps stay
 *  no-ops rather than typing a stray letter. */
internal fun KeyboardView.nearestCell(x: Float, y: Float): Cell? {
    var best: Cell? = null
    var bestD = Float.MAX_VALUE
    for (c in cells) {
        val d = distanceToRect(c.rect, x, y)
        if (d < bestD) { bestD = d; best = c }
    }
    return if (bestD <= rowHeight * 0.6f) best else null
}

/** Euclidean distance from a point to a rectangle (0 when inside). */
internal fun KeyboardView.distanceToRect(r: RectF, x: Float, y: Float): Float {
    val dx = when { x < r.left -> r.left - x; x > r.right -> x - r.right; else -> 0f }
    val dy = when { y < r.top -> r.top - y; y > r.bottom -> y - r.bottom; else -> 0f }
    return kotlin.math.hypot(dx, dy)
}

internal fun KeyboardView.resetGesture() {
    gestureCell = null; gesturing = false; trailLen = 0f
    gesturePointerId = MotionEvent.INVALID_POINTER_ID
    trail.clear()
    if (pressed != null) pressed = null
    invalidate()
}

/** Fired by the long-press timer: if the held letter has accents, open the popup. */
internal fun KeyboardView.startAccentMode() {
    val base = gestureCell ?: return
    val ch = base.label.firstOrNull() ?: return
    if (!accentSession.open(ch, onAccentAlternates(ch))) return
    gesturing = false                        // long-press wins over swipe
    accentPopup = accentPopupRect(base, accentSession.variants.size)
    pressed = base
    invalidate()
}

/** The popup band above [base]: one key-width cell per variant, centred over the
 *  key and clamped into the view; if it would clip the top, it is pinned to y=0. */
internal fun KeyboardView.accentPopupRect(base: Cell.Letter, count: Int): RectF {
    // One key-width per cell, but never wider than the view: a large variant
    // set (some vowels have six) shrinks its cells to fit instead of running
    // off-screen. Downstream geometry reads cell width as totalW/count, so the
    // hit-test stays consistent with what is drawn.
    val usable = (width - 2 * sideMargin).coerceAtLeast(base.rect.width())
    val totalW = (base.rect.width() * count).coerceAtMost(usable)
    val left = (base.rect.centerX() - totalW / 2f)
        .coerceIn(sideMargin, (width - sideMargin - totalW).coerceAtLeast(sideMargin))
    val h = rowHeight
    val top = (base.rect.top - h - dp(6f)).coerceAtLeast(0f)
    return RectF(left, top, left + totalW, top + h)
}

internal fun KeyboardView.updateAccentSelection(x: Float) {
    val rect = accentPopup ?: return
    accentSession.moveTo(x, rect.left, rect.width() / accentSession.variants.size)
    invalidate()
}

internal fun KeyboardView.resetAccent() {
    accentSession.reset()
    accentPopup = null
    pressed = null
}
