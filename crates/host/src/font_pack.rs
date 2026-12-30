//! Font packs of native players. A pack has the fonts that some texts need
//! besides the two in every player, and ready distance fields of their glyphs.
//! The texts outside the message catalogs, the names of languages and each
//! language have a pack of their own, so a game loads only what it shows.
use crate::{
    sdf::Field,
    text_icons::IconAtlas,
    ui_shape::{FontSet, Typeface},
};
use anyhow::{Context, Result};
use rgine_runtime::Project;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// The pack of the texts that every language shows.
pub const SHARED: &str = "shared";
/// The pack of the languages' own names, on the buttons that select them.
pub const NAMES: &str = "names";

/// The images between letters. See [`IconAtlas`].
pub const ICONS: &str = "icons";

/// The pack of one language. The prefix keeps a tag apart from the other names.
pub fn locale_pack(tag: &str) -> String {
    format!("locale-{tag}")
}

const MAGIC: &[u8; 4] = b"RGFP";

/// The content of a pack before it is written. A glyph names its font by the
/// position in the bundled fonts followed by `fonts`.
#[derive(Default)]
pub struct Contents {
    pub fonts: Vec<Arc<[u8]>>,
    pub fields: Vec<((u8, u16), Field)>,
}

impl Contents {
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty() && self.fields.is_empty()
    }

    /// The fields lose their lowest bit and keep the difference to the row
    /// above, which makes them about a third smaller in a compressed package.
    pub fn write(&self) -> Vec<u8> {
        let mut output = MAGIC.to_vec();
        output.extend((self.fonts.len() as u32).to_le_bytes());
        for font in &self.fonts {
            output.extend((font.len() as u32).to_le_bytes());
            output.extend(&**font);
        }
        output.extend((self.fields.len() as u32).to_le_bytes());
        for ((face, glyph), field) in &self.fields {
            output.push(*face);
            output.extend(glyph.to_le_bytes());
            for axis in field.offset {
                output.extend((axis as i16).to_le_bytes());
            }
            for axis in field.size {
                output.extend((axis as u16).to_le_bytes());
            }
        }
        for (_, field) in &self.fields {
            let width = field.size[0] as usize;
            for (at, value) in field.values.iter().enumerate() {
                let above = at.checked_sub(width).map_or(0, |at| field.values[at] >> 1);
                output.push((value >> 1).wrapping_sub(above) & 127);
            }
        }
        output
    }
}

/// A pack in memory.
pub struct FontPack {
    pub faces: Vec<Arc<Typeface>>,
    bytes: Arc<[u8]>,
    fields: HashMap<(u8, u16), Stored>,
}

struct Stored {
    size: [u32; 2],
    offset: [i32; 2],
    start: usize,
}

impl FontPack {
    pub fn read(bytes: Arc<[u8]>) -> Result<Self> {
        let mut rest = &*bytes;
        let mut take = |length: usize| {
            let (taken, left) = rest
                .split_at_checked(length)
                .context("incomplete font pack")?;
            rest = left;
            anyhow::Ok(taken)
        };
        let number = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap()) as usize;
        let short = |bytes: &[u8]| u16::from_le_bytes(bytes.try_into().unwrap());
        anyhow::ensure!(take(4)? == MAGIC, "invalid font pack");
        let mut faces = Vec::new();
        for _ in 0..number(take(4)?) {
            let length = number(take(4)?);
            faces.push(Arc::new(Typeface::new(take(length)?.to_vec())?));
        }
        let count = number(take(4)?);
        let mut start = 0;
        let mut fields = HashMap::new();
        for _ in 0..count {
            let record = take(11)?;
            let size = [short(&record[7..9]), short(&record[9..11])].map(u32::from);
            let offset = [&record[3..5], &record[5..7]].map(|n| i32::from(short(n) as i16));
            let glyph = Stored {
                size,
                offset,
                start,
            };
            start += (size[0] * size[1]) as usize;
            fields.insert((record[0], short(&record[1..3])), glyph);
        }
        anyhow::ensure!(rest.len() == start, "invalid font pack size");
        let values = bytes.len() - start;
        for field in fields.values_mut() {
            field.start += values;
        }
        Ok(Self {
            faces,
            bytes,
            fields,
        })
    }

    pub fn field(&self, face: u8, glyph: u16) -> Option<Field> {
        let stored = self.fields.get(&(face, glyph))?;
        let [width, height] = stored.size.map(|axis| axis as usize);
        let mut values = self.bytes[stored.start..stored.start + width * height].to_vec();
        for at in width..values.len() {
            values[at] = (values[at] + values[at - width]) & 127;
        }
        for value in &mut values {
            *value <<= 1;
        }
        Some(Field {
            size: stored.size,
            offset: stored.offset,
            values,
        })
    }
}

/// The font packs of a project, and those that are in use now.
pub struct ProjectFonts {
    revision: String,
    /// The packs of a project that is not cooked, made from its texts.
    made: BTreeMap<String, Arc<[u8]>>,
    loaded: BTreeMap<String, Arc<FontPack>>,
    icons: Option<Arc<IconAtlas>>,
    current: Option<Arc<FontSet>>,
}

impl ProjectFonts {
    pub fn open(project: &Project) -> Result<Self> {
        #[cfg_attr(not(feature = "embedded-fonts"), allow(unused_mut))]
        let mut made = BTreeMap::new();
        #[cfg(feature = "embedded-fonts")]
        if project.manifest.fonts.is_empty() {
            made = crate::fonts::packs(project, &project.sources, false)?;
        }
        let mut fonts = Self {
            revision: project.revision.clone(),
            made,
            loaded: BTreeMap::new(),
            icons: None,
            current: None,
        };
        if let Some(bytes) = fonts.bytes(project, ICONS)? {
            fonts.icons = Some(Arc::new(IconAtlas::read(&bytes)?));
        }
        Ok(fonts)
    }

    fn bytes(&self, project: &Project, name: &str) -> Result<Option<Arc<[u8]>>> {
        match self.made.get(name) {
            Some(bytes) => Ok(Some(bytes.clone())),
            None => project.font_pack(name),
        }
    }

    pub fn is_for(&self, project: &Project) -> bool {
        self.revision == project.revision
    }

    /// The fonts for texts in one language, which is empty for a project with
    /// one language. `names` adds the names of the others. Packs that the last
    /// selection had and this one lacks leave the memory.
    pub fn select(&mut self, project: &Project, locale: &str, names: bool) -> Result<Arc<FontSet>> {
        // The fonts of the language come first, because Chinese and Japanese
        // write some of the same characters in other ways.
        let mut wanted = vec![locale_pack(locale), SHARED.to_owned()];
        wanted.extend(names.then(|| NAMES.to_owned()));
        let has =
            |name: &String| self.made.contains_key(name) || project.manifest.fonts.contains(name);
        wanted.retain(has);
        if let Some(current) = &self.current
            && self.loaded.len() == wanted.len()
            && wanted.iter().all(|name| self.loaded.contains_key(name))
        {
            return Ok(current.clone());
        }
        self.loaded.retain(|name, _| wanted.contains(name));
        let mut packs = Vec::new();
        for name in wanted {
            if !self.loaded.contains_key(&name) {
                let bytes = self.bytes(project, &name)?.context("missing font pack")?;
                let pack = FontPack::read(bytes).with_context(|| format!("font pack {name}"))?;
                self.loaded.insert(name.clone(), Arc::new(pack));
            }
            packs.push(self.loaded[&name].clone());
        }
        let fonts = FontSet::with_packs(packs, self.icons.clone())?;
        self.current = Some(fonts.clone());
        Ok(fonts)
    }

    /// Bytes of the packs in memory.
    pub fn loaded_bytes(&self) -> usize {
        self.loaded.values().map(|pack| pack.bytes.len()).sum()
    }
}
