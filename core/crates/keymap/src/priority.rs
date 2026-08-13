//! Per-language front-ordering: which of a key's inventory a given
//! language's typists reach for most, listed first. Covers the accented
//! letters and the currency key. A straight port of the
//! retired Kotlin `Accents.PRIORITY`. Every entry here must be a member of
//! the key's `inventory` set (asserted by
//! `ordering_never_drops_or_duplicates_a_variant` in `lib.rs`).
//!
//! One function per language (rather than a nested match) to stay under the
//! fitness gate's 60-line function cap.

/// The front-ordering for `base` (already lowercased) under `lang` (already
/// normalized to its primary subtag), or `None` if `lang` has no entry, or
/// no front-ordering for this specific letter.
pub(crate) fn priority_for(lang: &str, base: char) -> Option<&'static [&'static str]> {
    match lang {
        "pt" => portuguese(base),
        "lb" => luxembourgish(base),
        "fr" => french(base),
        "de" => german(base),
        "es" => spanish(base),
        _ => None,
    }
}

/// Portuguese: acute + tilde lead.
fn portuguese(base: char) -> Option<&'static [&'static str]> {
    match base {
        'a' => Some(&["á", "ã", "â", "à"]),
        'e' => Some(&["é", "ê", "è"]),
        'i' => Some(&["í"]),
        'o' => Some(&["ó", "õ", "ô", "ò"]),
        'u' => Some(&["ú"]),
        'c' => Some(&["ç"]),
        '$' => Some(&["R$"]),
        _ => None,
    }
}

/// Luxembourgish: umlaut + grave lead (the keyboard's original default).
fn luxembourgish(base: char) -> Option<&'static [&'static str]> {
    match base {
        'a' => Some(&["ä", "à", "â"]),
        'e' => Some(&["ë", "é", "è", "ê"]),
        'i' => Some(&["ï", "î"]),
        'o' => Some(&["ö", "ô"]),
        'u' => Some(&["ü", "ù", "û"]),
        'c' => Some(&["ç"]),
        'n' => Some(&["ñ"]),
        '$' => Some(&["€"]),
        _ => None,
    }
}

/// French: grave/circumflex family, cedilla.
fn french(base: char) -> Option<&'static [&'static str]> {
    match base {
        'a' => Some(&["à", "â"]),
        'e' => Some(&["é", "è", "ê", "ë"]),
        'i' => Some(&["î", "ï"]),
        'o' => Some(&["ô"]),
        'u' => Some(&["ù", "û", "ü"]),
        'c' => Some(&["ç"]),
        'y' => Some(&["ÿ"]),
        '$' => Some(&["€"]),
        _ => None,
    }
}

/// German: umlauts + eszett.
fn german(base: char) -> Option<&'static [&'static str]> {
    match base {
        'a' => Some(&["ä"]),
        'o' => Some(&["ö"]),
        'u' => Some(&["ü"]),
        's' => Some(&["ß"]),
        '$' => Some(&["€"]),
        _ => None,
    }
}

/// Spanish: acute vowels, eñe, diaeresis-u.
fn spanish(base: char) -> Option<&'static [&'static str]> {
    match base {
        'a' => Some(&["á"]),
        'e' => Some(&["é"]),
        'i' => Some(&["í"]),
        'o' => Some(&["ó"]),
        'u' => Some(&["ú", "ü"]),
        'n' => Some(&["ñ"]),
        '$' => Some(&["€"]),
        _ => None,
    }
}
