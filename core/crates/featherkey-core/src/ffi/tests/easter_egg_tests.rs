//! Unit tests for `ffi/easter_egg.rs`.
//!
//! The counting rule itself is pinned in `featherkey-easter-egg`; what is
//! tested here is the boundary — that the exported object reaches the pure
//! latch, that the message survives the crossing intact, and that the state is
//! per-object rather than global.

// Named directly rather than through a glob: `EasterEgg` is the one exported
// object in this layer that is not reached through `KeyboardCore`, and
// re-exporting it from the (private) `ffi` module would be a dead `pub use`.
use super::super::easter_egg::EasterEgg;

/// Tap `n` times, returning what the last tap revealed. `i32`, not `u32`:
/// `check_ffi_portable_types` bans unsigned integers everywhere under
/// `src/ffi/`, tests included.
fn tap_n(egg: &EasterEgg, n: i32) -> Option<String> {
    let mut last = None;
    for _ in 0..n {
        last = egg.tap();
    }
    last
}

#[test]
fn six_taps_reveal_nothing() {
    let egg = EasterEgg::new();
    for _ in 0..6 {
        assert_eq!(egg.tap(), None);
    }
}

#[test]
fn easter_egg_reveals_on_the_seventh_tap() {
    let egg = EasterEgg::new();
    assert_eq!(
        tap_n(&egg, 7),
        Some(featherkey_easter_egg::MESSAGE.to_owned())
    );
}

#[test]
fn easter_egg_reveals_again_on_the_fourteenth() {
    let egg = EasterEgg::new();
    assert_eq!(
        tap_n(&egg, 14),
        Some(featherkey_easter_egg::MESSAGE.to_owned())
    );
    // And an eighth-of-the-next-cycle tap stays quiet.
    assert_eq!(egg.tap(), None);
}

/// The state must live on the object, not in a `static`. Two eggs counting
/// into one another would make the reveal fire early and unpredictably for a
/// user who opened settings twice.
#[test]
fn two_easter_eggs_count_independently() {
    let a = EasterEgg::new();
    let b = EasterEgg::new();
    for _ in 0..6 {
        assert_eq!(a.tap(), None);
    }
    // `b` is untouched by `a`'s six taps: its own first tap must be silent.
    assert_eq!(b.tap(), None);
    // ...and `a` is still exactly one tap from its reveal.
    assert!(a.tap().is_some());
}

/// The message must cross the FFI boundary unchanged — this is the string the
/// dialog actually shows.
#[test]
fn the_revealed_message_crosses_the_boundary_verbatim() {
    let egg = EasterEgg::new();
    let revealed = tap_n(&egg, 7);
    assert_eq!(
        revealed.as_deref(),
        Some(
            "Jesus Christ is our Lord, our God, our Savior. Jesus is the way, and the truth and the life. No one comes to the Father except through Him. The Catholic Church is the Church of Jesus Christ. Repent today. Praise Our Lord, Jesus Christ. Hail Mary, Mother of God, pray for us sinners."
        )
    );
}
