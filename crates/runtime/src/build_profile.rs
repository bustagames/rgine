use anyhow::{Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "kebab-case")]
pub enum ExportTarget {
    WebStatic,
    ItchHtml5Zip,
    Macos,
    Linux,
    Windows,
    Android,
    AndroidBundle,
    Ios,
    IosDevice,
}

impl ExportTarget {
    pub const ALL: [Self; 9] = [
        Self::WebStatic,
        Self::ItchHtml5Zip,
        Self::Macos,
        Self::Linux,
        Self::Windows,
        Self::Android,
        Self::AndroidBundle,
        Self::Ios,
        Self::IosDevice,
    ];

    pub fn is_web(self) -> bool {
        matches!(self, Self::WebStatic | Self::ItchHtml5Zip)
    }

    pub fn is_android(self) -> bool {
        matches!(self, Self::Android | Self::AndroidBundle)
    }
}

/// The way that a phone or tablet is held while the game runs.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    /// Follow the device to any side.
    #[default]
    Dynamic,
    /// Follow the device to either of the two wide sides.
    Landscape,
    Portrait,
}

/// Public identifiers, versions and settings used by native package managers.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Distribution {
    /// Relative root for published builds. Defaults to `builds`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build_directory: Option<String>,
    /// Automatically advance the patch and build number when publishing. Defaults to true.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_increment: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub android_application_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ios_bundle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build_number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub android_target_sdk: Option<u32>,
    /// Orientation of Android and iOS packages, `dynamic` by default. A scene can override it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<Orientation>,
    /// Ask the player to turn a phone that is held the other way when a scene
    /// with a fixed orientation opens.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rotation_hint: bool,
}

impl Distribution {
    pub fn application_version(&self) -> &str {
        self.version.as_deref().unwrap_or("1.0.0")
    }

    pub fn application_build_number(&self) -> u32 {
        self.build_number.unwrap_or(1)
    }

    pub fn build_directory(&self) -> &str {
        self.build_directory.as_deref().unwrap_or("builds")
    }

    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            self.build_directory.as_deref().is_none_or(|path| {
                !path.contains(['\\', ':', '\0'])
                    && path.split('/').all(|part| {
                        !part.is_empty()
                            && !matches!(part, "." | "..")
                            && !part.eq_ignore_ascii_case(".git")
                    })
            }),
            "distribution.build_directory must be a project-relative directory"
        );
        ensure!(
            self.android_application_id
                .as_deref()
                .is_none_or(valid_android_id),
            "distribution.android_application_id must be a dotted Android application ID"
        );
        ensure!(
            self.ios_bundle_id.as_ref().is_none_or(|id| {
                id.len() <= 255
                    && id.contains('.')
                    && id.split('.').all(|part| {
                        !part.is_empty()
                            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    })
            }),
            "distribution.ios_bundle_id must be a dotted Apple bundle ID"
        );
        ensure!(
            self.version.as_ref().is_none_or(|version| {
                let parts: Vec<_> = version.split('.').collect();
                parts.len() == 3
                    && parts.iter().all(|part| {
                        !part.is_empty()
                            && part.bytes().all(|b| b.is_ascii_digit())
                            && part.parse::<u16>().is_ok()
                    })
            }),
            "distribution.version must be a numeric major.minor.patch version"
        );
        ensure!(
            self.build_number
                .is_none_or(|n| (1..=2_100_000_000).contains(&n)),
            "distribution.build_number must be between 1 and 2100000000"
        );
        ensure!(
            self.android_target_sdk
                .is_none_or(|n| (26..=999).contains(&n)),
            "distribution.android_target_sdk must be at least the supported minimum of 26"
        );
        Ok(())
    }
}

pub fn valid_android_id(id: &str) -> bool {
    id.len() <= 255
        && id.contains('.')
        && id.split('.').all(|segment| {
            let mut bytes = segment.bytes();
            bytes.next().is_some_and(|c| c.is_ascii_alphabetic())
                && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        })
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BuildMode {
    Development,
    Release,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct BuildOptions {
    pub harden: bool,
    pub encrypt_assets: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inspector: bool,
    /// Show the engine version and commit in a corner of the page.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub version_label: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BuildProfile {
    pub mode: BuildMode,
    pub targets: Vec<ExportTarget>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<ExportTarget, BuildOptions>,
}

impl BuildProfile {
    pub(crate) fn validate(&self, name: &str) -> Result<()> {
        ensure!(
            (1..=64).contains(&name.len())
                && name.as_bytes()[0].is_ascii_lowercase()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "invalid build profile name {name:?}"
        );
        let selected: BTreeSet<_> = self.targets.iter().collect();
        ensure!(
            !selected.is_empty(),
            "build profile {name} requires at least one target"
        );
        ensure!(
            selected.len() == self.targets.len(),
            "build profile {name} repeats a target"
        );
        ensure!(
            !selected.contains(&ExportTarget::AndroidBundle) || self.mode == BuildMode::Release,
            "build profile {name} must use release mode for Android App Bundles"
        );
        for (target, options) in &self.options {
            ensure!(
                selected.contains(target),
                "build profile {name} has options for an unselected target {target:?}"
            );
            ensure!(
                target.is_web() || !options.encrypt_assets,
                "build profile {name} asset encryption requires a web target"
            );
            ensure!(
                target.is_web() || !options.version_label,
                "build profile {name} version label requires a web target"
            );
            ensure!(
                !options.inspector || (target.is_web() && self.mode == BuildMode::Development),
                "build profile {name} inspector requires a web development build"
            );
        }
        Ok(())
    }
}
