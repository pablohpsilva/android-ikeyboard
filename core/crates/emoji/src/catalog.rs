//! The bundled emoji catalog (BR-44), ported verbatim from the retired
//! Kotlin `EmojiData.categories` -- same categories, same order, same tab
//! glyphs, same emoji. Curated, offline, rendered through the shell's system
//! emoji font: this module ships only the code list, never image assets or a
//! network fetch.
//!
//! Emoji are `String`s, not `char`s: many are multi-codepoint (skin tones, ZWJ
//! sequences, regional-indicator flag pairs), so a `char` would split them.
//!
//! Split one function per category (rather than one big literal) to stay under
//! the fitness gate's 60-line function cap (`core/tools/fitness/check.py`). Each
//! is `#[rustfmt::skip]`: a ZWJ sequence among the literals (e.g. the flags' rainbow
//! flag) makes rustfmt fall back to one-emoji-per-line for the *whole* array, which
//! alone pushes `symbols`/`flags` back over the 60-line cap -- so these arrays keep
//! their hand-formatted, 10-per-line layout instead.

/// One category on the emoji page: a tab glyph plus its emoji, in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiCategory {
    pub tab_glyph: String,
    pub emojis: Vec<String>,
}

/// Build one category from its tab glyph and emoji list.
fn cat(tab_glyph: &str, emojis: &[&str]) -> EmojiCategory {
    EmojiCategory {
        tab_glyph: tab_glyph.to_owned(),
        emojis: emojis.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[rustfmt::skip]
fn smileys_and_emotion() -> EmojiCategory {
    cat("😀", &[
        "😀", "😃", "😄", "😁", "😆", "😅", "🤣", "😂", "🙂", "🙃",
        "😉", "😊", "😇", "🥰", "😍", "🤩", "😘", "😗", "😚", "😙",
        "😋", "😛", "😜", "🤪", "😝", "🤑", "🤗", "🤭", "🤫", "🤔",
        "🤐", "😐", "😑", "😶", "😏", "😒", "🙄", "😬", "😌", "😔",
        "😪", "😴", "😷", "🤒", "🤕", "🥵", "🥶", "😵", "🤯", "🤠",
        "🥳", "😎", "🤓", "🧐", "😕", "😟", "🙁", "😮", "😯", "😲",
        "😳", "🥺", "😦", "😧", "😨", "😰", "😥", "😢", "😭", "😱",
        "😖", "😣", "😞", "😓", "😩", "😫", "😤", "😡", "😠", "🤬",
    ])
}

#[rustfmt::skip]
fn people_and_body() -> EmojiCategory {
    cat("🧑", &[
        "👋", "🤚", "🖐️", "✋", "🖖", "👌", "🤏", "✌️", "🤞", "🤟",
        "🤘", "🤙", "👈", "👉", "👆", "👇", "☝️", "👍", "👎", "✊",
        "👊", "🤛", "🤜", "👏", "🙌", "👐", "🤲", "🙏", "✍️", "💪",
        "👀", "👁️", "👅", "👄", "🧠", "🦷", "👶", "🧒", "👦", "👧",
        "🧑", "👨", "👩", "🧔", "👱", "👴", "👵", "🙇", "💁", "🙅",
        "🙆", "🙋", "🤦", "🤷", "👮", "🕵️", "💂", "👷", "🤴", "👸",
        "👰", "🤵", "🎅", "🤶", "🦸", "🦹", "🧙", "🧚", "🧛", "🧜",
    ])
}

#[rustfmt::skip]
fn animals_and_nature() -> EmojiCategory {
    cat("🐻", &[
        "🐶", "🐱", "🐭", "🐹", "🐰", "🦊", "🐻", "🐼", "🐨", "🐯",
        "🦁", "🐮", "🐷", "🐸", "🐵", "🙈", "🙉", "🙊", "🐔", "🐧",
        "🐦", "🐤", "🦆", "🦅", "🦉", "🦇", "🐺", "🐗", "🐴", "🦄",
        "🐝", "🐛", "🦋", "🐌", "🐞", "🐜", "🦟", "🦗", "🕷️", "🦂",
        "🐢", "🐍", "🦎", "🐙", "🦑", "🦐", "🦀", "🐡", "🐠", "🐟",
        "🐬", "🐳", "🐋", "🦈", "🐊", "🐅", "🐆", "🦓", "🦍", "🐘",
        "🌵", "🎄", "🌲", "🌳", "🌴", "🌱", "🌿", "🍀", "🍁", "🌷",
        "🌹", "🌺", "🌸", "🌼", "🌻", "🌙", "⭐", "🌟", "🔥", "🌈",
    ])
}

#[rustfmt::skip]
fn food_and_drink() -> EmojiCategory {
    cat("🍔", &[
        "🍏", "🍎", "🍐", "🍊", "🍋", "🍌", "🍉", "🍇", "🍓", "🫐",
        "🍈", "🍒", "🍑", "🥭", "🍍", "🥥", "🥝", "🍅", "🍆", "🥑",
        "🥦", "🥬", "🥒", "🌶️", "🌽", "🥕", "🧄", "🧅", "🥔", "🍠",
        "🥐", "🍞", "🥖", "🥨", "🧀", "🥚", "🍳", "🥞", "🧇", "🥓",
        "🍔", "🍟", "🍕", "🌭", "🥪", "🌮", "🌯", "🥙", "🥗", "🍝",
        "🍜", "🍲", "🍣", "🍱", "🍛", "🍚", "🍙", "🍘", "🍥", "🥟",
        "🍦", "🍧", "🍨", "🍩", "🍪", "🎂", "🍰", "🧁", "🥧", "🍫",
        "🍬", "🍭", "🍮", "🍯", "☕", "🍵", "🥤", "🍺", "🍷", "🥂",
    ])
}

#[rustfmt::skip]
fn activities() -> EmojiCategory {
    cat("⚽", &[
        "⚽", "🏀", "🏈", "⚾", "🥎", "🎾", "🏐", "🏉", "🥏", "🎱",
        "🪀", "🏓", "🏸", "🏒", "🏑", "🥍", "🏏", "⛳", "🥅", "🏹",
        "🎣", "🤿", "🥊", "🥋", "🎽", "🛹", "🛼", "🛷", "⛸️", "🥌",
        "🎿", "⛷️", "🏂", "🏋️", "🤼", "🤸", "⛹️", "🤺", "🏇", "🧘",
        "🏄", "🏊", "🚴", "🚵", "🧗", "🏆", "🥇", "🥈", "🥉", "🏅",
        "🎖️", "🎗️", "🎫", "🎟️", "🎪", "🤹", "🎭", "🎨", "🎬", "🎤",
        "🎧", "🎼", "🎹", "🥁", "🎷", "🎺", "🎸", "🪕", "🎻", "🎲",
        "♟️", "🎯", "🎳", "🎮", "🎰", "🧩", "🎨", "🎠", "🎡", "🎢",
    ])
}

#[rustfmt::skip]
fn travel_and_places() -> EmojiCategory {
    cat("✈️", &[
        "🚗", "🚕", "🚙", "🚌", "🚎", "🏎️", "🚓", "🚑", "🚒", "🚐",
        "🚚", "🚛", "🚜", "🛴", "🚲", "🛵", "🏍️", "🚨", "🚔", "🚍",
        "🚝", "🚄", "🚅", "🚈", "🚂", "🚆", "🚇", "🚊", "🚉", "✈️",
        "🛫", "🛬", "🛩️", "💺", "🚁", "🚟", "🚠", "🚡", "🛰️", "🚀",
        "🛸", "🚢", "⛵", "🚤", "🛥️", "⛴️", "🗺️", "🗿", "🗽", "🗼",
        "🏰", "🏯", "🏟️", "🎡", "🎢", "🎠", "⛲", "⛱️", "🏖️", "🏝️",
        "🏔️", "⛰️", "🌋", "🏕️", "⛺", "🏠", "🏡", "🏢", "🏣", "🏥",
        "🌆", "🌃", "🌉", "🌁", "🏙️", "🌌", "🌠", "🎇", "🎆", "🌍",
    ])
}

#[rustfmt::skip]
fn objects() -> EmojiCategory {
    cat("💡", &[
        "⌚", "📱", "💻", "⌨️", "🖥️", "🖨️", "🖱️", "💽", "💾", "💿",
        "📷", "📸", "📹", "🎥", "📽️", "📺", "📻", "🎙️", "⏱️", "⏰",
        "🕰️", "⏳", "⌛", "📡", "🔋", "🔌", "💡", "🔦", "🕯️", "🧯",
        "🛢️", "💸", "💵", "💴", "💶", "💷", "💰", "💳", "🧾", "💎",
        "🔧", "🔨", "⚒️", "🛠️", "⛏️", "🔩", "⚙️", "🧰", "🧲", "🔫",
        "💣", "🔪", "🗡️", "🛡️", "🚬", "⚰️", "🔮", "📿", "💈", "🔭",
        "🔬", "💊", "💉", "🩹", "🌡️", "🧹", "🧺", "🧻", "🚽", "🚿",
        "🛁", "🧼", "🪒", "🧴", "🔑", "🗝️", "🚪", "🛋️", "🛏️", "🖼️",
    ])
}

#[rustfmt::skip]
fn symbols() -> EmojiCategory {
    cat("❤️", &[
        "❤️", "🧡", "💛", "💚", "💙", "💜", "🖤", "🤍", "🤎", "💔",
        "❣️", "💕", "💞", "💓", "💗", "💖", "💘", "💝", "💟", "❤️‍🔥",
        "💯", "💢", "💥", "💫", "💦", "💨", "🕳️", "💬", "💭", "💤",
        "✅", "❌", "❎", "➕", "➖", "➗", "✖️", "♾️", "❓", "❗",
        "‼️", "⁉️", "⚠️", "🚫", "🔞", "📵", "🚭", "❇️", "✳️", "❄️",
        "🔥", "⭐", "🌟", "✨", "⚡", "☀️", "🌤️", "⛅", "🌧️", "⛈️",
        "🔴", "🟠", "🟡", "🟢", "🔵", "🟣", "⚫", "⚪", "🟤", "🔶",
        "🔷", "🔸", "🔹", "🔺", "🔻", "💠", "🔘", "🔳", "🔲", "⬛",
    ])
}

#[rustfmt::skip]
fn flags() -> EmojiCategory {
    cat("🏳️", &[
        "🏁", "🚩", "🎌", "🏴", "🏳️", "🏳️‍🌈", "🏴‍☠️", "🇺🇸", "🇬🇧", "🇨🇦",
        "🇦🇺", "🇧🇷", "🇫🇷", "🇩🇪", "🇮🇹", "🇪🇸", "🇵🇹", "🇳🇱", "🇧🇪", "🇨🇭",
        "🇦🇹", "🇸🇪", "🇳🇴", "🇩🇰", "🇫🇮", "🇮🇪", "🇵🇱", "🇨🇿", "🇬🇷", "🇷🇺",
        "🇺🇦", "🇹🇷", "🇮🇳", "🇨🇳", "🇯🇵", "🇰🇷", "🇹🇭", "🇻🇳", "🇮🇩", "🇵🇭",
        "🇸🇬", "🇲🇾", "🇲🇽", "🇦🇷", "🇨🇱", "🇨🇴", "🇵🇪", "🇿🇦", "🇪🇬", "🇳🇬",
        "🇰🇪", "🇲🇦", "🇸🇦", "🇦🇪", "🇮🇱", "🇳🇿", "🇮🇸", "🇭🇺", "🇷🇴", "🇭🇷",
    ])
}

/// The bundled emoji catalog, in display order.
#[must_use]
pub fn categories() -> Vec<EmojiCategory> {
    vec![
        smileys_and_emotion(),
        people_and_body(),
        animals_and_nature(),
        food_and_drink(),
        activities(),
        travel_and_places(),
        objects(),
        symbols(),
        flags(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same categories, same order, same tab glyphs as the retired Kotlin
    /// `EmojiData.categories`.
    const EXPECTED_TAB_GLYPHS: [&str; 9] = ["😀", "🧑", "🐻", "🍔", "⚽", "✈️", "💡", "❤️", "🏳️"];

    #[test]
    fn categories_match_the_kotlin_source_shape() {
        let cats = categories();
        assert_eq!(cats.len(), EXPECTED_TAB_GLYPHS.len());
        let tabs: Vec<&str> = cats.iter().map(|c| c.tab_glyph.as_str()).collect();
        assert_eq!(tabs, EXPECTED_TAB_GLYPHS);
        for c in &cats {
            assert!(
                !c.emojis.is_empty(),
                "category {} has no emoji",
                c.tab_glyph
            );
        }
        // Total emoji count matches the retired Kotlin file exactly.
        let total: usize = cats.iter().map(|c| c.emojis.len()).sum();
        assert_eq!(total, 690);
    }

    #[test]
    fn categories_are_returned_in_a_fresh_owned_vec_each_call() {
        // Not cached/shared mutable state — two calls are independent.
        let a = categories();
        let mut b = categories();
        b[0].emojis.push("➕".to_owned());
        assert_ne!(a[0].emojis.len(), b[0].emojis.len());
    }
}
