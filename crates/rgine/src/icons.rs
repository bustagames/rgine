//! Icons derived from the validated project PNG, or the engine's copper mark.
use crate::{cook::media::resize, export};
use anyhow::{Result, ensure};
use rgine_runtime::{Image, Project};

fn image(project: &Project) -> Result<Image> {
    let image = Image::decode(export::icon_png(project))?;
    ensure!(
        image.width == image.height && (256..=2048).contains(&image.width),
        "icon must be a square PNG from 256 to 2048 pixels"
    );
    Ok(image)
}

pub(crate) fn png(project: &Project, size: u32) -> Result<Vec<u8>> {
    let image = image(project)?;
    let image = if size <= image.width {
        resize(image, size)
    } else {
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
    };
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image.rgba)?;
    Ok(bytes)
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
