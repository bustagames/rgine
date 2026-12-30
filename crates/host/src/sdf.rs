//! Signed distance fields of glyphs. One field draws its glyph at any size, so
//! a glyph takes one place in the texture instead of one for every size.
use fontdue::Font;

/// Pixels of a field for one em.
pub const EM: f32 = 48.;
/// How far from the outline a field reaches, in its own pixels. Bold text and
/// soft edges need this room.
pub const REACH: u32 = 6;
/// Outline pixels for each pixel of the field, on both axes.
const FINE: usize = 4;

/// The field of one glyph. 128 is on the outline and larger values are inside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub size: [u32; 2],
    /// From the pen on the baseline to the top left corner, in field pixels.
    pub offset: [i32; 2],
    pub values: Vec<u8>,
}

impl Field {
    pub fn new(font: &Font, glyph: u16) -> Self {
        let (metrics, mask) = font.rasterize_indexed(glyph, EM * FINE as f32);
        if metrics.width == 0 || metrics.height == 0 {
            return Self::default();
        }
        let fine = FINE as i32;
        let reach = REACH as i32;
        let (left, right) = (metrics.xmin, metrics.xmin + metrics.width as i32);
        let (top, bottom) = (-metrics.ymin - metrics.height as i32, -metrics.ymin);
        let offset = [left, top].map(|edge| edge.div_euclid(fine) - reach);
        let ends = [right, bottom].map(|edge| -(-edge).div_euclid(fine) + reach);
        let [columns, rows] = [ends[0] - offset[0], ends[1] - offset[1]].map(|n| n as usize);
        let (width, height) = (columns * FINE, rows * FINE);

        // Squared distances to the outline from each side of it. A partly covered
        // pixel is close to the edge by the part that it lacks.
        let mut outside = vec![FAR; width * height];
        let mut inside = vec![0.; width * height];
        let x0 = (left - offset[0] * fine) as usize;
        let y0 = (top - offset[1] * fine) as usize;
        for (at, value) in mask.iter().enumerate().filter(|(_, value)| **value > 0) {
            let cell = (y0 + at / metrics.width) * width + x0 + at % metrics.width;
            let edge = 0.5 - f32::from(*value) / 255.;
            outside[cell] = edge.max(0.).powi(2);
            inside[cell] = if *value == 255 {
                FAR
            } else {
                (-edge).max(0.).powi(2)
            };
        }
        spread(&mut outside, width);
        spread(&mut inside, width);
        let mut values = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                let mut sum = 0.;
                for y in row * FINE..(row + 1) * FINE {
                    for cell in y * width + column * FINE..y * width + (column + 1) * FINE {
                        sum += inside[cell].sqrt() - outside[cell].sqrt();
                    }
                }
                let distance = sum / (FINE * FINE * FINE) as f32 / REACH as f32;
                values.push((128. + distance * 127.).round().clamp(0., 255.) as u8);
            }
        }
        Self {
            size: [columns as u32, rows as u32],
            offset,
            values,
        }
    }
}

/// Larger than any squared distance in a glyph.
const FAR: f32 = 1e12;

/// Replace each cell with the least sum of a cell and the squared distance to it.
/// Felzenszwalb and Huttenlocher, "Distance Transforms of Sampled Functions", 2012.
fn spread(cells: &mut [f32], width: usize) {
    let height = cells.len() / width;
    let longest = width.max(height);
    let mut source = vec![0f32; longest];
    let mut parabolas = vec![0usize; longest];
    let mut starts = vec![0f32; longest + 1];
    let mut line = |cells: &mut [f32], from: usize, step: usize, count: usize| {
        for (at, value) in source[..count].iter_mut().enumerate() {
            *value = cells[from + at * step];
        }
        let mut last = 0;
        parabolas[0] = 0;
        starts[0] = f32::NEG_INFINITY;
        starts[1] = f32::INFINITY;
        for at in 1..count {
            let crossing = loop {
                let other = parabolas[last];
                let rise = (source[at] - source[other]) + (at * at - other * other) as f32;
                let crossing = rise / (2 * (at - other)) as f32;
                if crossing > starts[last] {
                    break crossing;
                }
                last -= 1;
            };
            last += 1;
            parabolas[last] = at;
            starts[last] = crossing;
            starts[last + 1] = f32::INFINITY;
        }
        let mut current = 0;
        for at in 0..count {
            while starts[current + 1] < at as f32 {
                current += 1;
            }
            let other = parabolas[current];
            cells[from + at * step] = source[other] + at.abs_diff(other).pow(2) as f32;
        }
    };
    for column in 0..width {
        line(cells, column, width, height);
    }
    for row in 0..height {
        line(cells, row * width, 1, width);
    }
}
