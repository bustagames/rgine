use anyhow::{Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// An image that HUD texts show between their letters where they contain its
/// name between colons, as in `:coin:`. Lengths are in em, which is the size of
/// the text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextIcon {
    /// PNG with at most 256 pixels per side. A cooked game has it elsewhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// The width follows from the shape of the image.
    #[serde(default = "TextIcon::height")]
    pub height: f32,
    /// How far the bottom edge is above the line that the letters stand on.
    /// Negative values lower it. The default centres an icon with the default
    /// height on the capital letters.
    #[serde(default = "TextIcon::raise")]
    pub raise: f32,
    /// Space before the icon, in reading direction. It can be negative.
    #[serde(default)]
    pub before: f32,
    /// Space after the icon.
    #[serde(default)]
    pub after: f32,
    /// A character, such as an emoji, that this image replaces in texts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<char>,
    /// What a screen reader says. The default is the name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Keep the edges of pixel art sharp.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pixelated: bool,
}

/// The largest side of the image of a [`TextIcon`], in pixels.
pub const MAX_TEXT_ICON_SIZE: u32 = 256;

impl TextIcon {
    fn height() -> f32 {
        1.
    }

    fn raise() -> f32 {
        -0.14
    }

    pub(crate) fn validate_all(icons: &BTreeMap<String, Self>) -> Result<()> {
        let mut characters = BTreeSet::new();
        for (name, icon) in icons {
            let at = format!("game.toml: icons.{name}");
            ensure!(
                name.len() <= 64
                    && !name.is_empty()
                    && (name.bytes()).all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
                "{at}: a name has letters, digits, _ and -"
            );
            ensure!(
                icon.height > 0. && icon.height <= 8.,
                "{at}: height must be above 0 and at most 8"
            );
            ensure!(
                [icon.raise, icon.before, icon.after]
                    .iter()
                    .all(|length| (-8. ..=8.).contains(length)),
                "{at}: raise, before and after must be from -8 to 8"
            );
            if let Some(character) = icon.character {
                ensure!(
                    !character.is_ascii() && !character.is_control(),
                    "{at}: character must be a symbol such as an emoji"
                );
                ensure!(
                    characters.insert(character),
                    "{at}: another icon replaces {character} too"
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listed_characters;

    #[test]
    fn mistakes_in_icons_name_the_icon() {
        let check = |icons: &str| {
            TextIcon::validate_all(&toml::from_str(icons).unwrap())
                .map_err(|error| error.to_string())
        };
        assert_eq!(check("[coin]\npath = 'a.png'\ncharacter = '🪙'"), Ok(()));
        for (icons, problem) in [
            ("[coin]\nheight = 0", "height"),
            ("[coin]\nafter = 9", "after"),
            ("[coin]\ncharacter = 'c'", "character"),
            (
                "[coin]\ncharacter = '★'\n[gem]\ncharacter = '★'",
                "another icon",
            ),
            ("['a b']\npath = 'a.png'", "a name has"),
        ] {
            assert!(check(icons).unwrap_err().contains(problem), "{icons}");
        }
    }

    #[test]
    fn character_lists_have_text_and_ranges() {
        let list = |items: &[&str]| {
            let items: Vec<_> = items.iter().map(|item| (*item).to_owned()).collect();
            listed_characters(&items).map(|found| found.into_iter().collect::<String>())
        };
        assert_eq!(list(&["é1", "U+0E01-0E03", "U+20AC"]).unwrap(), "1éกขฃ€");
        // Surrogates are not characters, and a plus alone is text.
        assert_eq!(list(&["U+D7FF-D800", "U+"]).unwrap(), "+U\u{d7ff}");
        for wrong in ["U+0E03-0E01", "U+zz", "U+0000-10FFFF"] {
            assert!(list(&[wrong]).is_err(), "{wrong}");
        }
    }
}
