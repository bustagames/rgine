use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1, TickOutputV1, Value,
    export_module, json,
};

const GAMES: [&str; 19] = [
    "sunwake-title",
    "range",
    "isles",
    "city",
    "meadow",
    "orchard",
    "depths",
    "jump",
    "push",
    "aim",
    "command",
    "drive",
    "quest",
    "leap",
    "kart",
    "grove",
    "monsters",
    "racers",
    "parking",
];
/// What `?game=` in the page's address calls each game.
const LINKS: [&str; 19] = [
    "sunwake",
    "target-run",
    "lantern-isles",
    "crosswalk-city",
    "verdant-reach",
    "pocket-orchard",
    "ember-depths",
    "cloudstep",
    "cargo-cove",
    "prism-rush",
    "twin-posts",
    "pine-circuit",
    "foxglove",
    "sky-steps",
    "mesa-karts",
    "grove-quest",
    "monster-match",
    "tabletop-circuit",
    "parallel-parking",
];
const FILTERS: [&str; 12] = [
    "all",
    "2d",
    "3d",
    "fps",
    "platformer",
    "puzzle",
    "racing",
    "first_person",
    "third_person",
    "rpg",
    "strategy",
    "pocket",
];
const TAGS: [&[&str]; 19] = [
    &["3d", "puzzle", "first_person"],
    &["3d"],
    &["3d", "platformer", "third_person"],
    &["3d"],
    &["3d"],
    &["3d"],
    &["3d", "fps", "first_person"],
    &["2d", "platformer", "pocket"],
    &["2d", "puzzle", "pocket"],
    &["3d", "fps", "first_person", "pocket"],
    &["2d", "strategy", "pocket"],
    &["2d", "racing", "pocket"],
    &["2d", "rpg", "pocket"],
    &["3d", "platformer", "third_person", "pocket"],
    &["3d", "racing", "third_person", "pocket"],
    &["3d", "rpg", "third_person", "pocket"],
    &["2d", "puzzle"],
    &["3d", "racing"],
    &["3d", "third_person"],
];
const RETRO: [&str; 9] = [
    "jump", "push", "aim", "command", "drive", "quest", "leap", "kart", "grove",
];
const VERSIONS: [(&str, u64); 9] = [
    ("sunwake", 2),
    ("target_run", 1),
    ("lantern_isles", 1),
    ("ember_depths", 1),
    ("crosswalk_city", 1),
    ("orchard", 3),
    ("arcade", 2),
    ("monster_match", 1),
    ("tabletop_circuit", 1),
];

#[derive(Default)]
struct Menu;

impl GameModuleV1 for Menu {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        if matches!(input.scene.as_str(), "settings" | "credits") {
            let mut output = TickOutputV1::state(state.into_value());
            if let Some(shown) = &input.scene_state {
                output.request(CommandV1::SceneState(shown.clone()))?;
            }
            if input.action("Escape") {
                output.request(CommandV1::Transition("menu".into()))?;
            } else if input.phase == PhaseV1::Enter {
                output.request(CommandV1::Sound("turn".into()))?;
            }
            return Ok(output);
        }
        menu(input, state)
    }
}

fn invalid(message: impl Into<String>) -> ModuleErrorV1 {
    ModuleErrorV1::new("gallery-save", message)
}

fn menu(input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut saves = state.get("saves").cloned().unwrap_or_else(|| json!({}));
    if input.phase == PhaseV1::Enter
        && let Some(from_scene) = input
            .scene_state
            .as_ref()
            .and_then(|shown| shown.get("saves"))
    {
        saves = from_scene.clone();
    }
    if let Some(saved) = input.saved_checkpoint.as_ref() {
        if saved.get("version").and_then(Value::as_u64) != Some(1) {
            return Err(invalid("Unsupported Gallery save version"));
        }
        saves = saved
            .get("games")
            .filter(|games| games.is_object())
            .cloned()
            .ok_or_else(|| invalid("Unsupported Gallery save version"))?;
        for (name, version) in VERSIONS {
            if let Some(record) = saves.get(name) {
                let actual = record
                    .get("version")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| invalid(format!("Unsupported save version for {name}")))?;
                if actual > version {
                    return Err(invalid(format!("Unsupported save version for {name}")));
                }
            }
        }
    }
    let mut checkpoint = None;
    let mut completed: Vec<String> = Vec::new();
    if let Some(record) = saves.get("arcade") {
        let version = record.get("version").and_then(Value::as_u64);
        let stages = record.get("completed").and_then(Value::as_array);
        if !matches!(version, Some(1 | 2)) || stages.is_none() {
            return Err(invalid("Invalid Arcade progress"));
        }
        for stage in stages.expect("checked") {
            let id = stage
                .as_str()
                .ok_or_else(|| invalid("Invalid Arcade stage in progress"))?;
            if !RETRO.contains(&id) {
                return Err(invalid("Invalid Arcade stage in progress"));
            }
            if !completed.iter().any(|existing| existing == id) {
                completed.push(id.to_owned());
            }
        }
        if version == Some(1) || completed.len() != stages.expect("checked").len() {
            saves["arcade"] = json!({"version":2,"completed":completed});
            checkpoint = Some(json!({"version":1,"games":saves}));
        }
    }

    let navigation = if input.phase == PhaseV1::Enter {
        input.scene_state.as_ref()
    } else {
        Some(state.as_value())
    };
    let mut pick = navigation
        .and_then(|value| value.get("pick"))
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(GAMES.len() as u64 - 1) as usize;
    let mut filter = navigation
        .and_then(|value| value.get("filter"))
        .and_then(Value::as_str)
        .unwrap_or("all")
        .to_owned();
    for tag in FILTERS {
        if input.action(&format!("filter_{tag}")) {
            filter = if tag != "all" && filter == tag {
                "all".into()
            } else {
                tag.into()
            };
        }
    }
    let visible: Vec<usize> = TAGS
        .iter()
        .enumerate()
        .filter_map(|(index, tags)| {
            (filter == "all" || tags.contains(&filter.as_str())).then_some(index)
        })
        .collect();
    if !visible.contains(&pick) {
        pick = visible[0];
    }
    let previous = pick;
    let mut wait = state.whole("wait").unwrap_or(0).saturating_sub(1);
    let [x, y] = input.controls.movement;
    if x.abs() < 0.5 && y.abs() < 0.5 {
        wait = 0;
    } else if wait == 0 {
        wait = 14;
        let mut at = visible.iter().position(|&index| index == pick).unwrap_or(0);
        let columns = if input.viewport[0] <= input.viewport[1] {
            4
        } else {
            9
        };
        if x.abs() >= y.abs() {
            at = (at + if x > 0. { 1 } else { visible.len() - 1 }) % visible.len();
        } else if y < 0. {
            at = (at + columns).min(visible.len() - 1);
        } else {
            at = at.saturating_sub(columns);
        }
        pick = visible[at];
    }

    let mut shown = json!({"saves":saves,"pick":pick,"filter":filter,"wait":wait,
        "completionCount":completed.len()});
    for tag in FILTERS {
        shown[format!("active_{tag}")] = json!(filter == tag);
    }
    // A link to an unknown game shows the menu.
    let mut open = input.parameters.get("game").and_then(|name| {
        let index = LINKS
            .iter()
            .position(|link| name.eq_ignore_ascii_case(link))?;
        Some(GAMES[index])
    });
    for (index, scene) in GAMES.iter().enumerate() {
        shown[format!("show{index}")] = json!(visible.contains(&index));
        shown[format!("pick{index}")] = json!(pick == index);
        let action = match index {
            0..7 => (index + 1).to_string(),
            7..16 => format!("retro_{}", index - 6),
            _ => (*scene).to_owned(),
        };
        if input.action(&action) || (index == pick && input.action("start")) {
            open = Some(*scene);
        }
    }
    for (index, stage) in RETRO.iter().enumerate() {
        shown[format!("done{}", index + 1)] = json!(completed.iter().any(|id| id == stage));
    }
    let returned = input.phase == PhaseV1::Enter && state.get("saves").is_some();
    let mut output =
        TickOutputV1::state(json!({"saves":saves,"pick":pick,"filter":filter,"wait":wait}));
    if let Some(page) = ["settings", "credits"]
        .into_iter()
        .find(|page| input.action(page))
    {
        shown = json!({"saves":saves,"pick":pick,"filter":filter});
        output.request(CommandV1::Transition(page.into()))?;
    } else if let Some(scene) = open {
        shown = json!({"saves":saves});
        output.request(CommandV1::Transition(scene.into()))?;
    } else if returned {
        output.request(CommandV1::Sound("menu-back".into()))?;
    } else if pick != previous {
        output.request(CommandV1::Sound("menu-tick".into()))?;
    }
    output.request(CommandV1::SceneState(shown))?;
    if let Some(checkpoint) = checkpoint {
        output.request(CommandV1::CheckpointData(checkpoint))?;
    }
    Ok(output)
}

export_module!("gallery-menu", state_version = 1, Menu);
