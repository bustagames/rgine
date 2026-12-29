//! Authored and shipped data formats owned by the engine.
use anyhow::{Result, ensure};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub const PROJECT_FORMAT: u32 = 1;
pub const SCENE_FORMAT: u32 = 1;
pub const PACKAGE_FORMAT: u32 = 1;
pub const PACKED_PACKAGE_FORMAT: u32 = 2;
pub const COOK_INDEX_FORMAT: u32 = 1;
pub const CHECKPOINT_FORMAT: u32 = 1;
pub const MODULE_INTERFACE: &str = "v1";

/// Older packages omitted the field and used the original format.
pub fn read_package<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let document: Value = serde_json::from_slice(bytes)?;
    if let Some(format) = document.get("bundleFormat") {
        ensure!(
            [u64::from(PACKAGE_FORMAT), u64::from(PACKED_PACKAGE_FORMAT)]
                .contains(&format.as_u64().unwrap_or_default()),
            "unsupported package bundleFormat {format}, this player reads {PACKAGE_FORMAT} and {PACKED_PACKAGE_FORMAT}. Re-export the game with its pinned engine"
        );
    }
    Ok(serde_json::from_value(document)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_their_own_and_the_unversioned_package_format() {
        for known in [
            r#"{"name":"a"}"#,
            r#"{"bundleFormat":1,"name":"a"}"#,
            r#"{"bundleFormat":2,"name":"a"}"#,
        ] {
            let index: Value = read_package(known.as_bytes()).unwrap();
            assert_eq!(index["name"], "a");
        }
        for other in ["3", "0", "\"1\"", "null"] {
            let index = format!(r#"{{"bundleFormat":{other}}}"#);
            let error = read_package::<Value>(index.as_bytes()).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("unsupported package bundleFormat")
            );
        }
    }
}
