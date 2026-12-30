//! Makes the font packs of a project from the characters in its texts.
use crate::{
    font_pack::{Contents, FontPack, ICONS, NAMES, SHARED, locale_pack},
    sdf::Field,
    text_icons::IconAtlas,
    ui_css::decode_entities,
    ui_shape::{FontSet, Shaper, has_rtl},
};
use anyhow::{Context, Result};
use rgine_runtime::{Project, Sources, listed_characters};
use rustybuzz::ttf_parser::{
    Face, GlyphId, LazyArray16,
    gsub::{SingleSubstitution, SubstitutionSubtable},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use subsetter::GlyphRemapper;

const ENGINE: [(&str, &[u8]); 3] = [
    (
        "NotoSansArabic-Regular.ttf",
        include_bytes!("../../../assets/fonts/NotoSansArabic-Regular.ttf"),
    ),
    (
        "NotoSansJP-Regular.otf",
        include_bytes!("../../../assets/fonts/NotoSansJP-Regular.otf"),
    ),
    (
        "NotoSansSC-Regular.otf",
        include_bytes!("../../../assets/fonts/NotoSansSC-Regular.otf"),
    ),
];

/// The texts of one pack.
#[derive(Default)]
struct Texts {
    characters: BTreeSet<char>,
    /// Words whose letters join, which need the glyphs of joined letters.
    words: BTreeSet<String>,
}

impl Texts {
    fn add(&mut self, text: &str) {
        self.characters.extend(text.chars());
        let words = text.split(|c: char| c.is_whitespace() || c.is_ascii());
        let joined = words.filter(|word| word.chars().any(joins));
        self.words.extend(joined.map(str::to_owned));
    }
}

/// The font packs for the texts in `sources`, by name. `bake` adds the distance
/// fields of the glyphs. See [`crate::font_pack`].
pub fn packs(
    project: &Project,
    sources: &Sources,
    bake: bool,
) -> Result<BTreeMap<String, Arc<[u8]>>> {
    let manifest = &project.manifest;
    if !manifest.assets.keys().any(|id| id.starts_with("ui-")) {
        return Ok(BTreeMap::new());
    }
    let bundled = FontSet::bundled()?;
    let mut texts = texts(project, sources)?;
    // Letters that several languages use are stored once.
    let mut uses = BTreeMap::<char, u32>::new();
    for (name, texts) in &texts {
        if name != SHARED {
            for character in texts.characters.iter().filter(|c| bundled.has(**c)) {
                *uses.entry(*character).or_default() += 1;
            }
        }
    }
    let shared = &mut texts.get_mut(SHARED).unwrap().characters;
    shared.extend(
        uses.iter()
            .filter(|(_, count)| **count > 1)
            .map(|(c, _)| *c),
    );
    // The letters of a joined word need one font, so a pack that has some of them
    // also has those of the texts that can show together with its own.
    let joined = |name: &str| -> Vec<char> {
        let characters = texts[name].characters.iter().copied();
        characters.filter(|character| joins(*character)).collect()
    };
    let (names, always) = (joined(NAMES), joined(SHARED));
    for (name, texts) in &mut texts {
        if name != NAMES && texts.characters.iter().copied().any(joins) {
            texts.characters.extend(names.iter().chain(&always));
        }
    }
    let shared = &texts[SHARED].characters;
    let common: BTreeSet<char> = shared.iter().copied().filter(|c| bundled.has(*c)).collect();

    let mut found = Vec::new();
    for (name, mut texts) in texts {
        let default = manifest.localization.as_ref().map(|l| l.default.as_str());
        let tag = name.strip_prefix("locale-").or(default).unwrap_or_default();
        let fonts = choose(project, tag, &texts.characters)?;
        let mut contents = Contents {
            fonts,
            fields: Vec::new(),
        };
        if bake {
            if name != SHARED {
                texts
                    .characters
                    .retain(|character| !common.contains(character));
            }
            contents.fields = fields(&contents.fonts, &texts)?;
        }
        if !contents.is_empty() {
            found.push((name, contents.write().into()));
        }
    }
    if let Some(icons) = IconAtlas::new(project)? {
        found.push((ICONS.to_owned(), icons.write()?.into()));
    }
    Ok(found.into_iter().collect())
}

/// The texts of each pack, by its name.
fn texts(project: &Project, sources: &Sources) -> Result<BTreeMap<String, Texts>> {
    let (mut shared, mut names) = (Texts::default(), Texts::default());
    // Numbers and other values reach the screen without being in any text.
    shared.characters.extend(' '..='~');
    for (path, bytes) in sources {
        let Ok(text) = std::str::from_utf8(bytes) else {
            continue;
        };
        if path == "game.toml" {
            let mut settings = project.manifest.clone();
            settings.localization = None;
            shared.add(&serde_json::to_string(&settings)?);
        } else if path.ends_with(".html") {
            let (page, buttons) = split_names(text);
            shared.add(&decode_entities(&page));
            names.add(&decode_entities(&buttons));
        } else if path.ends_with(".toml") || path.ends_with(".json") {
            shared.add(text);
            shared.add(&escapes(text).collect::<String>());
        }
    }
    let mut found = BTreeMap::new();
    if let Some(localization) = &project.manifest.localization {
        let listed = listed_characters(&localization.characters)?;
        shared.characters.extend(listed);
        let fallback = &localization.locales[&localization.fallback].messages;
        for (tag, locale) in &localization.locales {
            let mut texts = Texts::default();
            let missing = fallback
                .iter()
                .filter(|(key, _)| !locale.messages.contains_key(*key));
            for (_, message) in locale.messages.iter().chain(missing) {
                texts.add(message);
            }
            texts
                .characters
                .extend(listed_characters(&locale.characters)?);
            found.insert(locale_pack(tag), texts);
        }
    }
    found.insert(NAMES.to_owned(), names);
    found.insert(SHARED.to_owned(), shared);
    for texts in found.values_mut() {
        texts.characters.retain(|character| !character.is_control());
    }
    Ok(found)
}

/// The text of a page without that of its language buttons, and theirs.
fn split_names(page: &str) -> (String, String) {
    let (mut rest, mut others, mut names) = (page, String::new(), String::new());
    while let Some(at) = rest.find("data-locale") {
        let Some(start) = rest[at..].find('>').map(|end| at + end + 1) else {
            break;
        };
        let end = rest[start..]
            .find("</button")
            .map_or(rest.len(), |end| start + end);
        others.push_str(&rest[..start]);
        names.push_str(&rest[start..end]);
        names.push('\n');
        rest = &rest[end..];
    }
    others.push_str(rest);
    (others, names)
}

/// Fonts for the characters that the bundled ones lack, with only the glyphs
/// that these need. The project's own fonts come first.
fn choose(project: &Project, tag: &str, characters: &BTreeSet<char>) -> Result<Vec<Arc<[u8]>>> {
    let bundled = FontSet::bundled()?;
    let mut open = characters.clone();
    open.retain(|character| !bundled.has(*character));
    let localization = project.manifest.localization.as_ref();
    let authored = localization.map_or(&[][..], |l| l.fonts.as_slice());
    let authored = authored.iter().map(|path| {
        let bytes = project.sources.get(path).context("missing font")?;
        anyhow::Ok((path.as_str(), &**bytes))
    });
    let mut engine = ENGINE;
    if tag == "zh" || tag.starts_with("zh-") {
        engine.reverse();
    }
    let mut fonts = Vec::new();
    for font in authored.chain(engine.map(Ok)) {
        let (path, bytes) = font?;
        if open.is_empty() {
            break;
        }
        let face = Face::parse(bytes, 0).with_context(|| format!("invalid font {path}"))?;
        let found: BTreeSet<_> = open
            .iter()
            .copied()
            .filter(|character| face.glyph_index(*character).is_some_and(|id| id.0 != 0))
            .collect();
        if found.is_empty() {
            continue;
        }
        open.retain(|character| !found.contains(character));
        let small = if !found.iter().copied().any(joins) {
            Some(subset(bytes, &face, &found).with_context(|| format!("font {path}"))?)
        } else if found
            .iter()
            .all(|character| !joins(*character) || is_arabic(*character))
        {
            joined_subset(bytes, &face, &found)
        } else {
            None
        };
        fonts.push(small.map_or_else(|| bytes.into(), Into::into));
    }
    Ok(fonts)
}

/// The fields of every glyph that the texts show.
fn fields(fonts: &[Arc<[u8]>], texts: &Texts) -> Result<Vec<((u8, u16), Field)>> {
    let own = Contents {
        fonts: fonts.to_vec(),
        fields: Vec::new(),
    };
    let set = FontSet::with_packs(vec![Arc::new(FontPack::read(own.write().into())?)], None)?;
    let shaper = Shaper::new(&set);
    let mut glyphs = BTreeSet::new();
    let mut add = |text: &str| {
        for (part, face) in shaper.split(text) {
            let (shaped, _) = shaper.shape(&text[part], face, has_rtl(text), 16., 0.);
            glyphs.extend(shaped.iter().map(|glyph| (glyph.face, glyph.index)));
        }
    };
    for character in texts
        .characters
        .iter()
        .filter(|character| set.has(**character))
    {
        add(character.encode_utf8(&mut [0; 4]));
    }
    texts.words.iter().for_each(|word| add(word));
    let glyphs: Vec<_> = glyphs.into_iter().collect();
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let draw = |part: &[(u8, u16)]| -> Vec<_> {
        let field = |&(face, glyph): &(u8, u16)| {
            ((face, glyph), Field::new(&set.face(face).outlines, glyph))
        };
        part.iter().map(field).collect()
    };
    Ok(std::thread::scope(|scope| {
        let parts = glyphs.chunks(glyphs.len().div_ceil(workers).max(1));
        let parts: Vec<_> = parts.map(|part| scope.spawn(move || draw(part))).collect();
        let done = parts
            .into_iter()
            .map(|part| part.join().expect("a glyph was drawn"));
        done.flatten().collect()
    }))
}

/// Characters written as `\uXXXX`, `\UXXXXXXXX` or `\xXX`.
fn escapes(text: &str) -> impl Iterator<Item = char> + '_ {
    let code = |at: usize, length: usize| u32::from_str_radix(text.get(at..at + length)?, 16).ok();
    text.match_indices('\\').filter_map(move |(at, _)| {
        let digits = at + 2;
        let first = match text.as_bytes().get(at + 1)? {
            b'x' => code(digits, 2)?,
            b'u' => code(digits, 4)?,
            b'U' => code(digits, 8)?,
            _ => return None,
        };
        // JSON writes characters outside the first plane as two halves.
        let second = (0xd800..0xdc00)
            .contains(&first)
            .then(|| text.get(digits + 4..)?.strip_prefix("\\u"))
            .flatten()
            .and_then(|_| code(digits + 6, 4));
        char::from_u32(match second {
            Some(second) => 0x10000 + ((first - 0xd800) << 10) + second.checked_sub(0xdc00)?,
            None => first,
        })
    })
}

/// Scripts whose letters change shape or place next to others. The rules for
/// that are lost in a subset, so their fonts stay whole.
fn joins(character: char) -> bool {
    !matches!(character, '\0'..='\u{2ff}' | '\u{370}'..='\u{482}' | '\u{48a}'..='\u{58f}'
        | '\u{1e00}'..='\u{200a}' | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205f}'
        | '\u{2070}'..='\u{20cf}' | '\u{2100}'..='\u{302f}' | '\u{3030}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe4f}'
        | '\u{ff00}'..='\u{ffef}' | '\u{1f000}'..='\u{3ffff}')
}

fn is_arabic(character: char) -> bool {
    matches!(character, '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{8a0}'..='\u{8ff}'
        | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
}

/// A TrueType font with only some characters and every form that its rules can
/// give them. The glyphs keep their numbers, so that the rules stay valid.
/// Nothing for a font with other outlines, which stays whole.
fn joined_subset(bytes: &[u8], face: &Face<'_>, characters: &BTreeSet<char>) -> Option<Vec<u8>> {
    let map: Vec<(char, u16)> = characters
        .iter()
        .filter_map(|character| Some((*character, face.glyph_index(*character)?.0)))
        .collect();
    let mut kept: BTreeSet<u16> = map.iter().map(|(_, glyph)| *glyph).collect();
    kept.insert(0);
    loop {
        let before = kept.len();
        add_substitutes(face, &mut kept);
        if kept.len() == before {
            break;
        }
    }
    let mut tables = tables(bytes)?;
    let find = |tag: &[u8; 4]| tables.iter().position(|(own, _)| own == tag);
    let (glyf, loca, head) = (find(b"glyf")?, find(b"loca")?, find(b"head")?);
    let long = tables[head].1.get(51).copied()? == 1;
    let places: Vec<usize> = if long {
        let places = tables[loca].1.as_chunks::<4>().0;
        places
            .iter()
            .map(|n| u32::from_be_bytes(*n) as usize)
            .collect()
    } else {
        let places = tables[loca].1.as_chunks::<2>().0;
        places
            .iter()
            .map(|n| usize::from(u16::from_be_bytes(*n)) * 2)
            .collect()
    };
    let outline = |glyph: u16| {
        let at = usize::from(glyph);
        tables[glyf].1.get(*places.get(at)?..*places.get(at + 1)?)
    };
    // A glyph can be made of others.
    let mut open: Vec<u16> = kept.iter().copied().collect();
    while let Some(glyph) = open.pop() {
        for part in components(outline(glyph)?) {
            if kept.insert(part) {
                open.push(part);
            }
        }
    }
    let (mut outlines, mut starts) = (Vec::new(), Vec::new());
    for glyph in 0..places.len().checked_sub(1)? {
        starts.extend((outlines.len() as u32).to_be_bytes());
        if kept.contains(&(glyph as u16)) {
            outlines.extend(outline(glyph as u16)?);
            outlines.resize(outlines.len().next_multiple_of(4), 0);
        }
    }
    starts.extend((outlines.len() as u32).to_be_bytes());
    tables[glyf].1 = outlines;
    tables[loca].1 = starts;
    tables[head].1[51] = 1;
    // Names of glyphs and hints, which the players do not read.
    let unused = [b"post", b"cvt ", b"fpgm", b"prep", b"gasp", b"DSIG"];
    tables.retain(|(tag, _)| !unused.contains(&tag));
    write_font(bytes.get(..4)?, tables, &map)
}

/// Add the glyphs that a substitution can put in place of the kept ones,
/// whatever the text around them is.
fn add_substitutes(face: &Face<'_>, kept: &mut BTreeSet<u16>) {
    let Some(rules) = face.tables().gsub else {
        return;
    };
    for lookup in rules.lookups {
        for rule in lookup.subtables.into_iter::<SubstitutionSubtable<'_>>() {
            let from: Vec<(u16, u16)> = (kept.iter())
                .filter_map(|glyph| Some((*glyph, rule.coverage().get(GlyphId(*glyph))?)))
                .collect();
            let to: Vec<u16> = from
                .into_iter()
                .flat_map(|(glyph, at)| -> Vec<u16> {
                    let list = |glyphs: LazyArray16<'_, GlyphId>| {
                        glyphs.into_iter().map(|glyph| glyph.0).collect()
                    };
                    let one = |glyph: Option<GlyphId>| glyph.map(|g| g.0).into_iter().collect();
                    match rule {
                        SubstitutionSubtable::Single(SingleSubstitution::Format1 {
                            delta, ..
                        }) => vec![glyph.wrapping_add_signed(delta)],
                        SubstitutionSubtable::Single(SingleSubstitution::Format2 {
                            substitutes,
                            ..
                        }) => one(substitutes.get(at)),
                        SubstitutionSubtable::Multiple(rule) => rule
                            .sequences
                            .get(at)
                            .map_or_else(Vec::new, |s| list(s.substitutes)),
                        SubstitutionSubtable::Alternate(rule) => {
                            let set = rule.alternate_sets.get(at);
                            set.map_or_else(Vec::new, |set| list(set.alternates))
                        }
                        SubstitutionSubtable::Ligature(rule) => rule
                            .ligature_sets
                            .get(at)
                            .into_iter()
                            .flatten()
                            .filter(|ligature| {
                                ligature.components.into_iter().all(|g| kept.contains(&g.0))
                            })
                            .map(|ligature| ligature.glyph.0)
                            .collect(),
                        SubstitutionSubtable::ReverseChainSingle(rule) => {
                            one(rule.substitutes.get(at))
                        }
                        // These name other lookups, which this loop reads too.
                        SubstitutionSubtable::Context(_)
                        | SubstitutionSubtable::ChainContext(_) => Vec::new(),
                    }
                })
                .collect();
            kept.extend(to);
        }
    }
}

/// The glyphs that a composite TrueType outline uses.
/// <https://learn.microsoft.com/en-us/typography/opentype/spec/glyf>
fn components(outline: &[u8]) -> Vec<u16> {
    let word = |at: usize| {
        Some(u16::from_be_bytes(
            outline.get(at..at + 2)?.try_into().ok()?,
        ))
    };
    let mut found = Vec::new();
    if word(0).is_none_or(|contours| contours < 0x8000) {
        return found;
    }
    let mut at = 10;
    while let (Some(flags), Some(glyph)) = (word(at), word(at + 2)) {
        found.push(glyph);
        at += if flags & 1 == 0 { 6 } else { 8 };
        at += match flags {
            _ if flags & 0x08 != 0 => 2,
            _ if flags & 0x40 != 0 => 4,
            _ if flags & 0x80 != 0 => 8,
            _ => 0,
        };
        if flags & 0x20 == 0 {
            break;
        }
    }
    found
}

/// A font with only some characters. Its license texts stay inside.
fn subset(bytes: &[u8], face: &Face<'_>, characters: &BTreeSet<char>) -> Result<Vec<u8>> {
    let mut glyphs = GlyphRemapper::new();
    let map: Vec<(char, u16)> = characters
        .iter()
        .filter_map(|character| Some((*character, glyphs.remap(face.glyph_index(*character)?.0))))
        .collect();
    let font = subsetter::subset(bytes, 0, &glyphs)?;
    let tables = tables(&font).context("invalid subset")?;
    write_font(&font[..4], tables, &map).context("invalid subset")
}

type Tables = Vec<([u8; 4], Vec<u8>)>;

fn tables(font: &[u8]) -> Option<Tables> {
    let count = usize::from(u16::from_be_bytes(font.get(4..6)?.try_into().ok()?));
    let word = |record: &[u8], at: usize| {
        let bytes = record.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes) as usize)
    };
    let mut tables = Vec::new();
    for record in font.get(12..12 + count * 16)?.as_chunks::<16>().0 {
        let (start, length) = (word(record, 8)?, word(record, 12)?);
        let data = font.get(start..start.checked_add(length)?)?;
        tables.push((record[..4].try_into().ok()?, data.to_vec()));
    }
    Some(tables)
}

/// Write a font with a new table that finds the glyph of a character.
/// <https://learn.microsoft.com/en-us/typography/opentype/spec/cmap>
fn write_font(kind: &[u8], mut tables: Tables, map: &[(char, u16)]) -> Option<Vec<u8>> {
    // One format 12 subtable with a group for each character.
    let mut cmap = Vec::new();
    cmap.extend([0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0]);
    cmap.extend((16 + map.len() as u32 * 12).to_be_bytes());
    cmap.extend(0u32.to_be_bytes());
    cmap.extend((map.len() as u32).to_be_bytes());
    for &(character, glyph) in map {
        for value in [character as u32, character as u32, u32::from(glyph)] {
            cmap.extend(value.to_be_bytes());
        }
    }
    tables.retain(|(tag, _)| tag != b"cmap");
    tables.push((*b"cmap", cmap));
    tables.sort_by_key(|table| table.0);

    let count = tables.len() as u16;
    let power = 1u16 << count.ilog2();
    let mut output = kind.to_vec();
    for value in [
        count,
        power * 16,
        count.ilog2() as u16,
        (count - power) * 16,
    ] {
        output.extend(value.to_be_bytes());
    }
    let mut offset = 12 + tables.len() * 16;
    for (tag, data) in &tables {
        let sum = data.chunks(4).fold(0u32, |sum, chunk| {
            let mut bytes = [0; 4];
            bytes[..chunk.len()].copy_from_slice(chunk);
            sum.wrapping_add(u32::from_be_bytes(bytes))
        });
        output.extend(tag);
        for value in [sum, offset as u32, data.len() as u32] {
            output.extend(value.to_be_bytes());
        }
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        output.extend(data);
        output.resize(output.len().next_multiple_of(4), 0);
    }
    Some(output)
}
