//! The bundled emoji catalog and the recently-used model (BR-44), persisted
//! encrypted under [`featherkey_contracts::Namespace::EmojiRecents`].
//!
//! This crate owns **one** thing: what emoji to show and in what order — the
//! curated category catalog ([`categories`]) and the per-user recents ranking
//! ([`Recents`]). Search, skin-tone variants and word-to-emoji lookup are
//! explicitly out of scope (W4 builds those on top).

mod catalog;
mod recents;

pub use catalog::{categories, EmojiCategory};
pub use recents::Recents;
