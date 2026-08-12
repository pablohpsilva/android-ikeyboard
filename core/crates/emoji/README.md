# featherkey-emoji

The bundled emoji catalog (BR-44) and the recently-used model — the emoji
page's category list and the most-recent-first recents ranking, persisted
encrypted under `Namespace::EmojiRecents` through the injected `SecureStore`
port.

Recents record newest-first, cap at 30 (matching the retired Kotlin
`EmojiRecents.MAX`), and dedupe by moving a repeat use to the front rather
than adding a second entry. `Recents::import` gives idempotent,
order-preserving set-semantics for migrating the legacy Kotlin
`EmojiRecents` (a plain, newline-joined `SharedPreferences` list): an
already-known entry (local or previously imported) is left where it is, and
a genuinely new one is appended behind the existing list rather than jumping
to the front — the migrated snapshot never outranks what the user has
actually done since.

The catalog (`categories`) is a straight port of the retired Kotlin
`EmojiData.categories` — same categories, same order, same tab glyphs, same
emoji, as `String`s (not `char`s: many entries are multi-codepoint skin
tones, ZWJ sequences, and regional-indicator flag pairs).

## Serves (BRs)

BR-44.

## Tests

Inline unit tests in `src/recents.rs` and `src/catalog.rs`; BDD spec in
`core/features/emoji.feature`.

## Deferred

- Search, skin-tone variants, word-to-emoji lookup (W4).
