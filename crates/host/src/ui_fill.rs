//! A mask in normalized image coordinates, independent of layout and input.
use anyhow::{Result, ensure};
use rgine_runtime::HudValues;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ImageFill {
    mode: f32,
    start: f32,
    direction: f32,
    amount: String,
}

pub(crate) const FULL: [f32; 4] = [1., 0., 0., 1.];

impl ImageFill {
    pub(crate) fn read(attrs: &BTreeMap<String, String>) -> Result<Option<Self>> {
        let attr = |name| attrs.get(name).map(String::as_str);
        let amount = attr("data-fill-amount");
        let angle = attr("data-fill-angle");
        let sweep = attr("data-fill-sweep");
        let Some(mode) = attr("data-image-fill") else {
            ensure!(
                amount.is_none() && angle.is_none() && sweep.is_none(),
                "image fill options need data-image-fill"
            );
            return Ok(None);
        };
        ensure!(
            attrs.contains_key("data-image"),
            "data-image-fill needs data-image"
        );
        let mode = match mode {
            "left" => 1.,
            "right" => 2.,
            "top" => 3.,
            "bottom" => 4.,
            "radial" => 5.,
            _ => anyhow::bail!("data-image-fill must be left, right, top, bottom or radial"),
        };
        ensure!(
            mode == 5. || (angle.is_none() && sweep.is_none()),
            "data-fill-angle and data-fill-sweep require radial fill"
        );
        let start = angle.unwrap_or("0").parse::<f32>()?;
        ensure!(start.is_finite(), "data-fill-angle needs finite degrees");
        let direction = match sweep.unwrap_or("clockwise") {
            "clockwise" => 1.,
            "counterclockwise" => -1.,
            _ => anyhow::bail!("data-fill-sweep must be clockwise or counterclockwise"),
        };
        let amount = amount.unwrap_or("1");
        ensure!(
            !amount.is_empty() && amount.len() <= 128,
            "invalid data-fill-amount"
        );
        if let Ok(value) = amount.parse::<f64>() {
            ensure!(value.is_finite(), "data-fill-amount needs a finite number");
        } else {
            ensure!(
                amount
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
                "data-fill-amount needs a number or HUD state key"
            );
        }
        Ok(Some(Self {
            mode,
            start: start.rem_euclid(360.) / 360.,
            direction,
            amount: amount.into(),
        }))
    }

    pub(crate) fn values(&self, state: Option<HudValues<'_>>) -> [f32; 4] {
        let amount = self
            .amount
            .parse::<f64>()
            .ok()
            .or_else(|| state?.get(&self.amount)?.as_f64())
            .unwrap_or(0.);
        [
            amount.clamp(0., 1.) as f32,
            self.mode,
            self.start,
            self.direction,
        ]
    }
}
