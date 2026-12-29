use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Project-relative files and folders to pack after cooking the selected target.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AssetBundles {
    /// Bundle for unassigned sources and blobs shared by multiple groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
    /// A selector ending in '/' includes a folder. More specific selectors win.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, Vec<String>>,
    /// Groups that native games download after they are installed. A browser
    /// already downloads each pack when the game first needs it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub download: BTreeSet<String>,
}

pub(crate) fn valid_group(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}

impl AssetBundles {
    pub(crate) fn validate(&self, path: impl Fn(&str) -> Result<()>) -> Result<()> {
        for name in self.groups.keys().chain(self.shared.iter()) {
            ensure!(valid_group(name), "invalid asset bundle name {name:?}");
        }
        for name in &self.download {
            ensure!(
                self.groups.contains_key(name) && self.shared.as_ref() != Some(name),
                "asset bundle download {name:?} must name a group other than the shared one"
            );
        }
        let mut seen = BTreeSet::new();
        for (group, selectors) in &self.groups {
            ensure!(
                !selectors.is_empty(),
                "asset bundle {group} has no selectors"
            );
            for selector in selectors {
                path(selector.strip_suffix('/').unwrap_or(selector))
                    .with_context(|| format!("asset bundle {group}"))?;
                ensure!(
                    seen.insert(selector),
                    "duplicate asset bundle selector {selector:?}"
                );
            }
        }
        Ok(())
    }

    pub fn group(&self, path: &str) -> Option<&str> {
        self.groups
            .iter()
            .flat_map(|(group, selectors)| selectors.iter().map(move |selector| (group, selector)))
            .filter(|(_, selector)| {
                path == selector.as_str()
                    || (selector.ends_with('/') && path.starts_with(*selector))
            })
            .max_by_key(|(_, selector)| selector.len())
            .map(|(group, _)| group.as_str())
            .or(self.shared.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_name_groups_that_the_game_can_miss() {
        let settings = |shared: &str, download: &str| AssetBundles {
            shared: Some(shared.into()),
            groups: BTreeMap::from([("winter".into(), vec!["winter/".into()])]),
            download: BTreeSet::from([download.into()]),
        };
        assert!(settings("common", "winter").validate(|_| Ok(())).is_ok());
        for (shared, download) in [
            ("common", "summer"),
            ("common", "common"),
            ("winter", "winter"),
        ] {
            assert!(settings(shared, download).validate(|_| Ok(())).is_err());
        }
    }
}
