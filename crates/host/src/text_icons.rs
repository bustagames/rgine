//! The images between the letters of HUD texts, in one texture.
use crate::ui_layout::HudRect;
use anyhow::{Context, Result, ensure};
use rgine_runtime::{Image, Project, TextIcon};
use std::sync::Arc;

/// Every icon of a project.
#[derive(Debug, PartialEq)]
pub struct IconAtlas {
    pub icons: Vec<PlacedIcon>,
    pub size: [u32; 2],
    /// Premultiplied, so that the edges of an icon stay clean.
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedIcon {
    pub name: String,
    /// Position and size in the texture.
    pub area: [u32; 4],
    pub look: TextIcon,
}

const MAGIC: &[u8; 4] = b"RGIC";
/// The width of a texture with many icons.
const WIDTH: u32 = 1024;

impl IconAtlas {
    /// `None` when the project has no icons.
    pub fn new(project: &Project) -> Result<Option<Self>> {
        let mut images = Vec::new();
        for (name, icon) in &project.manifest.icons {
            let source = project.sources.get(&icon.path);
            let source = source.with_context(|| format!("icons.{name} needs a path"))?;
            let image = Image::decode(source).with_context(|| icon.path.clone())?;
            images.push((name, icon, image));
        }
        if images.is_empty() {
            return Ok(None);
        }
        // Rows of similar height.
        images.sort_by_key(|(_, _, image)| std::cmp::Reverse(image.height));
        let total: u32 = images.iter().map(|(_, _, image)| image.width).sum();
        let width = total.min(WIDTH);
        let (mut icons, mut rgba) = (Vec::new(), Vec::new());
        let (mut x, mut y, mut row) = (0, 0, 0);
        for (name, icon, image) in images {
            if x + image.width > width {
                (x, y, row) = (0, y + row, 0);
            }
            row = row.max(image.height);
            rgba.resize(((y + row) * width * 4) as usize, 0);
            for (line, pixels) in image.rgba.chunks((image.width * 4) as usize).enumerate() {
                let start = ((y + line as u32) * width + x) as usize * 4;
                for (to, from) in (rgba[start..].chunks_mut(4)).zip(pixels.chunks(4)) {
                    let alpha = u32::from(from[3]);
                    for (to, from) in to.iter_mut().zip(from) {
                        *to = ((u32::from(*from) * alpha + 127) / 255) as u8;
                    }
                    to[3] = from[3];
                }
            }
            icons.push(PlacedIcon {
                name: name.clone(),
                area: [x, y, image.width, image.height],
                look: TextIcon {
                    path: String::new(),
                    ..icon.clone()
                },
            });
            x += image.width;
        }
        let height = y + row;
        ensure!(height <= 4096, "the icons need a texture above 4096 pixels");
        Ok(Some(Self {
            icons,
            size: [width, height],
            rgba,
        }))
    }

    pub fn write(&self) -> Result<Vec<u8>> {
        let icons: Vec<_> = (self.icons.iter())
            .map(|icon| (&icon.name, icon.area, &icon.look))
            .collect();
        let icons = serde_json::to_vec(&icons)?;
        let mut output = MAGIC.to_vec();
        for number in [icons.len() as u32, self.size[0], self.size[1]] {
            output.extend(number.to_le_bytes());
        }
        output.extend(icons);
        output.extend(&self.rgba);
        Ok(output)
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let (head, rest) = bytes.split_at_checked(16).context("incomplete icons")?;
        ensure!(head[..4] == *MAGIC, "invalid icons");
        let number = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
        let size = [number(8), number(12)];
        let (icons, rgba) = (rest.split_at_checked(number(4) as usize)).context("invalid icons")?;
        let icons: Vec<(String, [u32; 4], TextIcon)> = serde_json::from_slice(icons)?;
        let icons = icons
            .into_iter()
            .map(|(name, area, look)| PlacedIcon { name, area, look });
        ensure!(
            size.iter().all(|axis| *axis <= 4096) && rgba.len() == (size[0] * size[1] * 4) as usize,
            "invalid icon texture"
        );
        Ok(Self {
            icons: icons.collect(),
            size,
            rgba: rgba.to_vec(),
        })
    }

    pub fn has(&self, character: char) -> bool {
        let own = |icon: &PlacedIcon| icon.look.character == Some(character);
        self.icons.iter().any(own)
    }

    /// The icon that a text starts with, and the length of its name there.
    fn starts(&self, text: &str) -> Option<(usize, usize)> {
        let find = |own: &dyn Fn(&PlacedIcon) -> bool| self.icons.iter().position(own);
        let first = text.chars().next()?;
        if first == ':' {
            let name = &text[1..][..text[1..].find(':')?];
            return Some((find(&|icon| icon.name == name)?, name.len() + 2));
        }
        let icon = find(&|icon| icon.look.character == Some(first))?;
        // The selector that asks for a coloured emoji.
        let length = first.len_utf8();
        let selector = text[length..].starts_with('\u{fe0f}');
        Some((icon, length + if selector { 3 } else { 0 }))
    }

    /// Cut a text at its icons.
    pub fn split<'a>(&self, text: &'a str) -> Vec<Part<'a>> {
        let (mut parts, mut start, mut at) = (Vec::new(), 0, 0);
        while let Some(character) = text[at..].chars().next() {
            if (character == ':' || !character.is_ascii())
                && let Some((icon, length)) = self.starts(&text[at..])
            {
                if at > start {
                    parts.push(Part::Text(&text[start..at]));
                }
                parts.push(Part::Icon(icon));
                at += length;
                start = at;
            } else {
                at += character.len_utf8();
            }
        }
        if start < text.len() {
            parts.push(Part::Text(&text[start..]));
        }
        parts
    }
}

#[derive(Debug, PartialEq)]
pub enum Part<'a> {
    Text(&'a str),
    /// The position in [`IconAtlas::icons`].
    Icon(usize),
}

impl PlacedIcon {
    /// Width of the image for a text size.
    pub fn width(&self, size: f32) -> f32 {
        self.look.height * size * self.area[2] as f32 / self.area[3] as f32
    }

    /// The room that it takes above and below the baseline.
    pub fn extents(&self, size: f32) -> [f32; 2] {
        [
            (self.look.raise + self.look.height) * size,
            -self.look.raise * size,
        ]
    }
}

/// An icon on the screen.
#[derive(Clone, Debug)]
pub struct IconShape {
    pub rect: HudRect,
    pub atlas: Arc<IconAtlas>,
    pub icon: usize,
}

impl PartialEq for IconShape {
    fn eq(&self, other: &Self) -> bool {
        self.rect == other.rect && self.icon == other.icon && Arc::ptr_eq(&self.atlas, &other.atlas)
    }
}

#[cfg(all(test, feature = "embedded-fonts"))]
mod tests {
    use super::*;
    use crate::{ui_flow::Shape, ui_html::HudDocument, ui_shape::FontSet};
    use rgine_runtime::Viewport;

    /// A PNG of one colour, without compression.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, width, height);
        encoder.set_color(png::ColorType::Rgba);
        let pixels = [200, 100, 0, 128].repeat((width * height) as usize);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&pixels).unwrap();
        drop(writer);
        data
    }

    fn project() -> Project {
        let manifest = "version = 1\nname = 'Text'\ndescription = 'Text'\nentry = 'room'\nactions = []\n\
             [assets.ui-room]\npath = 'hud.html'\n[scenes]\nroom = 'room.json'\n\
             [icons.coin]\npath = 'coin.png'\nbefore = 0.1\nafter = 0.4\ncharacter = '🪙'\n\
             [icons.bar]\npath = 'bar.png'\nheight = 2\nraise = -0.5";
        Project::read(|path| {
            Ok(match path {
                "game.toml" => manifest.as_bytes().to_vec(),
                "room.json" => br#"{"version":1,"id":"room","static_scene":true}"#.to_vec(),
                "hud.html" => b"<output></output>".to_vec(),
                "coin.png" => png(16, 16),
                "bar.png" => png(8, 32),
                _ => unreachable!("unexpected project file"),
            })
        })
        .unwrap()
    }

    #[test]
    fn texts_split_at_known_names_and_characters() {
        let atlas = IconAtlas::new(&project()).unwrap().unwrap();
        let atlas = IconAtlas::read(&atlas.write().unwrap()).unwrap();
        let at = |name: &str| {
            atlas
                .icons
                .iter()
                .position(|icon| icon.name == name)
                .unwrap()
        };
        let (coin, bar) = (Part::Icon(at("coin")), Part::Icon(at("bar")));
        assert_eq!(
            atlas.split("5:coin: 🪙\u{fe0f}x:bar:"),
            [
                Part::Text("5"),
                Part::Icon(at("coin")),
                Part::Text(" "),
                coin,
                Part::Text("x"),
                bar
            ]
        );
        for text in ["Time 10:20:30", ":gem:", "a : b", ":", "é:"] {
            assert_eq!(atlas.split(text), [Part::Text(text)]);
        }
        // Half transparent pixels are darker by as much.
        assert_eq!(atlas.rgba[..4], [100, 50, 0, 128]);
    }

    #[test]
    fn icons_take_their_own_place_between_letters() {
        let project = project();
        let fonts = FontSet::of_project(&project, "").unwrap();
        let viewport = Viewport {
            width: 400,
            height: 200,
            insets: [0; 4],
        };
        let icons = |text: &str, style: &str| -> Vec<HudRect> {
            let page = format!(
                "<style>output{{position:absolute;left:0;top:0;font-size:20px;\
                 text-transform:uppercase;{style}}}</style><output>{text}</output>"
            );
            let hud = HudDocument::parse(page.as_bytes(), &[]).unwrap();
            let layout = hud.with_fonts(fonts.clone()).layout(viewport).unwrap();
            let icon = |paint: &crate::ui_flow::Paint| match &paint.shape {
                Shape::Icon(icon) => Some(icon.rect),
                _ => None,
            };
            layout.paint.iter().filter_map(icon).collect()
        };
        let [coin] = icons(":coin:", "")[..] else {
            panic!("one icon was expected");
        };
        assert_eq!([coin.x, coin.width, coin.height], [2., 20., 20.]);
        let pair = icons(":coin::coin:", "");
        assert_eq!(pair[1].x - pair[0].x, 30.);
        // A tall icon makes its line taller, and the width follows the image.
        let bar = icons(":coin::bar:", "");
        assert_eq!([bar[1].width, bar[1].height], [10., 40.]);
        assert!(bar[0].y > coin.y + 5.);
        // An icon stays with its number when the line wraps.
        let wrapped = icons("many words 25:coin:", "width:100px");
        assert!(wrapped[0].y > coin.y + 20. && wrapped[0].x > 20.);
    }
}
