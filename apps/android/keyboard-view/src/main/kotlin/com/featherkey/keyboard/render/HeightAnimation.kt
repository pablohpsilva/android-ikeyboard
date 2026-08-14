package com.featherkey.keyboard.render

/*
 * The live "Keyboard height" ease: when the compact/standard/tall setting is
 * changed while a keyboard is already on screen, the rendered scale eases toward
 * the new target and the IME window resizes frame by frame.
 *
 * Extensions on KeyboardView rather than members of it, for the same reason
 * CellLayout, TouchDispatch and SystemBars are: the view owns the state
 * (`animatedHeightScale`, `heightAnimator`), this owns the animation that drives
 * it. Split out when KeyboardView.kt reached the 500-line fitness limit.
 */

import android.animation.ValueAnimator
import android.view.animation.PathInterpolator
import com.featherkey.keyboard.KeyboardView

/** Duration for a live compact/standard/tall height-scale ease (ms). */
private const val HEIGHT_ANIM_MS = 200L

/** Material "standard" ease (fast-out, slow-in) for the height-scale change. */
private val EASING = PathInterpolator(0.4f, 0f, 0.2f, 1f)

/**
 * Ease the rendered height scale toward [target] (a live compact/standard/tall
 * change), resizing the IME window frame by frame.
 *
 * Only ever called while the view is attached — an unattached view assigns
 * `animatedHeightScale` directly, so the keyboard simply opens at the chosen
 * size rather than animating up to it on first show.
 */
internal fun KeyboardView.animateHeightScale(target: Float) {
    if (animatedHeightScale == target) return
    heightAnimator?.cancel()
    heightAnimator = ValueAnimator.ofFloat(animatedHeightScale, target).apply {
        duration = HEIGHT_ANIM_MS
        interpolator = EASING
        addUpdateListener {
            animatedHeightScale = it.animatedValue as Float
            requestLayout(); invalidate()
        }
        start()
    }
}
