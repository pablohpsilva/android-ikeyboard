package com.featherkey.keyboard

/*
 * The keyboard surface (SEDD §5.1). It renders an iOS-style keyboard — a
 * collapsible prediction strip that also hosts the settings (gear) and voice
 * (mic) icons flanking the three suggestions, letter/number/symbol pages on
 * white keys, a shift / page-switch and backspace flanking the last content row,
 * and a `123|ABC / space / return` row — and captures touch.
 *
 * Letter taps are reported in the core layout's *logical* space for the core to
 * decode (the fuzzy touch model matters for letters). Number and symbol pages
 * are static, view-owned, and commit their character directly. Every other key
 * is either handled in-view (shift, page switch) or reported as an intent.
 */

import android.animation.ValueAnimator
import android.content.Context
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.PointF
import android.graphics.RectF
import android.util.AttributeSet
import android.util.TypedValue
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.animation.PathInterpolator
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.featherkey.keyboard.render.Cell
import com.featherkey.keyboard.render.FALLBACK_QWERTY
import com.featherkey.keyboard.render.KeyPainter
import com.featherkey.keyboard.render.Page
import com.featherkey.keyboard.render.Sp
import com.featherkey.keyboard.render.bottomBand
import com.featherkey.keyboard.render.computeMetricScale
import com.featherkey.keyboard.render.handleTouch
import com.featherkey.keyboard.render.onShiftTap
import com.featherkey.keyboard.render.seedNavInsetFromRoot
import com.featherkey.keyboard.render.startAccentMode
import com.featherkey.keyboard.render.stopBackspaceRepeat

/** One renderable key in the layout's logical coordinate space. */
data class RenderKey(val label: String, val x: Float, val y: Float, val width: Float, val height: Float)

/** A non-character key the IME handles directly. */
enum class FunctionKey { SPACE, BACKSPACE, ENTER, GLOBE, MIC }

/** Which page a field opens on. The view maps these to its private Page. */
enum class InitialPage { LETTERS, NUMBERS, DIALPAD }

class KeyboardView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
) : View(context, attrs) {

    /** Letter touch, mapped into the layout's logical space (decoded by the core). */
    var onKeyTouch: ((x: Float, y: Float) -> Unit)? = null

    /** A number/symbol key: commit this exact character. */
    var onCharKey: ((String) -> Unit)? = null

    /** A function key was pressed. */
    var onFunctionKey: ((FunctionKey) -> Unit)? = null

    /** A suggestion in the strip was tapped (index into [suggestions]). */
    var onSuggestion: ((Int) -> Unit)? = null

    /** A swipe gesture over the letters: the screen-space path and key centres. */
    var onGesture: ((path: List<PointF>, centers: Map<Char, PointF>) -> Unit)? = null

    /** An emoji was tapped on the emoji page: commit this exact string verbatim. */
    var onEmoji: ((String) -> Unit)? = null

    /** A long-press accent variant (or base letter) was chosen: commit it verbatim. */
    var onAccentKey: ((String) -> Unit)? = null

    internal var keysVersion = 0

    /** The active alpha layout's keys (from the core). */
    var keys: List<RenderKey> = emptyList()
        set(value) { field = value; keysVersion++; requestLayout(); invalidate() }

    // The dialpad's separator key and its long-press alternate, from the core's
    // locale rule (BR-74). Defaults to the period form so a view that is never
    // told still renders a working key.
    internal var sepLabel = "."
    internal var sepAlt = ","

    /** Set the dialpad's separator key and its long-press alternate. One call
     *  rather than two properties, so a change costs a single relayout. */
    fun setDecimalSeparator(label: String, alternate: String) {
        if (label == sepLabel && alternate == sepAlt) return
        sepLabel = label; sepAlt = alternate
        requestLayout(); invalidate()
    }

    /** Punctuation keys flanking the space bar (email/URL fields); empty otherwise. */
    var affixKeys: List<String> = emptyList()
        set(value) { if (field != value) { field = value; requestLayout(); invalidate() } }

    /**
     * Predictive suggestions shown in the reserved strip. The strip band is a
     * constant height while a standard page is shown (see [stripBand]): its
     * contents come and go as words are typed, but the band itself never resizes,
     * so the keys never shift under the finger mid-word. Changing the list only
     * repaints the strip text.
     */
    var suggestions: List<String> = emptyList()
        set(value) { field = value; invalidate() }

    /**
     * Shift state: off, a one-shot shift, or caps lock (see [ShiftKey]). Owned by
     * the view — the IME arms it via [armShift] and spends it via [consumeShift]
     * rather than assigning, so a one-shot clear can never silently drop a lock.
     */
    var shiftMode: ShiftMode = ShiftMode.OFF
        internal set(value) { if (value != field) { field = value; invalidate() } }

    /** True while the next letter should be upper-cased (one-shot shift or caps lock). */
    val shifted: Boolean get() = shiftMode != ShiftMode.OFF

    /** True while caps lock holds: whole words commit upper-case, not just the first letter. */
    val capsLocked: Boolean get() = shiftMode == ShiftMode.LOCKED

    /**
     * Arm or disarm the one-shot shift (auto-capitalization). A no-op while caps
     * lock holds: the user asked for every letter upper-case, so a context change
     * that "wants lowercase" must not quietly cancel the lock.
     */
    fun armShift(on: Boolean) { shiftMode = ShiftKey.afterAutoCaps(shiftMode, on) }

    /** A letter was committed: spend a one-shot shift. Caps lock is unaffected. */
    fun consumeShift() { shiftMode = ShiftKey.afterLetter(shiftMode) }

    /** Active-language hint shown on the space bar, e.g. "EN" or "EN PT". */
    var spaceHint: String = "EN"
        set(value) { field = value; invalidate() }

    /** Long-press accent variants for a base letter (native core; ordered by active languages). */
    var onAccentAlternates: (Char) -> List<String> = { emptyList() }

    /** Recently-used emoji (most-recent-first); shown on the emoji page's recents tab. */
    var recents: List<String> = emptyList()
        set(value) { field = value; if (page == Page.EMOJI) invalidate() }
    var emojiCategories: List<EmojiCategory> = emptyList() // BR-44; setter (below) clamps emojiTab defensively so a shorter/empty catalog can never index out of bounds in emojiList()/emojiTabGlyph()
        set(value) { field = value; if (emojiTab > value.size) emojiTab = 0; if (page == Page.EMOJI) invalidate() }

    // --- Appearance (driven by KeyboardAppearancePrefs via the IME; see
    // FeatherKeyImeService.applyAppearance). Defaults reproduce the original look,
    // so an unset view renders exactly as before. ---

    /**
     * Target height multiplier for the vertical bands (rows/strip/function/bar);
     * gaps stay constant. Set from the "Keyboard height" setting (compact /
     * standard / tall). The *rendered* scale is [animatedHeightScale], which eases
     * toward this: instantly on first creation (before the view is attached, so
     * the keyboard simply opens at the chosen size), but with a short ease when
     * the setting is changed while a keyboard is already on screen.
     */
    var heightScale: Float = 1f
        set(value) {
            val v = value.coerceIn(0.7f, 1.4f)
            if (v == field) return
            field = v
            if (isAttachedToWindow) animateHeightScale(v)
            else { animatedHeightScale = v; requestLayout(); invalidate() }
        }

    /** Draw a hairline outline around each key (off = flat, iOS-style). */
    var keyOutlines: Boolean = false
        set(value) { if (value != field) { field = value; invalidate() } }

    /** Emit a haptic tick when a key is pressed. */
    var hapticsEnabled: Boolean = true

    /** Apply all appearance prefs at once (the IME calls this per field). */
    fun applyAppearance(heightScale: Float, keyOutlines: Boolean, haptics: Boolean) {
        this.hapticsEnabled = haptics
        this.keyOutlines = keyOutlines
        this.heightScale = heightScale // triggers relayout/invalidate if changed
    }

    /** A key was pressed: a light haptic tick, if enabled and the device supports it. */
    internal fun keyPressFeedback() {
        if (hapticsEnabled) {
            performHapticFeedback(
                HapticFeedbackConstants.KEYBOARD_TAP,
                HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING,
            )
        }
    }

    internal var page = Page.ALPHA

    // The dialpad (numeric-only fields) is fully numeric: no shared
    // [ABC][emoji][space][return] row. Every other page keeps it.
    internal val showsFunctionRow: Boolean get() = page != Page.PHONE

    // --- Emoji-page state (own draw + scroll path, independent of the cell grid). ---
    /** Active emoji tab: 0 = recents, 1..N = [emojiCategories] in order. */
    internal var emojiTab = 0
    /** Vertical scroll of the active tab's grid, in px; clamped to its content. */
    internal var emojiScrollY = 0f
    internal var emojiDownX = 0f
    internal var emojiDownY = 0f
    internal var emojiStartScroll = 0f
    internal var emojiDragging = false
    internal var emojiDownInGrid = false

    /**
     * The system navigation-bar inset under us, as reported. Raw: everything
     * that lays out against it uses [bottomBand] instead, which is this plus the
     * clearance the OS IME nav buttons actually need.
     */
    internal var bottomInset = 0

    /**
     * Whether the system paints its IME navigation bar — hide-keyboard chevron,
     * gesture pill, IME switcher — inside our window. Only then is the extra
     * clearance worth its height; see `KeyboardGeometry.bottomBandPx`.
     *
     * Set by the IME service, which reads the navigation style once at service
     * creation. The view deliberately never reads it itself: a `Settings.Secure`
     * lookup is a ContentResolver call, and issuing one from the layout path
     * deadlocks against system_server while it waits on this very IME — the
     * keyboard then never appears, with no crash and nothing in the log.
     */
    var imeNavBarPresent: Boolean = true
        set(value) { if (value != field) { field = value; requestLayout(); invalidate() } }

    init {
        ViewCompat.setOnApplyWindowInsetsListener(this) { _, insets ->
            val nav = insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom
            if (nav != bottomInset) { bottomInset = nav; requestLayout() }
            insets
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        ViewCompat.requestApplyInsets(this)
        seedNavInsetFromRoot()
    }

    /** A configuration change is the only thing that moves [metricScale] — the
     *  screen's dp dimensions, e.g. a display-size change or a fold. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val s = computeMetricScale()
        if (s != metricScale) { metricScale = s; requestLayout(); invalidate() }
    }

    /** Return to the field-appropriate page (called by the IME when a new field
     *  starts): dialpad for number/phone, 123 page for date/time, letters
     *  otherwise. A new field always starts unshifted and unlocked. */
    fun resetPage(initial: InitialPage = InitialPage.LETTERS) {
        page = when (initial) {
            InitialPage.DIALPAD -> Page.PHONE
            InitialPage.NUMBERS -> Page.NUMBERS
            InitialPage.LETTERS -> Page.ALPHA
        }
        shiftMode = ShiftMode.OFF // a new field starts unshifted and unlocked
        lastShiftTapAt = 0L
        requestLayout(); invalidate()
    }

    internal val renderKeys: List<RenderKey> get() = keys.ifEmpty { FALLBACK_QWERTY }

    internal fun dp(v: Float) =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, resources.displayMetrics)

    // --- Height animation state ---
    // [animatedHeightScale] is the scale actually rendered; it eases toward the
    // [heightScale] target (a live compact/standard/tall change). It drives
    // onMeasure, so the IME window height follows it frame by frame. The
    // suggestion band, by contrast, is a constant height (see [stripBand]) — it
    // is never animated, so typing never resizes the window.
    private var animatedHeightScale = 1f
    private var heightAnimator: ValueAnimator? = null
    // Material "standard" ease (fast-out, slow-in) for the height-scale change.
    private val easing = PathInterpolator(0.4f, 0f, 0.2f, 1f)

    // --- Geometry ---
    // The vertical bands scale with [animatedHeightScale] (the eased "Keyboard
    // height" setting); horizontal spacing (margins, gaps, radius) is left fixed
    // so the board grows in height without the keys drifting apart.
    // Cached rather than a `get()`: the three band getters below are read many
    // times per measure and per draw, and each read would otherwise walk
    // Resources -> Configuration. Only a configuration change moves it.
    internal var metricScale = computeMetricScale()

    internal val stripHeight get() = dp(42f) * animatedHeightScale * metricScale
    internal val rowHeight get() = dp(52f) * animatedHeightScale * metricScale
    internal val funcRowHeight get() = dp(54f) * animatedHeightScale * metricScale
    /** The reserved suggestion band's height — constant while a standard page is
     *  shown, so the keys stay put as suggestions come and go (they only repaint). */
    internal val stripBand get() = stripHeight
    internal val sideMargin get() = dp(4f)
    internal val keyGap get() = dp(5f)     // horizontal gap
    internal val rowGap get() = dp(6f)     // vertical gap (inset per row)
    internal val keyRadius get() = dp(7f)


    // --- Drawing ---
    // Every paint and every draw call lives in [KeyPainter] (which extends
    // [KeyIcons]); the view owns the single instance and calls in from onDraw.
    internal val painter = KeyPainter()

    // --- Swipe/glide typing state ---
    internal val trail = ArrayList<PointF>()
    internal var gestureCell: Cell.Letter? = null
    internal var gesturing = false
    internal var trailLen = 0f
    // The pointer that owns the current letter press. A swipe is single-touch:
    // only this pointer feeds the trail, so a second finger can never stitch a
    // bogus glide onto it (BR-41 — swipe must not conflict with quick taps).
    internal var gesturePointerId = MotionEvent.INVALID_POINTER_ID

    // A symbol key that HAS long-press variants ('$', '-', '\'', '"' — BR-72),
    // pressed but not yet committed. Every other non-letter cell still fires on
    // finger-down; these four cannot, because a key that has already inserted
    // its character has nothing left to offer a variant for.
    //
    // Deliberately separate from [gestureCell] rather than widening it: that
    // field drives the swipe machinery (trail, threshold, onGesture), and a
    // symbol key must never start a glide. Keeping them apart means the swipe
    // path is untouched by this feature.
    internal var pendingCharCell: Cell.Char? = null

    // --- Long-press accent popup state ---
    internal val accentSession = AccentSession()
    internal var accentPopup: RectF? = null       // popup band in view pixels
    internal val longPressRunnable = Runnable { startAccentMode() }
    internal fun longPressTimeoutMs() = 300L
    internal fun accentActive() = accentSession.active

    // --- Shift double-tap (press twice quickly for caps lock) ---
    // Uptime of the previous shift tap; 0 = no shift tap immediately preceded
    // this one (a tap on any other key clears it, so only *consecutive* shift
    // taps can lock).
    internal var lastShiftTapAt = 0L


    // --- Backspace auto-repeat (press-and-hold to delete continuously) ---
    // The first delete fires on touch-down like any key; while the finger stays
    // down this runnable keeps firing backspaces on an accelerating cadence
    // ([KeyRepeat]) until UP/CANCEL removes it.
    internal var backspaceDelay = KeyRepeat.START_MS
    internal val backspaceRepeat = object : Runnable {
        override fun run() {
            onFunctionKey?.invoke(FunctionKey.BACKSPACE)
            backspaceDelay = KeyRepeat.next(backspaceDelay)
            postDelayed(this, backspaceDelay)
        }
    }
    /** True while a hold on the emoji page's backspace is repeating. */
    internal var emojiBackspaceHeld = false

    internal var cells: List<Cell> = emptyList()
    internal var pressed: Cell? = null

    internal var cachedCells: List<Cell>? = null
    internal var cachedKey: CellLayoutKey? = null

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = MeasureSpec.getSize(widthMeasureSpec)
        val stripReserved = page != Page.EMOJI
        val h = KeyboardGeometry.totalHeightPx(
            stripReserved = stripReserved,
            rowPx = rowHeight, funcPx = if (showsFunctionRow) funcRowHeight else 0f,
            insetPx = bottomBand, stripPx = stripBand,
            contentRows = if (page == Page.PHONE) 4 else 3,
        )
        setMeasuredDimension(w, h.toInt())
    }

    // ---- Draw ---------------------------------------------------------------

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        with(painter) { drawBoard(canvas) }
    }

    /**
     * The finger's pixel x, mapped to a logical-space point by piecewise-linear
     * interpolation across [cell]'s letter row (through each key's logical
     * centre), extrapolating past the end keys. This keeps the map continuous
     * across key boundaries — a touch between two keys resolves to a logical
     * point between their centres — so the core's adaptive tap model can decide
     * the winner. The logical y is the row's, since taps rarely cross rows.
     */
    private fun logicalTouch(cell: Cell.Letter, tx: Float): PointF {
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

    internal fun letterCenters(): Map<Char, PointF> {
        val m = HashMap<Char, PointF>()
        for (cell in cells) if (cell is Cell.Letter && cell.label.length == 1) {
            m[cell.label.first().lowercaseChar()] = PointF(cell.rect.centerX(), cell.rect.centerY())
        }
        return m
    }

    // ---- Touch --------------------------------------------------------------

    /*
     * Split note (P0-A3): the pointer handling lives in render/TouchDispatch.kt,
     * which cannot reach `super`. Where the original method ended in
     * `return super.onTouchEvent(event)`, `handleTouch` returns false and the
     * call is made here instead.
     *
     * The path that reaches it is the `when` fall-through on a standard page —
     * an actionMasked matching none of DOWN / POINTER_DOWN / MOVE / POINTER_UP
     * / UP / CANCEL (ACTION_OUTSIDE, hover and button events). Not the emoji
     * page: `onEmojiTouch` returns true on both of its returns, so that branch
     * short-circuits at `if (handleTouch(event)) return true` and never gets
     * here.
     *
     * The split is equivalent ONLY while this view is non-clickable, which
     * makes `super.onTouchEvent` return false — what the original returned on
     * that fall-through. Nothing sets isClickable/isFocusable today (the view
     * is constructed bare, in FeatherKeyImeService), so the behaviour matches.
     * Making this view clickable would silently change what an unhandled
     * action type on a standard page reports, and no test would catch it.
     */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (handleTouch(event)) return true
        return super.onTouchEvent(event)
    }

    // ---- Height animation ---------------------------------------------------

    /** Ease the rendered height scale toward [target] (a live compact/standard/
     *  tall change), resizing the IME window frame by frame. */
    private fun animateHeightScale(target: Float) {
        if (animatedHeightScale == target) return
        heightAnimator?.cancel()
        heightAnimator = ValueAnimator.ofFloat(animatedHeightScale, target).apply {
            duration = HEIGHT_ANIM_MS
            interpolator = easing
            addUpdateListener {
                animatedHeightScale = it.animatedValue as Float
                requestLayout(); invalidate()
            }
            start()
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        // Don't let the height animation or the repeat timer outlive the view.
        heightAnimator?.cancel()
        stopBackspaceRepeat()
    }

    internal fun fire(cell: Cell, tx: Float, ty: Float) {
        // Any other key breaks the shift double-tap window, so "shift, a, shift"
        // typed quickly toggles twice instead of locking caps.
        if (!(cell is Cell.Special && cell.kind == Sp.SHIFT)) lastShiftTapAt = 0L
        when (cell) {
            is Cell.Letter -> {
                // Map the finger to a *continuous* point in the core's logical
                // space so decode — not this pixel hit-test — picks the key. A
                // finger between two keys lands between their logical centres, so
                // the per-user tap model can pull a borderline touch to the key
                // the user meant. (A within-key mapping would snap to this key and
                // make the model inert.)
                val p = logicalTouch(cell, tx)
                onKeyTouch?.invoke(p.x, p.y)
            }
            is Cell.Char -> onCharKey?.invoke(cell.label)
            is Cell.Suggest -> onSuggestion?.invoke(cell.index)
            is Cell.Special -> when (cell.kind) {
                Sp.SHIFT -> onShiftTap()
                Sp.BACKSPACE -> onFunctionKey?.invoke(FunctionKey.BACKSPACE)
                Sp.ENTER -> onFunctionKey?.invoke(FunctionKey.ENTER)
                Sp.SPACE -> onFunctionKey?.invoke(FunctionKey.SPACE)
                Sp.GLOBE -> onFunctionKey?.invoke(FunctionKey.GLOBE)
                Sp.MIC -> onFunctionKey?.invoke(FunctionKey.MIC)
                Sp.TO_NUMBERS -> { page = Page.NUMBERS; requestLayout(); invalidate() }
                Sp.TO_SYMBOLS -> { page = Page.SYMBOLS; requestLayout(); invalidate() }
                Sp.TO_ALPHA -> { page = Page.ALPHA; requestLayout(); invalidate() }
                Sp.TO_EMOJI -> { page = Page.EMOJI; emojiScrollY = 0f; requestLayout(); invalidate() }
            }
        }
    }

    private companion object {
        /** Duration for a live compact/standard/tall height-scale ease (ms). */
        const val HEIGHT_ANIM_MS = 200L
    }
}
