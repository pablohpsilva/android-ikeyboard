package com.featherkey.keyboard.render

/*
 * The cell grid: the model a page is laid out into ([Cell], [Sp], [Page]) and
 * the two functions that build it. Extracted from KeyboardView unchanged; the
 * view still owns the geometry inputs (`width`, `page`, `affixKeys`, the band
 * heights) and the layout cache, so these are extensions on it.
 */

import android.graphics.RectF
import com.featherkey.keyboard.CellLayoutKey
import com.featherkey.keyboard.DialKey
import com.featherkey.keyboard.KeyboardGeometry
import com.featherkey.keyboard.KeyboardView
import com.featherkey.keyboard.Rect4
import com.featherkey.keyboard.RenderKey

internal enum class Page { ALPHA, NUMBERS, SYMBOLS, EMOJI, PHONE }

internal enum class Sp { SHIFT, BACKSPACE, ENTER, SPACE, GLOBE, MIC, TO_NUMBERS, TO_SYMBOLS, TO_ALPHA, TO_EMOJI }

internal sealed class Cell(val rect: RectF) {
    /** [lx],[ly] = key centre and [lw] = key width, in the core's logical
     *  space, so a finger's pixel offset within [rect] can be mapped back to
     *  a logical touch point for the adaptive tap model (single-key fallback). */
    class Letter(
        rect: RectF, val label: String,
        val lx: Float, val ly: Float, val lw: Float,
    ) : Cell(rect)
    /** [alt] is this key's own long-press variant ("" = ask the keymap instead);
     *  see [com.featherkey.keyboard.Alternates]. */
    class Char(rect: RectF, val label: String, val sub: String = "", val alt: String = "") : Cell(rect)
    class Special(rect: RectF, val kind: Sp) : Cell(rect)
    class Suggest(rect: RectF, val index: Int) : Cell(rect)
}

internal val NUMBERS_R1 = "1234567890".map { it.toString() }
internal val NUMBERS_R2 = listOf("-", "/", ":", ";", "(", ")", "$", "&", "@", "\"")
internal val SYMBOLS_R1 = listOf("[", "]", "{", "}", "#", "%", "^", "*", "+", "=")
internal val SYMBOLS_R2 = listOf("_", "\\", "|", "~", "<", ">", "€", "£", "¥", "•")
internal val PUNCT_R3 = listOf(".", ",", "?", "!", "'")

/** Built-in QWERTY in the core's 1000×360 logical space, for decode fallback. */
internal val FALLBACK_QWERTY: List<RenderKey> = buildList {
    fun row(chars: String, rowIndex: Int, x0: Float) {
        chars.forEachIndexed { i, ch -> add(RenderKey(ch.toString(), x0 + i * 100f, rowIndex * 120f, 100f, 120f)) }
    }
    row("qwertyuiop", 0, 0f); row("asdfghjkl", 1, 50f); row("zxcvbnm", 2, 150f)
}

/** Built-in E.161 keypad, used until the core pushes the real rows — the dialpad's
 *  [FALLBACK_QWERTY]. Period-decimal, the safer default: a comma in a numeric
 *  field is rejected by more parsers than a period is. */
internal val FALLBACK_DIALPAD: List<List<DialKey>> = listOf(
    listOf(DialKey("1", ""), DialKey("2", "ABC"), DialKey("3", "DEF")),
    listOf(DialKey("4", "GHI"), DialKey("5", "JKL"), DialKey("6", "MNO")),
    listOf(DialKey("7", "PQRS"), DialKey("8", "TUV"), DialKey("9", "WXYZ")),
    listOf(DialKey(".", "", ","), DialKey("0", "+", "+")),
)

internal fun KeyboardView.layoutCells(): List<Cell> {
    // The dialpad rows version is included on every page, not only the dialpad:
    // a language change is rare and rebuilding the alpha cells costs one layout
    // pass, whereas a page conditional here is a second place that has to know
    // which page uses it.
    val key = CellLayoutKey(width, height, page.ordinal, keysVersion, affixKeys, dialRowsVersion)
    val hit = cachedCells
    if (hit != null && key == cachedKey) return hit
    val built = buildCells(width, height)
    cachedCells = built; cachedKey = key
    return built
}

/**
 * The board geometry for one layout pass, plus the row builders that consume it.
 *
 * These were local `fun`s closing over `buildCells`'s locals. Promoting the
 * locals to fields is what lets the builders become methods — the arithmetic in
 * each is unchanged, and `top` still advances as a single running cursor down
 * the board, which is why it is a `var` here rather than a parameter.
 */
private class Grid(
    val w: Int,
    val sideMargin: Float,
    val contentW: Float,
    val baseKeyW: Float,
    val sideW: Float,
    val keyGap: Float,
    val rowHeight: Float,
    val rowGap: Float,
    var top: Float,
) {
    val out = ArrayList<Cell>()

    fun rowStart(n: Int) = sideMargin + (contentW - (n * baseKeyW + (n - 1) * keyGap)) / 2f

    /** A char/letter row of equal-width keys, centred. */
    fun charRow(labels: List<String>, decodeKeys: List<RenderKey>?) {
        val n = labels.size
        var x = rowStart(n)
        val kt = top + rowGap / 2f; val kb = top + rowHeight - rowGap / 2f
        for (i in 0 until n) {
            val r = RectF(x, kt, x + baseKeyW, kb)
            out += if (decodeKeys != null) {
                val k = decodeKeys[i]
                Cell.Letter(r, k.label, k.x + k.width / 2f, k.y + k.height / 2f, k.width)
            } else Cell.Char(r, labels[i])
            x += baseKeyW + keyGap
        }
        top += rowHeight
    }

    /** Last content row: [left special] middle [backspace]. `fill` spreads the
     *  middle keys edge-to-edge (number/symbol pages); otherwise they are
     *  centred at their natural width (letter page). */
    fun lastRow(left: Sp, middleLabels: List<String>, decodeKeys: List<RenderKey>?, fill: Boolean) {
        val kt = top + rowGap / 2f; val kb = top + rowHeight - rowGap / 2f
        out += Cell.Special(RectF(sideMargin, kt, sideMargin + sideW, kb), left)
        val bsLeft = w - sideMargin - sideW
        out += Cell.Special(RectF(bsLeft, kt, w - sideMargin, kb), Sp.BACKSPACE)
        val n = middleLabels.size
        if (fill) {
            val avail = (bsLeft - keyGap) - (sideMargin + sideW + keyGap)
            val kw = (avail - keyGap * (n - 1)) / n
            var x = sideMargin + sideW + keyGap
            for (i in 0 until n) {
                out += Cell.Char(RectF(x, kt, x + kw, kb), middleLabels[i]); x += kw + keyGap
            }
        } else {
            var x = rowStart(n)
            for (i in 0 until n) {
                val r = RectF(x, kt, x + baseKeyW, kb)
                out += if (decodeKeys != null) {
                    val k = decodeKeys[i]
                    Cell.Letter(r, k.label, k.x + k.width / 2f, k.y + k.height / 2f, k.width)
                } else Cell.Char(r, middleLabels[i])
                x += baseKeyW + keyGap
            }
        }
        top += rowHeight
    }

    /** A dialpad row. Takes its own [rowH]: the dialpad's rows are taller than
     *  the letter page's (see [KeyboardGeometry.dialRowPx]), and this Grid's
     *  [rowHeight] is the letter page's. */
    fun dialRow(keys: List<DialKey>, cols: Int, rowH: Float, backspace: Boolean) {
        val kt = top + rowGap / 2f; val kb = top + rowH - rowGap / 2f
        val kw = (contentW - keyGap * (cols - 1)) / cols
        var x = sideMargin
        for (k in keys) {
            out += Cell.Char(RectF(x, kt, x + kw, kb), k.label, k.sub, k.alt); x += kw + keyGap
        }
        if (backspace) { out += Cell.Special(RectF(x, kt, x + kw, kb), Sp.BACKSPACE) }
        top += rowH
    }
}

internal fun KeyboardView.buildCells(w: Int, h: Int): List<Cell> {
    // The emoji page draws and hit-tests itself (its grid is far too many keys
    // to model as [Cell]s), so it contributes no cells to the standard grid.
    if (page == Page.EMOJI) return emptyList()
    val g = newGrid(w)
    addStripCells(g)
    addPageRows(g)
    addFunctionRow(g)
    return g.out
}

private fun KeyboardView.newGrid(w: Int): Grid {
    val contentW = w - sideMargin * 2
    // Letter-key width adapts to the widest alpha row so a 12-column Cyrillic
    // block fits; number/symbol pages keep their fixed 10 columns. A bottom
    // alpha row of `n` letters plus the two 1.5-width side keys spans `n + 3`
    // columns, so the widest row (max 12) sets the count and everything else
    // fits within it.
    val cols = if (page == Page.ALPHA) {
        maxOf(10, renderKeys.groupBy { it.y }.values.maxOfOrNull { it.size } ?: 10)
    } else {
        10
    }
    val baseKeyW = (contentW - keyGap * (cols - 1)) / cols
    return Grid(
        w = w,
        sideMargin = sideMargin,
        contentW = contentW,
        baseKeyW = baseKeyW,
        sideW = baseKeyW * 1.5f,
        keyGap = keyGap,
        rowHeight = rowHeight,
        rowGap = rowGap,
        // The suggestion band occupies the top [stripBand] px (a constant
        // height) and the key grid starts just below it.
        top = KeyboardGeometry.contentTopPx(stripReserved = true, stripPx = stripBand),
    )
}

/** Strip band: [settings] [sugg0] [sugg1] [sugg2] [voice]. iconW = band →
 *  square icons. The globe/mic reuse Sp.GLOBE/Sp.MIC, so their draw and
 *  onFunctionKey wiring is unchanged (globe → Settings, mic → voice). The three
 *  Suggest cells span the band; they take taps only where a suggestion is
 *  actually drawn. */
private fun KeyboardView.addStripCells(g: Grid) {
    val band = stripBand
    val strip = KeyboardGeometry.stripSubRects(g.w.toFloat(), band, band)
    fun rf(r: Rect4) = RectF(r.left, r.top, r.right, r.bottom)
    g.out += Cell.Special(rf(strip.settings), Sp.GLOBE)
    strip.suggestions.forEachIndexed { i, r -> g.out += Cell.Suggest(rf(r), i) }
    g.out += Cell.Special(rf(strip.voice), Sp.MIC)
}

private fun KeyboardView.addPageRows(g: Grid) {
    when (page) {
        Page.ALPHA -> {
            val rows = renderKeys.groupBy { it.y }.toSortedMap().values.map { it.sortedBy { k -> k.x } }
            val r1 = rows.getOrElse(0) { emptyList() }
            val r2 = rows.getOrElse(1) { emptyList() }
            val r3 = rows.getOrElse(2) { emptyList() }
            g.charRow(r1.map { it.label }, r1)
            g.charRow(r2.map { it.label }, r2)
            g.lastRow(Sp.SHIFT, r3.map { it.label }, r3, fill = false)
        }
        Page.NUMBERS -> {
            g.charRow(NUMBERS_R1, null)
            g.charRow(NUMBERS_R2, null)
            g.lastRow(Sp.TO_SYMBOLS, PUNCT_R3, null, fill = true)
        }
        Page.SYMBOLS -> {
            g.charRow(SYMBOLS_R1, null)
            g.charRow(SYMBOLS_R2, null)
            g.lastRow(Sp.TO_NUMBERS, PUNCT_R3, null, fill = true)
        }
        Page.EMOJI -> Unit // handled by the early return above; builds no cells
        Page.PHONE -> {
            // Row 4 is two DialKeys plus the view's backspace = three cells, so
            // all four rows share one 3-column grid.
            val h = dialRowHeight
            dialRows.forEachIndexed { i, r ->
                g.dialRow(r, cols = 3, rowH = h, backspace = i == dialRows.lastIndex)
            }
        }
    }
}

/**
 * Function row: [123|ABC] [emoji] [affix?] [ space ] [affix?] [ return ].
 * The emoji key sits between the page-switch key and the space bar
 * (iOS-style). On the letter page, email/URL fields insert one affix key on
 * each side of the space bar (email → "@" | space | "." ; URL → "." | space
 * | "/"); the space bar shrinks to fit. Other pages carry these characters
 * already, so no affixes are added there. The dialpad (numeric-only fields)
 * is fully numeric and omits this row entirely.
 */
private fun KeyboardView.addFunctionRow(g: Grid) {
    if (!showsFunctionRow) return
    val kt = g.top + g.rowGap / 2f; val kb = g.top + funcRowHeight - g.rowGap / 2f
    val fSideW = g.baseKeyW * 2f
    val leftKind = if (page == Page.ALPHA) Sp.TO_NUMBERS else Sp.TO_ALPHA
    g.out += Cell.Special(RectF(g.sideMargin, kt, g.sideMargin + fSideW, kb), leftKind)
    val retLeft = g.w - g.sideMargin - fSideW
    g.out += Cell.Special(RectF(retLeft, kt, g.w - g.sideMargin, kb), Sp.ENTER)
    val emojiLeft = g.sideMargin + fSideW + g.keyGap
    val emojiW = g.baseKeyW * 1.2f
    g.out += Cell.Special(RectF(emojiLeft, kt, emojiLeft + emojiW, kb), Sp.TO_EMOJI)

    var spaceLeft = emojiLeft + emojiW + g.keyGap
    var spaceRight = retLeft - g.keyGap
    if (page == Page.ALPHA && affixKeys.size == 2) {
        val aw = g.baseKeyW
        g.out += Cell.Char(RectF(spaceLeft, kt, spaceLeft + aw, kb), affixKeys[0])
        spaceLeft += aw + g.keyGap
        g.out += Cell.Char(RectF(spaceRight - aw, kt, spaceRight, kb), affixKeys[1])
        spaceRight -= aw + g.keyGap
    }
    g.out += Cell.Special(RectF(spaceLeft, kt, spaceRight, kb), Sp.SPACE)
    g.top += funcRowHeight
}
