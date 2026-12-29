//! Icons derived from the validated project PNGs, or the engine's copper mark.
use crate::{
    cook::media::resize,
    workspace::{Workspace, atomic_write},
};
use anyhow::{Context, Result, ensure};
use rgine_runtime::{Image, Project};
use serde_json::{Value, json};
use std::borrow::Cow;

pub(crate) const LOGO_SMALL: &[u8] = include_bytes!("../../../assets/logo.png");
const LOGO_BIG: &[u8] = include_bytes!("../../../assets/logo-big.png");
const BIG_MIN_SIZE: u32 = 64;
/// Edge of an adaptive icon layer, 108 dp at the highest Android density.
const LAYER: u32 = 432;
/// Edge of the middle 72 dp that Android masks.
const VISIBLE: u32 = LAYER / 3 * 2;
const PREVIEW: u32 = 256;

/// The layers of an Android adaptive icon.
pub(crate) struct Layers {
    pub foreground: Image,
    pub background: Option<Image>,
}

fn source<'a>(project: &'a Project, path: &str) -> Result<&'a [u8]> {
    let bytes = project.sources.get(path);
    Ok(bytes.with_context(|| format!("missing icon {path}"))?)
}

pub(crate) fn favicon(project: &Project) -> Result<Cow<'_, [u8]>> {
    project_png(project, LOGO_SMALL)
}

/// Use the project's icon or flatten its visible adaptive layers.
fn project_png<'a>(project: &'a Project, fallback: &'static [u8]) -> Result<Cow<'a, [u8]>> {
    let manifest = &project.manifest;
    if let Some(path) = &manifest.icon {
        return Ok(source(project, path)?.into());
    }
    let Some(path) = &manifest.icon_foreground else {
        return Ok(fallback.into());
    };
    let mut icon = visible(&Image::decode(source(project, path)?)?);
    if let Some(path) = &manifest.icon_background {
        let mut background = visible(&Image::decode(source(project, path)?)?);
        draw(&mut background, &icon);
        icon = background;
    }
    Ok(encode(&icon)?.into())
}

pub(crate) fn layers(project: &Project) -> Result<Layers> {
    let manifest = &project.manifest;
    let layer = |path: &String| -> Result<Image> {
        Ok(resize(Image::decode(source(project, path)?)?, LAYER))
    };
    let foreground = match &manifest.icon_foreground {
        Some(path) => layer(path)?,
        // One finished icon fills the part that Android masks.
        None => pad(&resize(image(project, VISIBLE)?, VISIBLE)),
    };
    let background = match &manifest.icon_background {
        Some(path) => Some(layer(path)?),
        // The engine's dark mark would vanish on Android's black.
        None if manifest.icon.is_none() && manifest.icon_foreground.is_none() => Some(Image {
            width: LAYER,
            height: LAYER,
            rgba: vec![255; (LAYER * LAYER * 4) as usize],
        }),
        None => None,
    };
    Ok(Layers {
        foreground,
        background,
    })
}

/// The middle two thirds of a layer.
fn visible(layer: &Image) -> Image {
    let margin = layer.width / 6;
    let edge = layer.width - 2 * margin;
    let mut rgba = Vec::with_capacity((edge * edge * 4) as usize);
    for y in margin..margin + edge {
        let start = 4 * (y * layer.width + margin) as usize;
        rgba.extend_from_slice(&layer.rgba[start..start + 4 * edge as usize]);
    }
    Image {
        width: edge,
        height: edge,
        rgba,
    }
}

/// A layer with `image` as its middle two thirds.
fn pad(image: &Image) -> Image {
    let margin = image.width / 4;
    let edge = image.width + 2 * margin;
    let mut rgba = vec![0; (edge * edge * 4) as usize];
    let length = 4 * image.width as usize;
    for (y, row) in image.rgba.chunks_exact(length).enumerate() {
        let start = 4 * ((y + margin as usize) * edge as usize + margin as usize);
        rgba[start..start + length].copy_from_slice(row);
    }
    Image {
        width: edge,
        height: edge,
        rgba,
    }
}

/// Draw `top` over an image of the same size.
fn draw(base: &mut Image, top: &Image) {
    let pixels = base.rgba.as_chunks_mut::<4>().0;
    for (below, above) in pixels.iter_mut().zip(top.rgba.as_chunks::<4>().0) {
        let front = u32::from(above[3]) * 255;
        let back = u32::from(below[3]) * (255 - u32::from(above[3]));
        let alpha = front + back;
        for channel in 0..3 {
            let sum = u32::from(above[channel]) * front + u32::from(below[channel]) * back;
            below[channel] = ((sum + alpha / 2) / alpha.max(1)) as u8;
        }
        below[3] = ((alpha + 127) / 255) as u8;
    }
}

pub(crate) fn encode(image: &Image) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image.rgba)?;
    Ok(bytes)
}

#[derive(Clone, Copy)]
enum Mask {
    Circle,
    Square,
    Squircle,
}

impl Mask {
    /// Clear the pixels outside the shape, with 16 samples per pixel. Whole numbers
    /// keep the result equal on every computer.
    fn cut(self, image: &Image) -> Image {
        let edge = i64::from(image.width);
        let radius = 4 * edge;
        let mut rgba = image.rgba.clone();
        for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (index as i64 % edge, index as i64 / edge);
            let mut inside = 0;
            for sample in 0..16 {
                let dx = (8 * x + 2 * (sample % 4) + 1 - radius).abs();
                let dy = (8 * y + 2 * (sample / 4) + 1 - radius).abs();
                inside += u32::from(match self {
                    Self::Circle => dx.pow(2) + dy.pow(2) <= radius.pow(2),
                    Self::Square => true,
                    // Within a pixel or two of the squircle that Android offers.
                    Self::Squircle => dx.pow(3) + dy.pow(3) <= radius.pow(3),
                });
            }
            pixel[3] = ((u32::from(pixel[3]) * inside + 8) / 16) as u8;
        }
        Image {
            width: image.width,
            height: image.height,
            rgba,
        }
    }
}

/// Draw the packaged layers as Android does, and the icon of the PC app.
pub(crate) fn previews(project: &Project) -> Result<[(&'static str, Image); 4]> {
    let layers = layers(project)?;
    let edge = layers.foreground.width;
    // Android draws the layers on opaque black.
    let mut full = Image {
        width: edge,
        height: edge,
        rgba: [0, 0, 0, 255].repeat((edge * edge) as usize),
    };
    if let Some(background) = &layers.background {
        draw(&mut full, background);
    }
    draw(&mut full, &layers.foreground);
    let icon = scale(visible(&full), PREVIEW);
    Ok([
        ("circle", Mask::Circle.cut(&icon)),
        ("square", Mask::Square.cut(&icon)),
        ("squircle", Mask::Squircle.cut(&icon)),
        ("native", scale(image(project, PREVIEW)?, PREVIEW)),
    ])
}

/// Write each preview, and one sheet with all of them, to the project's captures.
pub(crate) fn preview(workspace: &Workspace) -> Result<Value> {
    const GAP: u32 = 32;
    let project = workspace.load()?;
    let folder = workspace.artifacts()?.join("captures");
    let write = |name: &str, image: &Image| -> Result<Value> {
        let path = folder.join(format!("{}-icon-{name}.png", project.revision));
        atomic_write(&path, &encode(image)?)?;
        Ok(json!(path))
    };
    let previews = previews(&project)?;
    let width = GAP + previews.len() as u32 * (PREVIEW + GAP);
    let height = PREVIEW + 2 * GAP;
    let mut sheet = Image {
        width,
        height,
        rgba: [128, 128, 128, 255].repeat((width * height) as usize),
    };
    let mut variants = serde_json::Map::new();
    for (index, (name, image)) in previews.iter().enumerate() {
        variants.insert((*name).into(), write(name, image)?);
        let left = GAP + index as u32 * (PREVIEW + GAP);
        for y in 0..PREVIEW {
            let from = 4 * (y * PREVIEW) as usize;
            let to = 4 * ((y + GAP) * width + left) as usize;
            let length = 4 * PREVIEW as usize;
            let mut row = Image {
                width: PREVIEW,
                height: 1,
                rgba: sheet.rgba[to..to + length].to_vec(),
            };
            let top = Image {
                width: PREVIEW,
                height: 1,
                rgba: image.rgba[from..from + length].to_vec(),
            };
            draw(&mut row, &top);
            sheet.rgba[to..to + length].copy_from_slice(&row.rgba);
        }
    }
    Ok(
        json!({"revision":project.revision,"size":PREVIEW,"variants":variants,
        "sheet":write("sheet", &sheet)?,"sheetOrder":previews.map(|(name, _)| name)}),
    )
}

fn image(project: &Project, size: u32) -> Result<Image> {
    let fallback = if size >= BIG_MIN_SIZE {
        LOGO_BIG
    } else {
        LOGO_SMALL
    };
    let image = Image::decode(&project_png(project, fallback)?)?;
    ensure!(
        image.width == image.height && (256..=2048).contains(&image.width),
        "icon must be a square PNG from 256 to 2048 pixels"
    );
    Ok(image)
}

fn scale(image: Image, size: u32) -> Image {
    if size <= image.width {
        return resize(image, size);
    }
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let source =
                4 * ((y * image.width / size * image.width) + x * image.width / size) as usize;
            rgba.extend_from_slice(&image.rgba[source..source + 4]);
        }
    }
    Image {
        width: size,
        height: size,
        rgba,
    }
}

pub(crate) fn png(project: &Project, size: u32) -> Result<Vec<u8>> {
    encode(&scale(image(project, size)?, size))
}

pub(crate) fn icns(project: &Project) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    for (size, kind) in [
        (16, b"icp4"),
        (32, b"icp5"),
        (64, b"icp6"),
        (128, b"ic07"),
        (256, b"ic08"),
        (512, b"ic09"),
        (1024, b"ic10"),
    ] {
        let data = png(project, size)?;
        body.extend_from_slice(kind);
        body.extend_from_slice(&u32::try_from(data.len() + 8)?.to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut file = Vec::with_capacity(body.len() + 8);
    file.extend_from_slice(b"icns");
    file.extend_from_slice(&u32::try_from(body.len() + 8)?.to_be_bytes());
    file.extend_from_slice(&body);
    Ok(file)
}

pub(crate) fn ico(project: &Project) -> Result<Vec<u8>> {
    let sizes = [16, 32, 48, 256];
    let images = sizes
        .map(|size| png(project, size))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let mut file = Vec::new();
    file.extend_from_slice(&[0, 0, 1, 0]);
    file.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + sizes.len() * 16;
    for (size, data) in sizes.into_iter().zip(&images) {
        file.extend_from_slice(&[if size == 256 { 0 } else { size as u8 }; 2]);
        file.extend_from_slice(&[0, 0]);
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&32u16.to_le_bytes());
        file.extend_from_slice(&u32::try_from(data.len())?.to_le_bytes());
        file.extend_from_slice(&u32::try_from(offset)?.to_le_bytes());
        offset += data.len();
    }
    for data in images {
        file.extend_from_slice(&data);
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::{Mask, draw, pad, visible};
    use rgine_runtime::Image;

    fn solid(size: u32, color: [u8; 4]) -> Image {
        Image {
            width: size,
            height: size,
            rgba: color.repeat((size * size) as usize),
        }
    }

    #[test]
    fn a_single_icon_fills_exactly_the_visible_part_of_its_layer() {
        for size in [256, 257, 258, 259, 288] {
            let mut icon = solid(size, [10, 20, 30, 255]);
            icon.rgba[..4].copy_from_slice(&[1, 2, 3, 4]);
            let layer = pad(&icon);
            assert_eq!(layer.rgba[..4], [0; 4]);
            let shown = visible(&layer);
            assert_eq!((shown.width, shown.height), (size, size));
            assert!(shown.rgba == icon.rgba);
        }
    }

    #[test]
    fn layers_blend_with_straight_alpha() {
        for (below, above, expected) in [
            ([9, 9, 9, 255], [1, 2, 3, 0], [9, 9, 9, 255]),
            ([9, 9, 9, 255], [1, 2, 3, 255], [1, 2, 3, 255]),
            ([0, 0, 0, 0], [200, 100, 50, 128], [200, 100, 50, 128]),
            ([0, 0, 0, 0], [7, 7, 7, 0], [0, 0, 0, 0]),
            ([0, 0, 255, 255], [255, 0, 0, 51], [51, 0, 204, 255]),
        ] {
            let mut image = solid(1, below);
            draw(&mut image, &solid(1, above));
            assert_eq!(image.rgba, expected);
        }
    }

    #[test]
    fn masks_keep_the_middle_and_cut_their_corners() {
        let icon = solid(256, [255; 4]);
        let opaque = |mask: Mask| {
            let image = mask.cut(&icon);
            let alpha = |x: usize, y: usize| image.rgba[4 * (y * 256 + x) + 3];
            for (x, y) in [(0, 40), (40, 0), (30, 30), (0, 0)] {
                let mirrored = [(255 - x, y), (x, 255 - y), (y, x)];
                assert!(mirrored.iter().all(|&(a, b)| alpha(a, b) == alpha(x, y)));
            }
            assert_eq!(alpha(128, 128), 255);
            assert_eq!(alpha(128, 1), 255);
            [alpha(0, 0), alpha(30, 30)].map(|alpha| alpha == 255)
        };
        assert_eq!(opaque(Mask::Circle), [false, false]);
        assert_eq!(opaque(Mask::Squircle), [false, true]);
        assert_eq!(opaque(Mask::Square), [true, true]);
    }
}
