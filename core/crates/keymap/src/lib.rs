//! Long-press accent alternates for the Latin letters (BR-72, BR-18), ported
//! verbatim from the retired Kotlin `Accents` object: same inventory, same
//! per-language front-ordering.
//!
//! [`alternates_for`] orders variants by the first of the caller's active
//! languages (preference order, primary first) that actually front-orders
//! the letter; an English-primary user with Portuguese enabled still gets
//! the Portuguese order — the post-Tier-1 fix, verified on-device, that the
//! ordering tests below preserve.

mod inventory;
mod priority;

use inventory::inventory;
use priority::priority_for;

/// Accent variants for `base`, ordered for the first of `langs` that has a
/// front-ordering for this letter; otherwise the default (acute-first)
/// inventory order. Never contains duplicates, always spans the full
/// inventory for the letter, and is empty for a letter with no accents.
#[must_use]
pub fn alternates_for(base: char, langs: &[String]) -> Vec<String> {
    let Some(inv) = inventory(lowercase(base)) else {
        return Vec::new();
    };
    let front = langs
        .iter()
        .find_map(|lang| priority_for(&primary_tag(lang), lowercase(base)));
    let Some(front) = front else {
        return inv.iter().map(|s| (*s).to_owned()).collect();
    };
    dedupe_front_then_rest(front, inv)
}

/// Whether `base` has any accent variants at all.
#[must_use]
pub fn has_alternates(base: char) -> bool {
    inventory(lowercase(base)).is_some()
}

fn lowercase(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Normalize a language tag to its primary subtag: "pt-BR" -> "pt".
fn primary_tag(tag: &str) -> String {
    tag.split(['-', '_']).next().unwrap_or(tag).to_lowercase()
}

/// `front` (guarded to inventory membership), then the rest of `inventory`,
/// de-duped while preserving first-seen order — the Rust equivalent of the
/// Kotlin `LinkedHashSet` build.
fn dedupe_front_then_rest(front: &[&str], inventory: &[&str]) -> Vec<String> {
    let mut ordered: Vec<String> = Vec::with_capacity(inventory.len());
    for v in front {
        if inventory.contains(v) && !ordered.iter().any(|o| o == v) {
            ordered.push((*v).to_owned());
        }
    }
    for v in inventory {
        if !ordered.iter().any(|o| o == v) {
            ordered.push((*v).to_owned());
        }
    }
    ordered
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn langs(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|t| (*t).to_owned()).collect()
    }

    // --- Coverage: every common variant is offered (AccentsTest.vowels_offer_the_full_western_european_set) ---

    #[test]
    fn e_offers_the_full_set() {
        assert_eq!(alternates_for('e', &[]), vec!["é", "è", "ê", "ë"]);
    }

    #[test]
    fn a_offers_the_full_set() {
        let mut got = alternates_for('a', &[]);
        got.sort_unstable();
        let mut want = vec!["á", "à", "â", "ã", "ä", "å"];
        want.sort_unstable();
        assert_eq!(got, want);
    }

    #[test]
    fn n_offers_only_n_tilde() {
        assert_eq!(alternates_for('n', &[]), vec!["ñ"]);
    }

    #[test]
    fn o_offers_the_full_set() {
        let mut got = alternates_for('o', &[]);
        got.sort_unstable();
        let mut want = vec!["ó", "ò", "ô", "õ", "ö", "ø"];
        want.sort_unstable();
        assert_eq!(got, want);
    }

    #[test]
    fn base_with_no_alternates_is_empty() {
        assert!(alternates_for('q', &[]).is_empty());
        assert!(!has_alternates('q'));
        assert!(has_alternates('e'));
    }

    // --- Ordering follows the primary (accented) language --------------------

    #[test]
    fn default_order_leads_with_the_acute() {
        assert_eq!(alternates_for('a', &[]), vec!["á", "à", "â", "ã", "ä", "å"]);
        assert_eq!(alternates_for('o', &[]), vec!["ó", "ò", "ô", "õ", "ö", "ø"]);
    }

    #[test]
    fn portuguese_leads_with_acute_then_tilde() {
        let pt = langs(&["pt"]);
        assert_eq!(alternates_for('a', &pt).first().unwrap(), "á");
        assert_eq!(alternates_for('a', &pt)[1], "ã");
        assert_eq!(alternates_for('o', &pt).first().unwrap(), "ó");
        assert_eq!(alternates_for('o', &pt)[1], "õ");
        assert_eq!(alternates_for('i', &pt).first().unwrap(), "í");
        assert_eq!(alternates_for('u', &pt).first().unwrap(), "ú");
        assert_eq!(alternates_for('e', &pt).first().unwrap(), "é");
    }

    #[test]
    fn luxembourgish_leads_with_umlaut_and_grave() {
        let lb = langs(&["lb"]);
        assert_eq!(alternates_for('a', &lb).first().unwrap(), "ä");
        assert_eq!(alternates_for('e', &lb).first().unwrap(), "ë");
    }

    // The ordering test: a French-primary active set puts é before ë, and a
    // German-primary set puts ä before â.
    #[test]
    fn french_primary_puts_e_acute_before_e_diaeresis() {
        let fr = langs(&["fr"]);
        let v = alternates_for('e', &fr);
        let pos_e_acute = v.iter().position(|s| s == "é").unwrap();
        let pos_e_diaeresis = v.iter().position(|s| s == "ë").unwrap();
        assert!(pos_e_acute < pos_e_diaeresis);
    }

    #[test]
    fn german_primary_puts_a_umlaut_before_a_circumflex() {
        let de = langs(&["de"]);
        let v = alternates_for('a', &de);
        let pos_a_umlaut = v.iter().position(|s| s == "ä").unwrap();
        let pos_a_circumflex = v.iter().position(|s| s == "â").unwrap();
        assert!(pos_a_umlaut < pos_a_circumflex);
    }

    #[test]
    fn german_leads_with_the_umlaut() {
        let de = langs(&["de"]);
        assert_eq!(alternates_for('a', &de).first().unwrap(), "ä");
        assert_eq!(alternates_for('o', &de).first().unwrap(), "ö");
        assert_eq!(alternates_for('u', &de).first().unwrap(), "ü");
    }

    #[test]
    fn the_first_accented_language_wins_when_primary_has_no_accents() {
        // English carries no accents, so a secondary Portuguese decides the order.
        assert_eq!(
            alternates_for('a', &langs(&["pt"])),
            alternates_for('a', &langs(&["en", "pt"])),
        );
    }

    #[test]
    fn a_region_suffix_is_ignored() {
        assert_eq!(
            alternates_for('a', &langs(&["pt"])),
            alternates_for('a', &langs(&["pt-BR"])),
        );
    }

    #[test]
    fn ordering_never_drops_or_duplicates_a_variant() {
        let lang_sets: Vec<Vec<String>> = vec![
            langs(&[]),
            langs(&["pt"]),
            langs(&["lb"]),
            langs(&["fr"]),
            langs(&["de"]),
            langs(&["es"]),
            langs(&["en", "pt"]),
        ];
        for base in ['a', 'e', 'i', 'o', 'u', 'c', 'n', 'y', 's'] {
            let mut full = alternates_for(base, &[]);
            full.sort_unstable();
            for set in &lang_sets {
                let mut v = alternates_for(base, set);
                let before_len = v.len();
                v.sort_unstable();
                v.dedup();
                assert_eq!(v.len(), before_len, "no duplicates for '{base}' {set:?}");
                assert_eq!(v, full, "same superset for '{base}' {set:?}");
            }
        }
    }

    #[test]
    fn uppercase_base_maps_same_as_lowercase() {
        assert_eq!(alternates_for('a', &[]), alternates_for('A', &[]));
        assert_eq!(
            alternates_for('a', &langs(&["pt"])),
            alternates_for('A', &langs(&["pt"])),
        );
    }

    #[test]
    fn letters_without_accents_are_empty() {
        assert!(alternates_for('q', &[]).is_empty());
        assert!(!has_alternates('q'));
        assert!(has_alternates('e'));
    }
}
