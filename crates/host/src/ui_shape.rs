//! Fonts and shaping of native HUD text: which font draws a character, how
//! letters join, and the order of text that runs from right to left.
use crate::{
    font_pack::{FontPack, ProjectFonts},
    sdf::Field,
    text_icons::IconAtlas,
};
use anyhow::{Context, Result, ensure};
use fontdue::{Font, FontSettings};
use rgine_runtime::Project;
use rustybuzz::{Direction, Feature, UnicodeBuffer, ttf_parser::Tag};
use std::{
    borrow::Cow,
    cell::OnceCell,
    ops::Range,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU32, Ordering},
    },
};

const SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSymbols-Subset.ttf");

/// One font file.
pub struct Typeface {
    /// Unique in this process, for glyph caches.
    pub id: u32,
    pub outlines: Font,
    bytes: Cow<'static, [u8]>,
}

impl Typeface {
    pub fn new(bytes: impl Into<Cow<'static, [u8]>>) -> Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let bytes = bytes.into();
        let outlines = Font::from_bytes(&*bytes, FontSettings::default())
            .map_err(|error| anyhow::anyhow!("invalid font: {error}"))?;
        ensure!(
            rustybuzz::Face::from_slice(&bytes, 0).is_some(),
            "invalid font tables"
        );
        Ok(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            outlines,
            bytes,
        })
    }

    fn has(&self, character: char) -> bool {
        self.outlines.lookup_glyph_index(character) != 0
    }
}

/// The fonts of a HUD. Each character uses the first one that has it.
#[derive(Clone)]
pub struct FontSet {
    faces: Vec<Arc<Typeface>>,
    /// Packs with ready fields, and the position of their first own font.
    packs: Vec<(Arc<FontPack>, u8)>,
    pub icons: Option<Arc<IconAtlas>>,
}

/// The fonts in every native player are the first ones of each set.
pub const BUNDLED_FACES: u8 = 2;

impl std::fmt::Debug for FontSet {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids = self.faces.iter().map(|face| face.id);
        formatter.debug_list().entries(ids).finish()
    }
}

impl PartialEq for FontSet {
    fn eq(&self, other: &Self) -> bool {
        let faces = self.faces.iter().map(|face| face.id);
        let packs = self.packs.iter().map(|(pack, _)| Arc::as_ptr(pack));
        let icons = |fonts: &Self| fonts.icons.as_ref().map(Arc::as_ptr);
        icons(self) == icons(other)
            && faces.eq(other.faces.iter().map(|face| face.id))
            && packs.eq(other.packs.iter().map(|(pack, _)| Arc::as_ptr(pack)))
    }
}

impl FontSet {
    /// The two fonts that every native player contains.
    pub fn bundled() -> Result<Arc<Self>> {
        static FONTS: OnceLock<Result<Arc<FontSet>, String>> = OnceLock::new();
        let fonts = FONTS.get_or_init(|| {
            let load = |bytes: &'static [u8]| Typeface::new(bytes).map(Arc::new);
            let fonts = [crate::ui_font::BUNDLED, SYMBOLS].map(load);
            let fonts: Result<Vec<_>> = fonts.into_iter().collect();
            fonts
                .map(|faces| {
                    Arc::new(Self {
                        faces,
                        packs: Vec::new(),
                        icons: None,
                    })
                })
                .map_err(|error| format!("invalid bundled HUD font: {error:#}"))
        });
        fonts.clone().map_err(anyhow::Error::msg)
    }

    /// The bundled fonts and those of the packs, which are searched in order.
    pub fn with_packs(
        packs: Vec<Arc<FontPack>>,
        icons: Option<Arc<IconAtlas>>,
    ) -> Result<Arc<Self>> {
        let mut fonts = Self::clone(&*Self::bundled()?);
        fonts.icons = icons;
        for pack in packs {
            let first = u8::try_from(fonts.faces.len()).context("too many fonts")?;
            fonts.faces.extend(pack.faces.iter().cloned());
            fonts.packs.push((pack, first));
        }
        Ok(Arc::new(fonts))
    }

    /// The fonts for all texts of a project in one language.
    pub fn of_project(project: &Project, locale: &str) -> Result<Arc<Self>> {
        ProjectFonts::open(project)?.select(project, locale, true)
    }

    /// The distance field of a glyph. The packs have those that the project's
    /// texts need. A text with other characters gets its fields here.
    pub fn field(&self, face: u8, glyph: u16) -> Field {
        let ready = self.packs.iter().find_map(|(pack, first)| {
            let own = if face < BUNDLED_FACES {
                face
            } else {
                face.checked_sub(*first)? + BUNDLED_FACES
            };
            pack.field(own, glyph)
        });
        ready.unwrap_or_else(|| Field::new(&self.face(face).outlines, glyph))
    }

    pub fn face(&self, index: u8) -> &Typeface {
        &self.faces[usize::from(index)]
    }

    /// Whether some font or icon has the character.
    pub fn shows(&self, character: char) -> bool {
        let icons = self.icons.as_ref();
        self.has(character) || icons.is_some_and(|icons| icons.has(character))
    }

    pub fn has(&self, character: char) -> bool {
        self.faces.iter().any(|face| face.has(character))
    }

    fn pick(&self, character: char, current: Option<u8>) -> u8 {
        // Marks and joiners belong to the letter before them.
        if let Some(current) = current
            && is_mark(character)
            && (self.face(current).has(character) || !self.has(character))
        {
            return current;
        }
        self.faces
            .iter()
            .position(|face| face.has(character))
            .unwrap_or(0) as u8
    }
}

fn is_mark(character: char) -> bool {
    crate::ui_font::needs_shaping(character)
        || matches!(character, '\u{591}'..='\u{5c7}' | '\u{610}'..='\u{61a}'
            | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6ed}'
            | '\u{3099}'..='\u{309a}' | '\u{fe00}'..='\u{fe0f}')
}

/// A glyph with its pen position. Positions grow to the right in any script.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub face: u8,
    pub index: u16,
    pub at: [f32; 2],
}

/// Shapes the texts of one layout.
pub struct Shaper<'a> {
    pub fonts: &'a Arc<FontSet>,
    faces: Vec<OnceCell<rustybuzz::Face<'a>>>,
}

impl<'a> Shaper<'a> {
    pub fn new(fonts: &'a Arc<FontSet>) -> Self {
        Self {
            fonts,
            faces: fonts.faces.iter().map(|_| OnceCell::new()).collect(),
        }
    }

    /// Parts of a word that one font draws.
    pub fn split(&self, word: &str) -> Vec<(Range<usize>, u8)> {
        let mut parts: Vec<(Range<usize>, u8)> = Vec::new();
        for (at, character) in word.char_indices() {
            let end = at + character.len_utf8();
            let face = self
                .fonts
                .pick(character, parts.last().map(|(_, face)| *face));
            match parts.last_mut() {
                Some((range, last)) if *last == face => range.end = end,
                _ => parts.push((at..end, face)),
            }
        }
        parts
    }

    /// Glyphs and width of a text in one font and direction.
    pub fn shape(
        &self,
        text: &str,
        face: u8,
        rtl: bool,
        size: f32,
        spacing: f32,
    ) -> (Vec<Glyph>, f32) {
        let font = self.faces[usize::from(face)].get_or_init(|| {
            rustybuzz::Face::from_slice(&self.fonts.face(face).bytes, 0)
                .expect("the font was read before")
        });
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        buffer.set_direction(if rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        // Joined letters cannot move apart. Others that do no longer merge.
        let spacing = if joins(text) { 0. } else { spacing };
        let apart = [b"liga", b"clig"].map(|tag| Feature::new(Tag::from_bytes(tag), 0, ..));
        let features = if spacing == 0. { &[][..] } else { &apart[..] };
        let shaped = rustybuzz::shape(font, features, buffer);
        let scale = size / font.units_per_em() as f32;
        let (infos, positions) = (shaped.glyph_infos(), shaped.glyph_positions());
        let mut pen = 0.;
        let mut glyphs = Vec::with_capacity(infos.len());
        for (at, (info, position)) in infos.iter().zip(positions).enumerate() {
            glyphs.push(Glyph {
                face,
                index: info.glyph_id as u16,
                at: [
                    pen + position.x_offset as f32 * scale,
                    -position.y_offset as f32 * scale,
                ],
            });
            pen += position.x_advance as f32 * scale;
            // A letter and its marks share one cluster.
            if infos
                .get(at + 1)
                .is_none_or(|next| next.cluster != info.cluster)
            {
                pen += spacing;
            }
        }
        (glyphs, pen)
    }
}

/// Whether a text is in a script that joins its letters, as in handwriting.
/// Browsers ignore the letter spacing of such a text.
fn joins(text: &str) -> bool {
    text.chars().any(|character| {
        matches!(character, '\u{600}'..='\u{8ff}' | '\u{1800}'..='\u{18af}'
            | '\u{a840}'..='\u{a877}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}')
    })
}

/// Characters that can change the order of the text around them.
pub fn has_rtl(text: &str) -> bool {
    text.chars().any(|character| {
        matches!(character, '\u{590}'..='\u{8ff}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
            | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "embedded-fonts")]
    fn project(message: &str) -> Project {
        project_with(message, "<button>Play</button>")
    }

    #[cfg(feature = "embedded-fonts")]
    fn project_with(message: &str, page: &str) -> Project {
        let manifest = format!(
            "version = 1\nname = 'Text'\ndescription = 'Text'\nentry = 'room'\nactions = []\n\
             [assets.ui-room]\npath = 'hud.html'\n\
             [localization]\ndefault = 'ar'\nfallback = 'ar'\n\
             [localization.locales.ar]\ndirection = 'rtl'\n\
             [localization.locales.ar.messages]\ntitle = \"{message}\"\n\
             [scenes]\nroom = 'room.json'"
        );
        Project::read(|path| {
            Ok(match path {
                "game.toml" => manifest.clone().into_bytes(),
                "room.json" => br#"{"version":1,"id":"room","static_scene":true}"#.to_vec(),
                "hud.html" => page.as_bytes().to_vec(),
                _ => unreachable!("unexpected project file"),
            })
        })
        .unwrap()
    }

    #[test]
    fn letters_can_carry_marks_and_move_apart() {
        let fonts = FontSet::bundled().unwrap();
        let shaper = Shaper::new(&fonts);
        let shape = |text, spacing| shaper.shape(text, 0, false, 20., spacing);
        let (plain, width) = shape("ab", 0.);
        let (spaced, wide) = shape("ab", 3.);
        assert_eq!((plain.len(), spaced.len()), (2, 2));
        assert!((wide - width - 6.).abs() < 0.01);
        // A letter with an accent of its own is as wide as the letter.
        assert_eq!(shape("e\u{301}", 3.).1, shape("e", 3.).1);
        assert_eq!(shaper.split("a→b"), [(0..1, 0), (1..4, 1), (4..5, 0)]);
        assert!(fonts.has('→') && !fonts.has('あ') && !fonts.has('م'));
    }

    #[test]
    #[cfg(feature = "embedded-fonts")]
    fn arabic_letters_join_from_right_to_left() {
        let fonts = FontSet::of_project(&project("مرحبا"), "ar").unwrap();
        let shaper = Shaper::new(&fonts);
        assert_eq!(shaper.split("بب"), [(0..4, 2)]);
        let shape = |text, spacing| shaper.shape(text, 2, true, 20., spacing);
        let (alone, _) = shape("ب", 0.);
        let (pair, width) = shape("ببب", 0.);
        let forms: std::collections::BTreeSet<_> = pair.iter().map(|glyph| glyph.index).collect();
        // Joined letters differ from each other and from a lone one.
        assert!(forms.len() >= 3);
        assert!(alone.iter().any(|glyph| !forms.contains(&glyph.index)));
        assert_eq!(shape("ببب", 5.).1, width);
    }

    #[test]
    #[cfg(feature = "embedded-fonts")]
    fn packages_get_only_the_characters_of_the_project() {
        let packs = |message| {
            let project = project(message);
            let mut packs = crate::fonts::packs(&project, &project.sources, true).unwrap();
            let mut read = |name| FontPack::read(packs.remove(name)?).ok();
            (read("shared").unwrap(), read("locale-ar"), packs.len())
        };
        let (shared, locale, others) = packs("Olá, мир →");
        assert!(shared.faces.is_empty() && locale.unwrap().faces.is_empty() && others == 0);
        let bundled = FontSet::bundled().unwrap();
        let glyph = |character| bundled.face(0).outlines.lookup_glyph_index(character);
        // The shared pack always has what numbers need.
        assert!(shared.field(0, glyph('7')).is_some());
        assert!(shared.field(0, glyph('м')).is_none());

        let (_, locale, _) = packs("ポケット \\u3042");
        let face = locale.unwrap().faces.remove(0);
        assert!("ポケットあ".chars().all(|character| face.has(character)));
        assert!(!face.has('い') && !face.has('A') && face.bytes.len() < 10_000);
        let whole =
            Typeface::new(include_bytes!("../../../assets/fonts/NotoSansJP-Regular.otf") as &[u8]);
        let outline = |face: &Typeface| face.outlines.rasterize('ポ', 40.).1;
        assert!(outline(&face) == outline(&whole.unwrap()));
        assert_eq!(packs("ポ مرحبا").1.unwrap().faces.len(), 2);
    }

    #[test]
    #[cfg(feature = "embedded-fonts")]
    fn a_small_arabic_font_joins_letters_as_the_whole_one() {
        let text = "مرحبا بالعالم لا إله الإعدادات الموسيقى، مُؤَثِّرات ﷺ";
        let small = FontSet::of_project(&project(text), "ar").unwrap();
        assert!(small.face(2).bytes.len() < 40_000);
        let whole = include_bytes!("../../../assets/fonts/NotoSansArabic-Regular.ttf") as &[u8];
        let mut fonts = FontSet::clone(&small);
        fonts.faces[2] = Arc::new(Typeface::new(whole).unwrap());
        let fonts = Arc::new(fonts);
        // Other words of the same letters join too.
        for word in text.split(' ').chain(["ملعب", "بحر", "سلام"]) {
            let shape = |fonts| Shaper::new(fonts).shape(word, 2, true, 20., 0.);
            assert_eq!(shape(&small), shape(&fonts), "{word}");
            for glyph in shape(&small).0 {
                let draw =
                    |fonts: &FontSet| fonts.face(2).outlines.rasterize_indexed(glyph.index, 40.).1;
                assert!(draw(&small) == draw(&fonts), "{word}");
            }
        }
    }

    #[test]
    #[cfg(feature = "embedded-fonts")]
    fn one_font_draws_the_name_of_a_language() {
        // The language's own texts lack most letters of its name.
        let project = project_with("مرحبا", "<button data-locale='ar'>العربية</button>");
        let mut packs = ProjectFonts::open(&project).unwrap();
        for locale in ["ar", "other"] {
            let fonts = packs.select(&project, locale, true).unwrap();
            assert_eq!(Shaper::new(&fonts).split("العربية").len(), 1, "{locale}");
        }
        let fonts = packs.select(&project, "other", false).unwrap();
        assert!(!fonts.has('ع') && packs.loaded_bytes() == 0);
    }

    #[test]
    #[cfg(feature = "embedded-fonts")]
    fn a_pack_keeps_the_fields_of_its_glyphs() {
        let project = project("مرحبا");
        let packs = crate::fonts::packs(&project, &project.sources, true).unwrap();
        let pack = Arc::new(FontPack::read(packs["locale-ar"].clone()).unwrap());
        let fonts = FontSet::with_packs(vec![pack.clone()], None).unwrap();
        for glyph in Shaper::new(&fonts).shape("مرحبا", 2, true, 20., 0.).0 {
            let ready = pack.field(2, glyph.index).unwrap();
            let fresh = Field::new(&fonts.face(2).outlines, glyph.index);
            assert_eq!((ready.size, ready.offset), (fresh.size, fresh.offset));
            let near = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 1;
            assert!(ready.values.iter().zip(&fresh.values).all(near));
        }
    }
}
