//! Unit tests for the SHARK² path scorer.
//!
//! Split out of `score.rs` to keep that file under the 500-line fitness
//! limit, following the same convention as `featherkey-personalization`
//! and `featherkey-autocorrect`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use crate::key_path;

/// A QWERTY a–z grid (unit spacing, rows staggered) — enough for path fixtures.
fn qwerty() -> HashMap<char, Point> {
    let rows = [
        ("qwertyuiop", 0.0f32, 0.0f32),
        ("asdfghjkl", 0.5, 1.0),
        ("zxcvbnm", 1.5, 2.0),
    ];
    let mut m = HashMap::new();
    for (letters, x0, y) in rows {
        for (i, ch) in letters.chars().enumerate() {
            m.insert(
                ch,
                Point {
                    x: x0 + i as f32,
                    y,
                },
            );
        }
    }
    m
}

/// The polyline through a word's key centres (the ideal path of a perfect swipe).
fn trace(centers: &HashMap<char, Point>, word: &str) -> Vec<Point> {
    key_path(word, |c| centers.contains_key(&c))
        .into_iter()
        .filter_map(|c| centers.get(&c).copied())
        .collect()
}

/// A symmetric b/(a,e) layout: a and e mirror across x=0, so a gesture straight
/// down from b is geometrically equidistant to "ba" and "be" — a clean tie.
fn symmetric() -> HashMap<char, Point> {
    HashMap::from([
        ('b', Point { x: 0.0, y: 0.0 }),
        ('a', Point { x: -1.0, y: 1.0 }),
        ('e', Point { x: 1.0, y: 1.0 }),
    ])
}

fn straight_down() -> Vec<Point> {
    vec![
        Point { x: 0.0, y: 0.0 },
        Point { x: 0.0, y: 0.5 },
        Point { x: 0.0, y: 1.0 },
    ]
}

#[test]
fn a_swipe_over_the_letters_decodes_to_that_word() {
    let centers = qwerty();
    let idx = GestureIndex::build(&["hello", "help", "hero", "world"]);
    let path = trace(&centers, "hello");
    let out = decode(&path, &centers, &idx, |_| u32::MAX, &HashMap::new(), 4);
    assert_eq!(out.first().map(String::as_str), Some("hello"));
}

#[test]
fn too_few_points_is_not_a_gesture() {
    let centers = qwerty();
    let idx = GestureIndex::build(&["hello"]);
    let two = vec![Point { x: 0.0, y: 0.0 }, Point { x: 1.0, y: 0.0 }];
    assert!(decode(&two, &centers, &idx, |_| u32::MAX, &HashMap::new(), 4).is_empty());
}

#[test]
fn no_centers_is_not_a_gesture() {
    let idx = GestureIndex::build(&["hello"]);
    let path = vec![
        Point { x: 0.0, y: 0.0 },
        Point { x: 1.0, y: 0.0 },
        Point { x: 2.0, y: 0.0 },
    ];
    assert!(decode(
        &path,
        &HashMap::new(),
        &idx,
        |_| u32::MAX,
        &HashMap::new(),
        4
    )
    .is_empty());
}

#[test]
fn results_are_deduped_and_capped_at_the_limit() {
    let centers = qwerty();
    let idx = GestureIndex::build(&["hello", "hello", "help", "hero"]);
    let path = trace(&centers, "hello");
    let out = decode(&path, &centers, &idx, |_| u32::MAX, &HashMap::new(), 2);
    assert_eq!(out.len(), 2);
    assert_eq!(out.first().map(String::as_str), Some("hello"));
    assert_eq!(out.iter().filter(|w| *w == "hello").count(), 1); // deduped
}

#[test]
fn a_learned_word_wins_a_geometric_tie() {
    let centers = symmetric();
    let idx = GestureIndex::build(&["ba", "be"]);
    let path = straight_down();
    let none = HashMap::new();
    // No signal → deterministic word order breaks the tie ("ba" < "be").
    assert_eq!(
        decode(&path, &centers, &idx, |_| u32::MAX, &none, 2),
        vec!["ba".to_string(), "be".to_string()]
    );
    // "be" carries user evidence → it wins the tie.
    let be_learned = HashMap::from([("be".to_string(), SEEN_DISCOUNT)]);
    assert_eq!(
        decode(&path, &centers, &idx, |_| u32::MAX, &be_learned, 1),
        vec!["be".to_string()]
    );
    // "ba" carries it instead → "ba" wins.
    let ba_learned = HashMap::from([("ba".to_string(), SEEN_DISCOUNT)]);
    assert_eq!(
        decode(&path, &centers, &idx, |_| u32::MAX, &ba_learned, 1),
        vec!["ba".to_string()]
    );
}

#[test]
fn standing_orders_the_discount_mine_then_seen_then_unlearned() {
    // The ORDER is the contract. The constants are guesses (design §9.1) and
    // no test may pin them, or tuning them becomes a test-editing exercise.
    let mine = standing_discount(Standing::Mine).expect("Mine has an opinion");
    let seen = standing_discount(Standing::Seen).expect("Seen has an opinion");
    assert!(mine < seen, "an earned word must beat a merely-seen one");
    assert!(
        seen < freq_discount(0),
        "any evidence must beat even the commonest word the user has never used"
    );
    assert_eq!(
        standing_discount(Standing::Unknown),
        None,
        "no opinion must be absence, so the frequency curve decides"
    );
}

#[test]
fn an_empty_bias_map_reproduces_the_bundled_frequency_ranking() {
    // I-3: a profile with no learned data must decode exactly as before this
    // change. The failure this guards against is an override map whose
    // absent entries collapse to one flat discount, which would destroy the
    // frequency ordering for every word the user has never touched.
    let centers = symmetric();
    let idx = GestureIndex::build(&["ba", "be"]);
    let path = straight_down();
    let rank = |w: &str| if w == "be" { 0 } else { 500 };
    assert_eq!(
        decode(&path, &centers, &idx, rank, &HashMap::new(), 2),
        vec!["be".to_string(), "ba".to_string()],
        "commoner word first, exactly as bundled frequency dictates"
    );
}

#[test]
fn a_defended_word_beats_a_commoner_one_of_the_same_shape() {
    // The reported bug, reduced: "ba" is far commoner, the paths tie, and the
    // user has earned "be". Their evidence must decide.
    let centers = symmetric();
    let idx = GestureIndex::build(&["ba", "be"]);
    let path = straight_down();
    let rank = |w: &str| if w == "ba" { 0 } else { 500 };
    assert_eq!(
        decode(&path, &centers, &idx, rank, &HashMap::new(), 1),
        vec!["ba".to_string()],
        "without evidence the commoner word wins"
    );
    let bias = HashMap::from([(
        "be".to_string(),
        standing_discount(Standing::Mine).unwrap_or(0.0),
    )]);
    assert_eq!(
        decode(&path, &centers, &idx, rank, &bias, 1),
        vec!["be".to_string()],
        "one defence outweighs a 500-rank frequency gap"
    );
}

#[test]
fn merely_seen_loses_to_earned_but_still_beats_the_unlearned() {
    let centers = symmetric();
    let idx = GestureIndex::build(&["ba", "be"]);
    let path = straight_down();
    let rank = |_: &str| 0u32; // both maximally common: only standing differs
    let bias = HashMap::from([
        (
            "ba".to_string(),
            standing_discount(Standing::Seen).unwrap_or(0.0),
        ),
        (
            "be".to_string(),
            standing_discount(Standing::Mine).unwrap_or(0.0),
        ),
    ]);
    assert_eq!(
        decode(&path, &centers, &idx, rank, &bias, 2),
        vec!["be".to_string(), "ba".to_string()]
    );
}

#[test]
fn a_more_frequent_word_wins_a_geometric_tie() {
    let centers = symmetric();
    let idx = GestureIndex::build(&["ba", "be"]);
    let path = straight_down();
    let none = HashMap::new();
    // "be" ranks best (0 → 0.70 discount), "ba" unranked (1.0) → "be" wins.
    let rank = |w: &str| if w == "be" { 0 } else { u32::MAX };
    assert_eq!(
        decode(&path, &centers, &idx, rank, &none, 1),
        vec!["be".to_string()]
    );
}

#[test]
fn freq_discount_matches_the_kotlin_curve() {
    assert!((freq_discount(0) - 0.70).abs() < 1e-6); // most common
    assert!((freq_discount(4000) - 0.85).abs() < 1e-6); // FREQ_MIN + 0.30*0.5
    assert!((freq_discount(8000) - 1.0).abs() < 1e-6); // clamped at the span
    assert!((freq_discount(20000) - 1.0).abs() < 1e-6); // clamp holds past span
    assert!((freq_discount(u32::MAX) - 1.0).abs() < 1e-6); // unranked
}

#[test]
fn a_capitalised_vocabulary_word_is_still_found_in_the_lowercase_bias_map() {
    // The bias map is keyed lowercase (casing is not evidence), but a few
    // vocabulary words are genuinely capitalised — "I'm", "I've", "I'll", "I'd".
    // Without the precomputed key those four could never receive a bias.
    let centers = symmetric();
    let idx = GestureIndex::build(&["Ba", "be"]);
    let path = straight_down();
    let bias = HashMap::from([("ba".to_string(), MINE_DISCOUNT)]);
    assert_eq!(
        decode(&path, &centers, &idx, |_| u32::MAX, &bias, 1),
        vec!["Ba".to_string()],
        "the entry is filed under its lowercase form but committed as spelled"
    );
}
