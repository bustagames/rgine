use anyhow::{Result, ensure};
use rgine_runtime::{Distribution, Project, formats::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveContract {
    namespace: Option<String>,
    distribution: Option<Distribution>,
    modules: BTreeMap<String, ModuleContract>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModuleContract {
    interface: String,
    state_version: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Previous {
    report_version: u32,
    revision: String,
    save_contract: SaveContract,
}

pub fn report(project: &Project, engine: &Value, previous: Option<Previous>) -> Result<Value> {
    let contract = SaveContract {
        namespace: project.manifest.save_id.clone(),
        distribution: project.manifest.distribution.clone(),
        modules: project
            .manifest
            .modules
            .iter()
            .map(|module| {
                (
                    module.id.clone(),
                    ModuleContract {
                        interface: module.interface.clone(),
                        state_version: module.state_version,
                    },
                )
            })
            .collect(),
    };
    let mut result = json!({
        "kind":"compatibility",
        "reportVersion":1,
        "revision":project.revision,
        "engineVersion":env!("RGINE_VERSION"),
        "engine":crate::export::artifact_engine(engine),
        "formats":{
            "project":PROJECT_FORMAT,
            "scene":SCENE_FORMAT,
            "engineLock":crate::toolchain::LOCK_FORMAT,
            "package":PACKAGE_FORMAT,
            "cookIndex":COOK_INDEX_FORMAT,
            "checkpoint":CHECKPOINT_FORMAT,
            "moduleInterface":MODULE_INTERFACE
        },
        "saveContract":contract
    });
    if let Some(previous) = previous {
        ensure!(
            previous.report_version == 1,
            "unsupported compatibility report version {}",
            previous.report_version
        );
        let before = &previous.save_contract;
        let mut findings = Vec::new();
        if before.namespace != contract.namespace {
            findings.push(json!({"kind":"save-namespace-changed","from":before.namespace,"to":contract.namespace}));
        }
        let old = before.distribution.clone().unwrap_or_default();
        let new = contract.distribution.clone().unwrap_or_default();
        for (field, before, after) in [
            (
                "android_application_id",
                old.android_application_id,
                new.android_application_id,
            ),
            ("ios_bundle_id", old.ios_bundle_id, new.ios_bundle_id),
        ] {
            if before != after {
                findings.push(json!({"kind":"application-identity-changed","field":field,"from":before,"to":after}));
            }
        }
        if let (Some(old), Some(new)) = (old.build_number, new.build_number)
            && new <= old
        {
            findings.push(json!({"kind":"build-number-did-not-increase","from":old,"to":new}));
        }
        for (id, before) in &before.modules {
            match contract.modules.get(id) {
                None => findings.push(json!({"kind":"module-removed","module":id})),
                Some(after) if before.interface != after.interface => findings.push(json!({
                    "kind":"module-interface-changed","module":id,"from":before.interface,"to":after.interface
                })),
                Some(after) if before.state_version != after.state_version => findings.push(json!({
                    "kind":if after.state_version > before.state_version { "module-migration-required" } else { "module-state-downgrade" },
                    "module":id,"from":before.state_version,"to":after.state_version
                })),
                Some(_) => {}
            }
        }
        result["comparison"] = json!({"revision":previous.revision,"findings":findings});
    }
    Ok(result)
}
