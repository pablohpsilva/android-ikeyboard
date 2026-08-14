//! The dialpad's decimal-separator key (BR-74).
//!
//! Which character the telephone/numeric page shows between the digits, and
//! which one sits behind its long-press, is locale policy: roughly half the
//! world writes 1.5 and the other half 1,5. This is the one place that decides,
//! so the Android and iOS shells cannot disagree about it.

use crate::scripts::primary_subtag;

/// Primary language subtags that write the decimal separator as a comma (the
/// CLDR `decimal` symbol). Lowercase, primary subtag only —
/// [`decimal_separator_for`] normalizes the caller's tag down to this shape
/// before matching, and a test enforces the table stays in it.
const COMMA_DECIMAL: &[&str] = &[
    "af", "az", "be", "bg", "ca", "cs", "da", "de", "el", "es", "et", "eu", "fi", "fr", "hr", "hu",
    "hy", "id", "is", "it", "ka", "kk", "lb", "lt", "lv", "mk", "nb", "nl", "nn", "no", "pl", "pt",
    "ro", "ru", "sk", "sl", "sq", "sr", "sv", "tr", "uk", "uz", "vi",
];

/// The dialpad's separator key for the BCP-47 language `tag`: the character the
/// key shows, and the one behind its long-press.
///
/// Takes the raw tag and resolves it through this crate's own
/// [`primary_subtag`], exactly as `script_of` and `default_latin_for` do, so
/// "pt-BR" and "pt" agree and no second copy of the tag-splitting rule exists.
/// Case is folded here rather than in `primary_subtag`, whose other two callers
/// match lowercase literals and would change behaviour if it folded for them.
///
/// Unknown and empty tags take the period form: it is the safer default, since
/// a comma in a numeric field is rejected by more parsers than a period is.
#[must_use]
pub fn decimal_separator_for(tag: &str) -> (char, char) {
    let primary = primary_subtag(tag).to_ascii_lowercase();
    if COMMA_DECIMAL.contains(&primary.as_str()) {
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
    fn a_regional_tag_resolves_by_its_primary_subtag() {
        for tag in ["pt-BR", "pt_PT", "de-CH", "fr-CA"] {
            assert_eq!(decimal_separator_for(tag), (',', '.'), "tag {tag}");
        }
        assert_eq!(decimal_separator_for("en-GB"), ('.', ','));
    }

    #[test]
    fn tag_case_does_not_change_the_answer() {
        assert_eq!(decimal_separator_for("PT"), (',', '.'));
        assert_eq!(decimal_separator_for("pt-br"), (',', '.'));
    }

    #[test]
    fn luxembourgish_writes_a_comma() {
        // Found on a device whose primary language is Lëtzebuergesch: the
        // dialpad showed "." where Luxembourg writes 1,5.
        assert_eq!(decimal_separator_for("lb"), (',', '.'));
        assert_eq!(decimal_separator_for("lb-LU"), (',', '.'));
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
