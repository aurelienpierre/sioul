// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Emoji taken out of a line of text: the mail rows' subjects and senders'
//! names when Settings ▸ Display ▸ « Remove emoji from the rows » is on
//! (`config::Rows::no_emoji`, docs/looks.md). The message itself and its card
//! keep them.
//!
//! The text is read by grapheme (what shows as one character): one drawn as
//! an emoji goes, whole. That is a character of `Emoji_Presentation` (😀, a
//! watch), a character asked to show as an emoji (U+FE0F after it: a heart,
//! a copyright sign), a keycap (a digit or # in a box), a pair of regional
//! indicators (a flag), an emoji with a skin tone or a tag sequence (a
//! region's flag), and every sequence joined by U+200D (👩‍💻), which
//! segmentation keeps as one grapheme. A character that
//! is an emoji only in text presentation (©, ™, a digit, #) stays: it is text.

use unicode_properties::emoji::{EmojiStatus, UnicodeEmoji};
use unicode_segmentation::UnicodeSegmentation;

/// Whether this grapheme is drawn as an emoji.
fn is_emoji(grapheme: &str) -> bool {
    grapheme.chars().any(|c| {
        matches!(c, '\u{FE0F}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}')
            || matches!(
                c.emoji_status(),
                EmojiStatus::EmojiPresentation | EmojiStatus::EmojiPresentationAndModifierBase | EmojiStatus::EmojiPresentationAndEmojiComponent | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent
            )
    })
}

/// `text` without its emoji, the spaces they leave behind made one and the
/// ends trimmed; `text` as it is when it holds none.
pub fn strip(text: &str) -> String {
    if !text.graphemes(true).any(is_emoji) {
        return text.to_string();
    }
    let kept: String = text.graphemes(true).filter(|g| !is_emoji(g)).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::strip;

    #[test]
    fn emoji_of_every_kind_leave_the_text() {
        // A plain emoji, one asked by U+FE0F, a skin tone, a sequence joined by U+200D.
        assert_eq!(strip("🎉 Big sale 🎉"), "Big sale");
        assert_eq!(strip("I \u{2764}\u{FE0F} you"), "I you");
        assert_eq!(strip("Thanks 👍🏽!"), "Thanks !");
        assert_eq!(strip("👩‍💻 Dev news"), "Dev news");
        assert_eq!(strip("Family 👨‍👩‍👧‍👦 day"), "Family day");
        // A flag, a region's flag (tags), a keycap.
        assert_eq!(strip("Trip 🇫🇷 to Lyon"), "Trip to Lyon");
        assert_eq!(strip("🏴\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F} Scotland"), "Scotland");
        assert_eq!(strip("Step 1️⃣ done"), "Step done");
        // Emoji alone: nothing left.
        assert_eq!(strip("🔥🔥"), "");
    }

    #[test]
    fn text_without_emoji_is_untouched() {
        for text in ["Invoice #12 for 3 * 4 items", "© 2026 Example™", "  two  spaces kept  ", "Café \u{2192} \u{2713} done", "Réunion à 9 h", "日本語のテキスト", ""] {
            assert_eq!(strip(text), text);
        }
        // Text-presentation characters beside an emoji stay.
        assert_eq!(strip("Order #12 \u{2705} © Shop"), "Order #12 © Shop");
    }
}
