//! Parallel Parking: slip a car into the gaps of a full street without a scratch.
pub mod lot;
pub mod space;

use lot::{Drive, Lot, PLAYER, heading};
use rgine_module_api::{
    CommandV1, GameModuleV1, LifecycleV1, Map, ModuleErrorV1, PhaseV1, PoseV1, StateV1,
    TickInputV1, TickOutputV1, Value, export_module, json, math,
};
use space::{Vector, turn};

#[derive(Default)]
struct Parking;

const VIEWS: [&str; 5] = ["Top", "High", "Side", "Follow", "Driver"];
const DRIVER: usize = 4;
/// Lights of the engine meter.
const METER: usize = 8;
/// One cue of the engine lasts twice as long, so that two of them always overlap.
const HUM: u64 = 24;
const HUMS: f64 = 8.;

/// Tangents of half the angle that a screen shows at least, from top to bottom
/// and from side to side. The scene has the angles.
const SHOWN: [f64; 2] = [0.267_949, 0.445_229];

/// A tall screen shows more above and below, so the views from above come closer
/// until the street has the same height again, with room for the touch buttons.
fn nearer([wide, high]: [u32; 2]) -> f64 {
    let shown = SHOWN[1] * f64::from(high.max(1)) / f64::from(wide.max(1));
    (SHOWN[0] / shown * 1.3).min(1.)
}

/// Position, yaw and pitch of a view.
fn camera(view: usize, lot: &Lot, screen: [u32; 2]) -> [f64; 5] {
    let near = nearer(screen);
    let ([x, y, z], [yaw, pitch]) = match view {
        // Straight down has no yaw of its own.
        0 => ([0., 83.59 * near, 0.41], [0., -89.9]),
        1 => ([0., 67.34 * near, 2.9 + 23.14 * near], [0., -71.02]),
        2 => ([17.15, 36.46, 16.29], [-54.04, -59.82]),
        _ => {
            let car = &lot.cars[PLAYER];
            let (at, tilt): (Vector, f64) = if view == DRIVER {
                ([-0.39, 0.881, -0.216], 3.05)
            } else {
                ([0., 10.02, 9.63], -45.99)
            };
            let tilt = tilt.to_radians();
            let way = [0., math::sin(tilt), -math::cos(tilt)];
            (car.place(at), heading(turn(car.turn, way)))
        }
    };
    [x, y, z, yaw, pitch]
}

fn draw(
    lot: &Lot,
    view: usize,
    screen: [u32; 2],
    out: &mut TickOutputV1,
) -> Result<(), ModuleErrorV1> {
    let (mut poses, mut rotations) = (Map::new(), Map::new());
    let mut place = |entity: String, (position, rotation)| {
        poses.insert(entity.clone(), PoseV1 { position, yaw: 0. });
        rotations.insert(entity, rotation);
    };
    for (index, car) in lot.cars.iter().enumerate() {
        place(format!("car-{index}"), (car.at, car.turn));
        for at in 0..4 {
            place(format!("wheel-{index}-{at}"), lot.wheel(index, at));
        }
    }
    out.request(CommandV1::Poses(poses))?;
    out.request(CommandV1::Rotations(rotations))?;
    // The driver looks through the body without its windows.
    out.request(CommandV1::Frame {
        entity: format!("car-{PLAYER}"),
        index: (view == DRIVER).into(),
    })?;
    out.request(CommandV1::Camera(camera(view, lot, screen)))
}

impl GameModuleV1 for Parking {
    fn update(&self, input: TickInputV1, state: StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let enter = input.phase == PhaseV1::Enter;
        let shared = input.scene_state.as_ref().and_then(|v| v.get("saves"));
        // Records of the other games pass through untouched.
        let saves = shared
            .filter(|_| enter)
            .or_else(|| state.get("saves"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        if input.action("Escape") {
            let state = json!({"saves":saves});
            let mut out = TickOutputV1::state(state.clone());
            out.request(CommandV1::SceneState(state))?;
            out.request(CommandV1::Transition("menu".into()))?;
            return Ok(out);
        }
        let fresh = enter || input.action("restart");
        let mut lot = match state.get("lot") {
            Some(saved) if !fresh => Lot::load(saved),
            _ => Lot::new(),
        };
        let whole = |name: &str| state.whole(name).filter(|_| !enter).unwrap_or(0);
        let mut view = whole("view") as usize % VIEWS.len();
        if !enter && (input.action("camera") || input.action("c")) {
            view = (view + 1) % VIEWS.len();
        }
        let mut crashed = !fresh && state.get("crashed").and_then(Value::as_bool) == Some(true);
        let mut pitch = state.number("pitch").filter(|_| !enter).unwrap_or(1.);
        let mut hum = whole("hum");
        let mut sound = None;

        let on = |name: &str| f64::from(input.action(name) || input.held(name));
        let [right, forward] = input.controls.movement.map(f64::from);
        let drive = Drive {
            steer: (right + on("steer_right") - on("steer_left")).clamp(-1., 1.),
            gas: (forward + on("gas") - on("reverse")).clamp(-1., 1.),
            brake: on("jump") > 0.,
        };
        if input.phase == PhaseV1::Step && input.lifecycle != Some(LifecycleV1::Suspend) {
            let hit = lot.step(drive);
            pitch += (1. + drive.gas / 2. - pitch) * 5. / 60.;
            if hit.is_some() && !crashed {
                crashed = true;
                sound = Some("parking-crash".to_owned());
            } else if hum == 0 {
                let step = ((pitch - 0.5) * HUMS).round().clamp(0., HUMS);
                sound = Some(format!("parking-engine-{step}"));
                hum = HUM;
            }
            hum = hum.saturating_sub(1);
        }

        let gear = match drive.gas {
            gas if gas > 0. => "D",
            gas if gas < 0. => "R",
            _ => "N",
        };
        let mut hud = json!({"saves":saves, "speed":lot.pace().round() as i64, "gear":gear,
            "rpm":lot.rpm.round() as i64, "crashed":crashed, "view":view, "viewName":VIEWS[view],
            "braking":drive.brake});
        let lit = ((pitch - 0.5) * METER as f64).round() as usize;
        for light in 0..METER {
            hud[format!("rev{light}")] = json!(light < lit);
        }
        let mut out = TickOutputV1::state(json!({"saves":saves, "lot":lot.save(), "view":view,
            "crashed":crashed, "pitch":pitch, "hum":hum}));
        out.request(CommandV1::SceneState(hud))?;
        if let Some(sound) = sound {
            out.request(CommandV1::Sound(sound))?;
        }
        draw(&lot, view, input.viewport, &mut out)?;
        Ok(out)
    }
}

export_module!("gallery-parallel-parking", state_version = 1, Parking);
