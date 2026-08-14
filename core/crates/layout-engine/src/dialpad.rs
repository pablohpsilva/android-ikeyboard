//! The telephone keypad (E.161) for numeric and phone fields (BR-74).
//!
//! Row-major, four rows on one 3-column grid. Row 4 is the decimal separator and
//! `0`; the trailing backspace is a function key the shell adds, not a
//! [`DialKey`], so every row lays out on the same grid.
//!
//! Which character the separator shows is locale policy, decided by
//! [`decimal_separator_for`](crate::decimal_separator_for) — this crate already
//! owns that, which is why the rows live here rather than in a shell.

use crate::decimal_separator_for;

/// One dialpad key: the character it types, its E.161 telephone letters or
/// sub-label (empty when it has none), and its long-press alternate (empty =
/// none).
///
/// `alt` is carried as key data rather than looked up in `featherkey-keymap` on
/// purpose. Arming a long-press defers a key's commit from finger-down to
/// release, and the keymap deliberately excludes `.`, `?` and `!` for exactly
/// that reason — a key people only ever tap should not pay for a popup nobody
/// opens. Keeping the alternate here confines that cost to the dialpad's
/// separator and `0`, and leaves `.` on the symbol pages firing on contact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialKey {
    pub label: String,
    pub sub: String,
    pub alt: String,
}

impl DialKey {
    fn new(label: &str, sub: &str, alt: &str) -> Self {
        Self {
            label: label.to_owned(),
            sub: sub.to_owned(),
            alt: alt.to_owned(),
        }
    }
}

/// The dialpad's four rows for the BCP-47 language `tag`.
///
/// Only the last row varies by locale: its first key is the language's decimal
/// separator, with the other separator behind its long-press. The digits never
/// carry an alternate, so `1`–`9` still commit on contact.
#[must_use]
pub fn dialpad_rows(tag: &str) -> Vec<Vec<DialKey>> {
    let (separator, alternate) = decimal_separator_for(tag);
    vec![
        vec![
            DialKey::new("1", "", ""),
            DialKey::new("2", "ABC", ""),
            DialKey::new("3", "DEF", ""),
        ],
        vec![
            DialKey::new("4", "GHI", ""),
            DialKey::new("5", "JKL", ""),
            DialKey::new("6", "MNO", ""),
        ],
        vec![
            DialKey::new("7", "PQRS", ""),
            DialKey::new("8", "TUV", ""),
            DialKey::new("9", "WXYZ", ""),
        ],
        vec![
            DialKey::new(&separator.to_string(), "", &alternate.to_string()),
            DialKey::new("0", "+", "+"),
        ],
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::dialpad_rows;

    /// Ported from the Kotlin `DialpadTest`. "en" is a period-decimal language,
    /// so it stands in for the Kotlin test's explicit `(".", ",")`.
    #[test]
    fn rows_are_the_e161_telephone_keypad() {
        let rows = dialpad_rows("en");
        assert_eq!(rows.len(), 4);
        // Row 4 is two character keys; the shell adds backspace as the third
        // cell, so all four rows share one 3-column grid.
        assert_eq!(
            rows.iter().map(Vec::len).collect::<Vec<_>>(),
            vec![3, 3, 3, 2]
        );
        let labels: Vec<&str> = rows.iter().flatten().map(|k| k.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0"]
        );
        // E.161 letter subtitles, and the "+" hint under zero.
        let subs: Vec<&str> = rows.iter().flatten().map(|k| k.sub.as_str()).collect();
        assert_eq!(
            subs,
            vec!["", "ABC", "DEF", "GHI", "JKL", "MNO", "PQRS", "TUV", "WXYZ", "", "+"]
        );
    }

    #[test]
    fn the_separator_key_carries_the_other_separator_as_its_alternate() {
        assert_eq!(dialpad_rows("en")[3][0].alt, ",");
        assert_eq!(dialpad_rows("pt")[3][0].alt, ".");
        assert_eq!(dialpad_rows("pt")[3][0].label, ",");
    }

    #[test]
    fn zero_offers_plus_on_long_press() {
        let rows = dialpad_rows("en");
        let zero = &rows[3][1];
        assert_eq!(zero.label, "0");
        assert_eq!(zero.sub, "+");
        assert_eq!(zero.alt, "+");
    }

    #[test]
    fn the_digits_have_no_alternates_so_they_still_fire_on_contact() {
        let rows = dialpad_rows("en");
        let digits: Vec<_> = rows
            .iter()
            .flatten()
            .filter(|k| k.label.parse::<u8>().is_ok() && k.label != "0")
            .collect();
        assert_eq!(digits.len(), 9);
        assert!(digits.iter().all(|k| k.alt.is_empty()));
    }

    /// New here: the Kotlin took the separator as an argument, so it could not
    /// test that the locale actually reaches the rows. Only the last row may
    /// differ between two locales.
    #[test]
    fn only_the_last_row_varies_by_locale() {
        let en = dialpad_rows("en");
        let pt = dialpad_rows("pt-BR");
        assert_eq!(en[..3], pt[..3]);
        assert_ne!(en[3], pt[3]);
    }

    /// An unknown tag must still produce a usable keypad rather than an empty
    /// or panicking one — `decimal_separator_for` falls back to the period form.
    #[test]
    fn an_unknown_tag_still_yields_a_full_keypad() {
        let rows = dialpad_rows("zz");
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[3][0].label, ".");
    }
}
