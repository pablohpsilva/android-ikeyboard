//! Every variant a base key can produce, de-duplicated, in a neutral default
//! order (used when no active language has a preference). The letters are a
//! straight port of the retired Kotlin `Accents.INVENTORY`, acute-first; the
//! symbol keys were added for BR-72 and have no Kotlin ancestor.

/// The full variant inventory for `base` (already lowercased), or `None` if
/// the key has no variants.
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

        // --- Symbol keys (BR-72) ------------------------------------------
        //
        // Each base below is a key that actually exists on the Android board:
        // '-', '$' and '"' in `CellLayout.kt`'s NUMBERS_R2, '\'' in PUNCT_R3.
        //
        // Keep this set tight. Giving a key alternates arms a long-press on it,
        // which defers its commit from finger-down to release; that is the
        // right trade for a key whose variants people actually want, and the
        // wrong one for a key they only ever tap. '.', '?' and '!' are
        // deliberately absent for exactly that reason — see the crate README.
        // "\u{20BF}" is the BITCOIN SIGN, ₿. Last in the default order: it is
        // the one entry here that is not a national currency, so it should not
        // displace a currency someone types daily — but a straight-down slide
        // still reaches it, which is the whole point of the popup.
        '$' => Some(&["€", "£", "¥", "₩", "₹", "₽", "¢", "₪", "R$", "\u{20BF}"]),
        '-' => Some(&["–", "—", "•"]),
        // Spelled as escapes: the curly quotes are visually indistinguishable
        // from the straight ones in many editors, and a silent substitution
        // here would be invisible in review.
        '\'' => Some(&["\u{2018}", "\u{2019}", "\u{201A}"]),
        '"' => Some(&["\u{201C}", "\u{201D}", "\u{201E}", "«", "»"]),

        _ => None,
    }
}
