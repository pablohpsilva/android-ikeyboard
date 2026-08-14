//! The dialpad's decimal-separator key (BR-74).
//!
//! Which character the telephone/numeric page shows between the digits, and
//! which one sits behind its long-press, is locale policy: roughly half the
//! world writes 1.5 and the other half 1,5. This is the one place that decides,
//! so the Android and iOS shells cannot disagree about it.

/// Primary language subtags that write the decimal separator as a comma (the
/// CLDR `decimal` symbol). Lowercase, primary subtag only — the caller
/// normalizes (see [`decimal_separator_for`]).
const COMMA_DECIMAL: &[&str] = &[
    "af", "az", "be", "bg", "ca", "cs", "da", "de", "el", "es", "et", "eu",
    "fi", "fr", "hr", "hu", "hy", "id", "is", "it", "ka", "kk", "lt", "lv",
    "mk", "nb", "nl", "nn", "no", "pl", "pt", "ro", "ru", "sk", "sl", "sq",
    "sr", "sv", "tr", "uk", "uz", "vi",
];

/// The dialpad's separator key for `primary_tag`: the character the key shows,
/// and the one behind its long-press.
///
/// `primary_tag` must already be normalized to a lowercase primary subtag
/// ("pt-BR" -> "pt"). It is taken pre-normalized rather than as a language list
/// because the composition root already computes exactly that
/// (`featherkey-core::packs::primary_tag`), and a second copy of the
/// normalization rule here would be a duplication of knowledge (ARCHITECTURE §4).
///
/// Unknown and empty tags take the period form: it is the safer default, since
/// a comma in a numeric field is rejected by more parsers than a period is.
#[must_use]
pub fn decimal_separator_for(primary_tag: &str) -> (char, char) {
    if COMMA_DECIMAL.contains(&primary_tag) {
        (',', '.')
    } else {
        ('.', ',')
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::decimal_separator_for;

    #[test]
    fn comma_decimal_languages_show_a_comma() {
        for tag in ["pt", "de", "fr", "es", "it", "nl", "ru", "tr", "sv", "pl"] {
            assert_eq!(decimal_separator_for(tag), (',', '.'), "tag {tag}");
        }
    }

    #[test]
    fn period_decimal_languages_show_a_period() {
        for tag in ["en", "ja", "zh", "ko", "th", "he", "hi"] {
            assert_eq!(decimal_separator_for(tag), ('.', ','), "tag {tag}");
        }
    }

    #[test]
    fn an_unknown_or_empty_tag_falls_back_to_the_period_form() {
        assert_eq!(decimal_separator_for("xx"), ('.', ','));
        assert_eq!(decimal_separator_for(""), ('.', ','));
    }

    #[test]
    fn the_label_and_its_alternate_are_never_the_same_character() {
        // A long-press that types the character already on the key is a dead
        // gesture; this guards the table against a copy-paste slip.
        for tag in ["en", "pt", "de", "xx", "", "ja"] {
            let (label, alt) = decimal_separator_for(tag);
            assert_ne!(label, alt, "tag {tag}");
        }
    }

    #[test]
    fn the_table_is_lowercase_and_has_no_region_subtags() {
        // The caller normalizes; an entry with a region or a capital would be
        // dead weight that never matches.
        for entry in super::COMMA_DECIMAL {
            assert!(!entry.contains('-') && !entry.contains('_'), "{entry}");
            assert_eq!(*entry, entry.to_lowercase(), "{entry}");
        }
    }
}
