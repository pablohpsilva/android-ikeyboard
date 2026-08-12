package com.featherkey.keyboard

/**
 * The state of an in-progress long-press accent selection, extracted from
 * KeyboardView so the decision logic (which variant a release commits) is pure
 * and unit-testable. KeyboardView owns the MotionEvent/timer/Canvas plumbing and
 * the popup pixel geometry; this holds only the selection state.
 *
 * The variant list itself is looked up by the caller (the native core's
 * `alternatesFor`, ordered by the active languages — see `featherkey-keymap`)
 * and handed in already computed: this class has no lookup logic of its own,
 * so it stays pure Kotlin state and unit-testable without the native core.
 */
class AccentSession {
    var base: Char? = null
        private set
    var variants: List<String> = emptyList()
        private set
    /** -1 = nothing highlighted, so a release commits the base letter. */
    var index: Int = -1
        private set

    val active: Boolean get() = base != null

    /** Open the popup for [base] with its already-ordered [variants]; true if opened.
     *  An empty [variants] (the letter has no accents) leaves the session inactive. */
    fun open(base: Char, variants: List<String>): Boolean {
        if (variants.isEmpty()) return false
        this.base = base
        this.variants = variants
        this.index = -1
        return true
    }

    /** Highlight the variant under finger x over the popup band [left, left+cellW*n). */
    fun moveTo(x: Float, left: Float, cellW: Float) {
        variantIndexAt(x, left, cellW, variants.size)?.let { index = it }
    }

    /** Char to commit on release: highlighted variant, else the base letter; null if inactive. */
    fun release(): String? {
        if (!active) return null
        return variants.getOrNull(index) ?: base?.toString()
    }

    fun reset() {
        base = null
        variants = emptyList()
        index = -1
    }
}

/** The cell index [x] falls into for a popup of [count] cells of width [cellW]
 *  starting at [left]; null if [x] is outside `[left, left + cellW*count)`.
 *  Pixel geometry only (no language data), moved here from the retired
 *  `Accents` object when its variant tables moved into `featherkey-keymap`. */
private fun variantIndexAt(x: Float, left: Float, cellW: Float, count: Int): Int? {
    if (count <= 0 || cellW <= 0f || x < left) return null
    val i = ((x - left) / cellW).toInt()
    return if (i in 0 until count) i else null
}
