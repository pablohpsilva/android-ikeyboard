//! Every variant a base letter can produce, de-duplicated, in a neutral
//! acute-first default order (used when no active language has a
//! preference). A straight port of the retired Kotlin `Accents.INVENTORY`.

/// The full accent inventory for `base` (already lowercased), or `None` if
/// the letter has no accent variants.
pub(crate) fn inventory(base: char) -> Option<&'static [&'static str]> {
    match base {
        'a' => Some(&["á", "à", "â", "ã", "ä", "å"]),
        'e' => Some(&["é", "è", "ê", "ë"]),
        'i' => Some(&["í", "ì", "î", "ï"]),
        'o' => Some(&["ó", "ò", "ô", "õ", "ö", "ø"]),
        'u' => Some(&["ú", "ù", "û", "ü"]),
        'c' => Some(&["ç"]),
        'n' => Some(&["ñ"]),
        'y' => Some(&["ý", "ÿ"]),
        's' => Some(&["ß"]),
        _ => None,
    }
}
