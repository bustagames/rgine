//! One file per user with every installed engine and the projects that use each one.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use super::{Game, builds_exceed, commit, is_engine, version};
use crate::{
    toolchain::{Pin, local_engine_path, project_pin, release, source_checkout_default},
    workspace::atomic_write,
};

const FORMAT: u32 = 1;
/// A project is active when its folder exists and Rgine ran in it in this many days.
const ACTIVE_DAYS: i64 = 90;
/// An engine built in this many days could be in use by a person or an agent.
const BUILT_DAYS: i64 = 7;
/// Old build files of one engine that are worth a warning.
const BUILD_LIMIT: u64 = 20_000_000_000;
/// The daily measurement delays one command by no more than this.
const BUILD_CHECK: Duration = Duration::from_secs(3);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    format: u32,
    pub engines: Vec<Engine>,
    pub projects: Vec<Project>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub path: PathBuf,
    version: Option<String>,
    commit: Option<String>,
    /// `active`, `inactive` or `none`, from the projects that use the engine.
    #[serde(rename = "use", default)]
    usage: String,
    #[serde(default)]
    used_by: Vec<PathBuf>,
    /// Last day that a build of this engine was noted.
    #[serde(default)]
    last_built: Option<String>,
    /// Last day that old build files were measured.
    #[serde(default)]
    builds_checked: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub path: PathBuf,
    /// The commit in `rgine.lock`, when it names one.
    pub commit: Option<String>,
    /// The official version in `rgine.lock`, when it names one.
    #[serde(default)]
    pub version: Option<String>,
    /// The linked engine, or the one that last ran in the project.
    pub engine: Option<PathBuf>,
    pub last_used: String,
    #[serde(default)]
    active: bool,
}

impl Project {
    pub fn pin(&self) -> Option<Pin> {
        let version = self.version.clone().map(Pin::Version);
        version.or_else(|| self.commit.clone().map(Pin::Commit))
    }
}

impl Installed {
    /// Take over the result of a search.
    pub fn replace(&mut self, engines: &BTreeSet<PathBuf>, games: &[Game]) {
        for path in engines {
            self.add_engine(path);
        }
        for game in games {
            self.projects.retain(|project| project.path != game.path);
            self.projects.push(Project {
                path: game.path.clone(),
                commit: game.pin.as_ref().and_then(Pin::commit).map(str::to_owned),
                version: game.pin.as_ref().and_then(Pin::version).map(str::to_owned),
                engine: game.linked.clone().or_else(|| game.ran.clone()),
                last_used: game.last_used.clone(),
                active: false,
            });
        }
    }

    pub fn add_engine(&mut self, path: &Path) {
        if !self.engines.iter().any(|engine| engine.path == path) {
            self.engines.push(Engine {
                path: path.to_path_buf(),
                version: None,
                commit: None,
                usage: String::new(),
                used_by: Vec::new(),
                last_built: None,
                builds_checked: None,
            });
        }
    }

    fn add_build(&mut self, note: &Path) {
        let Ok(path) = fs::read_to_string(note).and_then(fs::canonicalize) else {
            return;
        };
        let built = fs::metadata(note).and_then(|metadata| metadata.modified());
        self.add_engine(&path);
        for engine in &mut self.engines {
            if engine.path == path {
                let built = built
                    .as_ref()
                    .map_or_else(|_| today(), |time| date(day(*time)));
                engine.last_built = engine.last_built.take().max(Some(built));
            }
        }
    }

    /// Drop deleted engines and work out again who uses the others.
    fn refresh(&mut self) {
        for project in &mut self.projects {
            project.active = project.path.is_dir() && recent(&project.last_used);
        }
        self.engines.retain(|engine| is_engine(&engine.path));
        for engine in &mut self.engines {
            engine.commit = commit(&engine.path);
            engine.version = version(&engine.path, engine.commit.as_deref());
            let commit = engine.commit.as_deref();
            let release = commit.and_then(|commit| release(&engine.path, commit));
            let users = self.projects.iter().filter(|project| {
                engine.path.starts_with(&project.path)
                    || project.engine.as_ref() == Some(&engine.path)
                    || project
                        .pin()
                        .is_some_and(|pin| pin.matches(commit, release.as_deref()))
            });
            let users = users.collect::<Vec<_>>();
            engine.usage = if users.iter().any(|project| project.active) {
                "active"
            } else if users.is_empty() {
                "none"
            } else {
                "inactive"
            }
            .to_owned();
            engine.used_by = users.iter().map(|project| project.path.clone()).collect();
        }
        self.engines.sort_by(|a, b| a.path.cmp(&b.path));
        self.projects.sort_by(|a, b| a.path.cmp(&b.path));
    }
}

impl Engine {
    /// The day of a build that is too recent to call the engine forgotten.
    pub fn recent_build(&self) -> Option<&str> {
        let built = self.last_built.as_deref()?;
        within(built, BUILT_DAYS).then_some(built)
    }
}

/// `tools/engines.json` in the Rgine data folder of the user.
pub fn file() -> Option<PathBuf> {
    let variable = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let data = if cfg!(windows) {
        PathBuf::from(variable("LOCALAPPDATA")?).join("Rgine")
    } else if cfg!(target_os = "macos") {
        PathBuf::from(variable("HOME")?).join("Library/Application Support/Rgine")
    } else if let Some(data) = variable("XDG_DATA_HOME") {
        PathBuf::from(data).join("rgine")
    } else {
        PathBuf::from(variable("HOME")?).join(".local/share/rgine")
    };
    Some(data.join("tools/engines.json"))
}

pub fn read(file: &Path) -> Result<Installed> {
    let content = match fs::read_to_string(file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Installed {
                format: FORMAT,
                engines: Vec::new(),
                projects: Vec::new(),
            });
        }
        content => content,
    };
    let installed: Installed = content
        .map_err(anyhow::Error::from)
        .and_then(|content| Ok(serde_json::from_str(&content)?))
        .with_context(|| format!("read the installed engines file {}", file.display()))?;
    ensure!(
        installed.format == FORMAT,
        "{} has format {}, which this engine does not know",
        file.display(),
        installed.format
    );
    Ok(installed)
}

/// Notes that `build.rs` and `tools/cargo` leave beside the file, one per checkout.
fn build_notes(file: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(file.with_file_name("builds")) else {
        return Vec::new();
    };
    let paths = entries.flatten().map(|entry| entry.path());
    paths
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .collect()
}

/// Change the file while no other Rgine command changes it.
pub fn update(file: &Path, change: impl FnOnce(&mut Installed) -> Result<()>) -> Result<Installed> {
    fs::create_dir_all(file.parent().context("installed engines folder")?)?;
    let lock = File::create(file.with_extension("lock"))?;
    lock.lock()?;
    let mut installed = read(file)?;
    let notes = build_notes(file);
    for note in &notes {
        installed.add_build(note);
    }
    change(&mut installed)?;
    installed.refresh();
    atomic_write(file, &serde_json::to_vec_pretty(&installed)?)?;
    for note in notes {
        // A note that stays is only read again.
        let _ = fs::remove_file(note);
    }
    Ok(installed)
}

/// Record the project and the running engine. After the project changed its engine,
/// tell the user which engines no active project uses.
pub fn remember(project: &Path) {
    let engine = source_checkout_default();
    // Trials in the temporary folder and the engine's own samples are not projects.
    let temporary = std::env::temp_dir();
    let temporary = temporary.canonicalize().unwrap_or(temporary);
    if project.starts_with(temporary) || project.starts_with(&engine) {
        return;
    }
    let Some(file) = file() else { return };
    match record(&file, project, &engine) {
        Ok(unused) if !unused.is_empty() => {
            eprintln!("No active project uses these engines now:");
            for path in unused {
                eprintln!("  {}", path.display());
            }
            eprintln!("See `rgine engines list`, then `rgine engines prune` to remove them.");
        }
        Ok(_) => {}
        Err(error) => eprintln!("Rgine could not update its installed engines file: {error:#}"),
    }
    match check_builds(&file, &engine, BUILD_LIMIT) {
        Ok(true) => eprintln!(
            "Old build files in {} use more than {} GB. `rgine engines clean` shows how much \
             it can free, and --apply deletes them.",
            engine.display(),
            BUILD_LIMIT / 1_000_000_000
        ),
        Ok(false) => {}
        Err(error) => eprintln!("Rgine could not measure its old build files: {error:#}"),
    }
}

/// Measure once a day. Returns true when the build files pass the limit.
pub fn check_builds(file: &Path, engine: &Path, limit: u64) -> Result<bool> {
    let engine = engine.canonicalize()?;
    let today = Some(today());
    let known = read(file)?;
    let row = known.engines.iter().find(|row| row.path == engine);
    if row.is_none_or(|row| row.builds_checked == today) {
        return Ok(false);
    }
    let exceeded = builds_exceed(&engine, limit, Instant::now() + BUILD_CHECK);
    update(file, |installed| {
        for row in &mut installed.engines {
            if row.path == engine {
                row.builds_checked.clone_from(&today);
            }
        }
        Ok(())
    })?;
    Ok(exceeded)
}

/// Returns the engines without an active project when this project changed its engine.
pub fn record(file: &Path, project: &Path, engine: &Path) -> Result<Vec<PathBuf>> {
    let path = project.canonicalize()?;
    let running = engine.canonicalize()?;
    let linked = local_engine_path(&path)?.map(|path| path.canonicalize().unwrap_or(path));
    let pin = project_pin(&path)?;
    let new = Project {
        commit: pin.as_ref().and_then(Pin::commit).map(str::to_owned),
        version: pin.as_ref().and_then(Pin::version).map(str::to_owned),
        engine: Some(linked.unwrap_or_else(|| running.clone())),
        path,
        last_used: today(),
        active: true,
    };
    let known = read(file)?;
    let old = known.projects.iter().find(|old| old.path == new.path);
    let same = old.is_some_and(|old| old.pin() == new.pin() && old.engine == new.engine);
    let listed = known.engines.iter().any(|engine| engine.path == running);
    let noted = !build_notes(file).is_empty();
    if same && listed && !noted && old.is_some_and(|old| old.last_used == new.last_used) {
        return Ok(Vec::new());
    }
    let changed = old.is_some() && !same;
    let new_engine = !listed;
    let installed = update(file, |installed| {
        installed.add_engine(&running);
        installed.add_engine(new.engine.as_deref().unwrap_or(&running));
        installed.projects.retain(|old| old.path != new.path);
        installed.projects.push(new);
        Ok(())
    })?;
    let unused = installed.engines.into_iter().filter(|engine| {
        (changed || new_engine) && engine.usage != "active" && engine.path != running
    });
    Ok(unused.map(|engine| engine.path).collect())
}

fn day(time: SystemTime) -> i64 {
    let time = time.duration_since(SystemTime::UNIX_EPOCH);
    time.map_or(0, |time| (time.as_secs() / 86_400) as i64)
}

fn days_now() -> i64 {
    day(SystemTime::now())
}

/// Days since 1970-01-01 in the Gregorian calendar.
fn days(year: i64, month: i64, day: i64) -> i64 {
    // Years start in March here, so a leap day is the last day of its year.
    let year = if month <= 2 { year - 1 } else { year };
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + day_of_year
        - 719_468
}

pub fn today() -> String {
    date(days_now())
}

fn date(day: i64) -> String {
    let mut year = 1970 + day / 366;
    while days(year + 1, 1, 1) <= day {
        year += 1;
    }
    let month = (1..=12).rev().find(|month| days(year, *month, 1) <= day);
    let month = month.unwrap_or(1);
    format!("{year:04}-{month:02}-{:02}", day - days(year, month, 1) + 1)
}

/// An unreadable date counts as recent, which keeps the engine.
pub fn recent(date: &str) -> bool {
    within(date, ACTIVE_DAYS)
}

fn within(date: &str, limit: i64) -> bool {
    let mut parts = date.split('-').map(str::parse);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Ok(year)), Some(Ok(month)), Some(Ok(day))) => {
            days_now() - days(year, month, day) <= limit
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_match_the_calendar() {
        for (day, text) in [
            (0, "1970-01-01"),
            (11_016, "2000-02-29"),
            (11_017, "2000-03-01"),
            (20_453, "2025-12-31"),
            (20_454, "2026-01-01"),
        ] {
            assert_eq!(date(day), text);
        }
        for day in 0..40_000 {
            let text = date(day);
            let parts = text.split('-').map(|part| part.parse().unwrap());
            let parts = parts.collect::<Vec<i64>>();
            assert_eq!(days(parts[0], parts[1], parts[2]), day);
        }
    }

    #[test]
    fn a_project_stays_active_for_ninety_days() {
        assert!(recent(&date(days_now() - 90)));
        assert!(!recent(&date(days_now() - 91)));
    }
}
