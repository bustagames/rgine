use rgine_module_api::{MAX_ASSET_BATCHES, MAX_ASSETS_PER_BATCH};
use std::sync::Arc;

pub(crate) const ASSET_WAITS_OWNER: &str = "asset-waits";

#[derive(Clone)]
struct Batch {
    module: String,
    id: String,
    due: u64,
    assets: Vec<String>,
}

/// The ordered requests and retained batches of the active scene. Copies
/// share their contents until a module changes the candidate tick.
#[derive(Clone, Default)]
pub(crate) struct AssetBatches(Arc<Vec<Batch>>);

impl AssetBatches {
    pub fn schedule(
        &mut self,
        module: &str,
        id: String,
        tick: u64,
        ticks: u32,
        mut assets: Vec<String>,
    ) -> Result<(), String> {
        if !crate::project::valid_id(&id) {
            return Err(format!("invalid asset batch ID {id:?}"));
        }
        if ticks == 0 {
            return Err("asset batch delay must be at least one tick".into());
        }
        if assets.is_empty() || assets.len() > MAX_ASSETS_PER_BATCH {
            return Err(format!(
                "an asset batch needs 1 to {MAX_ASSETS_PER_BATCH} assets"
            ));
        }
        assets.sort_unstable();
        if assets.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("an asset batch cannot repeat an asset ID".into());
        }
        let owned = self.0.iter().filter(|batch| batch.module == module);
        if owned.clone().any(|batch| batch.id == id) {
            return Err(format!("asset batch {id} already exists"));
        }
        if owned.count() == MAX_ASSET_BATCHES {
            return Err(format!(
                "a module can have at most {MAX_ASSET_BATCHES} asset batches"
            ));
        }
        let due = tick
            .checked_add(u64::from(ticks))
            .ok_or("asset batch deadline exceeds the simulation clock")?;
        Arc::make_mut(&mut self.0).push(Batch {
            module: module.into(),
            id,
            due,
            assets,
        });
        Ok(())
    }

    pub fn cancel(&mut self, module: &str, id: &str) -> Result<(), String> {
        if !crate::project::valid_id(id) {
            return Err(format!("invalid asset batch ID {id:?}"));
        }
        if let Some(index) = self
            .0
            .iter()
            .position(|batch| batch.module == module && batch.id == id)
        {
            Arc::make_mut(&mut self.0).remove(index);
        }
        Ok(())
    }

    pub fn same_requests(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn validate(&self, scene: &crate::Scene) -> anyhow::Result<()> {
        for batch in self.0.iter() {
            for id in &batch.assets {
                anyhow::ensure!(
                    scene.required.contains(id) || scene.streamed.contains(id),
                    "module {}: asset batch {} uses undeclared scene asset {id}",
                    batch.module,
                    batch.id
                );
            }
        }
        Ok(())
    }

    pub fn due(&self, tick: u64) -> bool {
        self.0.iter().any(|batch| batch.due == tick)
    }

    pub fn completed(&self, module: &str, tick: u64) -> Vec<String> {
        self.0
            .iter()
            .filter(|batch| batch.module == module && batch.due == tick)
            .map(|batch| batch.id.clone())
            .collect()
    }

    pub fn resident_roots(&self, tick: u64) -> Vec<String> {
        let mut assets: Vec<_> = self
            .0
            .iter()
            .filter(|batch| batch.due <= tick)
            .flat_map(|batch| batch.assets.iter().cloned())
            .collect();
        assets.sort_unstable();
        assets.dedup();
        assets
    }
}
