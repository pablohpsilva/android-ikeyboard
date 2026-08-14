package com.featherkey.keyboard

/**
 * One dialpad key: the digit/char it types, its E.161 telephone letters or
 * sub-label ("" when it has none), and its long-press alternate ("" = none).
 *
 * [alt] is carried as data rather than looked up in the core's keymap on
 * purpose. Arming a long-press defers a key's commit from finger-down to
 * release, and `featherkey-keymap` deliberately excludes '.', '?' and '!' for
 * exactly that reason — a key people only ever tap should not pay for a popup
 * nobody opens. Keeping the alternate here confines that cost to the dialpad's
 * separator and '0', and leaves '.' on the symbol pages firing on contact.
 */
data class DialKey(val label: String, val sub: String, val alt: String = "")

/**
 * Telephone keypad (E.161) for numeric and phone fields. Row-major.
 *
 * Row 4 is the separator and '0'; the trailing backspace is a function key
 * added by the view, not a [DialKey], so all four rows lay out on one 3-column
 * grid. Which character the separator shows is locale policy and is decided in
 * the core (`featherkey-layout-engine::decimal_separator_for`) — this takes it
 * as an argument and knows nothing about languages itself.
 */
object Dialpad {
    fun rows(separator: String, alternate: String): List<List<DialKey>> = listOf(
        listOf(DialKey("1", ""), DialKey("2", "ABC"), DialKey("3", "DEF")),
        listOf(DialKey("4", "GHI"), DialKey("5", "JKL"), DialKey("6", "MNO")),
        listOf(DialKey("7", "PQRS"), DialKey("8", "TUV"), DialKey("9", "WXYZ")),
        listOf(DialKey(separator, "", alternate), DialKey("0", "+", "+")),
    )
}
