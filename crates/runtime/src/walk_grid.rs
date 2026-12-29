//! A single walking surface for the first-person controller.
use anyhow::{Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WalkGrid {
    /// World X and Z of the first sample.
    pub origin: [f32; 2],
    /// Distance between samples in both directions, in metres.
    pub spacing: f32,
    /// Offset of the player origin above the surface. The eye is another 0.55 m up.
    pub height_offset: f32,
    /// World heights in rows of increasing Z, columns of increasing X.
    /// A null sample removes the cells touching it.
    pub heights: Vec<Vec<Option<f32>>>,
}

impl WalkGrid {
    pub(crate) fn validate(&self) -> Result<()> {
        let width = self.heights.first().map_or(0, Vec::len);
        ensure!(
            (2..=1024).contains(&width)
                && (2..=1024).contains(&self.heights.len())
                && self.heights.iter().all(|row| row.len() == width),
            "walk_grid must be rectangular with 2 to 1024 samples per axis"
        );
        ensure!(
            self.origin.iter().all(|n| n.is_finite())
                && (0.05..=100.).contains(&self.spacing)
                && (0.1..=10.).contains(&self.height_offset)
                && self
                    .heights
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|y| y.is_finite()),
            "invalid walk_grid origin, spacing, height offset or elevation"
        );
        Ok(())
    }

    pub(crate) fn player_y(&self, x: f32, z: f32) -> Option<f32> {
        let x = (x - self.origin[0]) / self.spacing;
        let z = (z - self.origin[1]) / self.spacing;
        if x < 0. || z < 0. {
            return None;
        }
        // On a grid line only the samples on that line contribute. This
        // keeps the boundary of a valid cell usable from either direction.
        let row = |i: usize| {
            let samples = self.heights.get(i)?;
            let left = (*samples.get(x.floor() as usize)?)?;
            let right = (*samples.get(x.ceil() as usize)?)?;
            Some(left + (right - left) * x.fract())
        };
        let a = row(z.floor() as usize)?;
        let b = row(z.ceil() as usize)?;
        let y = a + (b - a) * z.fract() + self.height_offset;
        y.is_finite().then_some(y)
    }
}
