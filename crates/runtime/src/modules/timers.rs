use rgine_module_api::MAX_PENDING_TIMERS;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone)]
struct Timer {
    id: String,
    due: u64,
}

/// Copy only when a transaction changes the timers. A rejected tick leaves
/// the committed queue intact, including any IDs it was about to deliver.
#[derive(Clone, Default)]
pub(crate) struct Timers(Arc<BTreeMap<String, Vec<Timer>>>);

impl Timers {
    pub fn schedule(
        &mut self,
        module: &str,
        id: String,
        tick: u64,
        ticks: u32,
    ) -> Result<(), String> {
        if !crate::project::valid_id(&id) {
            return Err(format!("invalid timer ID {id:?}"));
        }
        if ticks == 0 {
            return Err("timer delay must be at least one tick".into());
        }
        let due = tick
            .checked_add(u64::from(ticks))
            .ok_or("timer deadline exceeds the simulation clock")?;
        let pending = Arc::make_mut(&mut self.0).entry(module.into()).or_default();
        if let Some(index) = pending.iter().position(|timer| timer.id == id) {
            pending.remove(index);
        } else if pending.len() == MAX_PENDING_TIMERS {
            return Err(format!(
                "a module can have at most {MAX_PENDING_TIMERS} pending timers"
            ));
        }
        let index = pending.partition_point(|timer| timer.due <= due);
        pending.insert(index, Timer { id, due });
        Ok(())
    }

    pub fn cancel(&mut self, module: &str, id: &str) -> Result<(), String> {
        if !crate::project::valid_id(id) {
            return Err(format!("invalid timer ID {id:?}"));
        }
        if let Some(index) = self
            .0
            .get(module)
            .and_then(|pending| pending.iter().position(|timer| timer.id == id))
        {
            Arc::make_mut(&mut self.0)
                .get_mut(module)
                .expect("timer module exists")
                .remove(index);
        }
        Ok(())
    }

    pub fn take_due(&mut self, module: &str, tick: u64) -> Vec<String> {
        let count = self.0.get(module).map_or(0, |pending| {
            pending.partition_point(|timer| timer.due <= tick)
        });
        if count == 0 {
            return Vec::new();
        }
        Arc::make_mut(&mut self.0)
            .get_mut(module)
            .expect("due timers have an owner")
            .drain(..count)
            .map(|timer| timer.id)
            .collect()
    }

    pub fn retain_modules(&mut self, active: impl Fn(&str) -> bool) {
        Arc::make_mut(&mut self.0).retain(|module, _| active(module));
    }
}
