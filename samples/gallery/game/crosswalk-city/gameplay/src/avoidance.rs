//! How one person finds a way through the others. It knows nothing about the city,
//! so another steering method can replace this file.
//!
//! The person looks along a fan of directions and estimates how far each one is
//! free, given how the others move right now. They take the direction that brings
//! them closest to their goal, and slow down so that they could still stop. This is
//! the rule that Moussaïd, Helbing and Theraulaz measured on pedestrians (2011).
//! Nobody coordinates the group: lanes and gaps appear on their own.

/// How far ahead a person looks, in meters.
pub const SIGHT: f32 = 4.5;
/// Seconds that a person keeps free ahead.
const REACTION: f32 = 0.45;
/// Extra room between two bodies, if there is a choice.
const COMFORT: f32 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub at: [f32; 2],
    pub velocity: [f32; 2],
    pub radius: f32,
}

/// Directions around the circle that a person can choose from.
pub const HEADINGS: usize = 32;

pub struct Compass([[f32; 2]; HEADINGS]);

impl Default for Compass {
    fn default() -> Self {
        Self(std::array::from_fn(|index| {
            let angle = index as f64 / HEADINGS as f64 * std::f64::consts::TAU;
            [
                rgine_module_api::math::cos(angle) as f32,
                rgine_module_api::math::sin(angle) as f32,
            ]
        }))
    }
}

pub struct Wish {
    /// Where to go, relative to the person.
    pub goal: [f32; 2],
    pub speed: f32,
    /// Also look back, after being stuck.
    pub all_around: bool,
}

/// The velocity to walk with until the next look. `open` says whether the ground
/// at an offset from the person is free of walls.
pub fn steer(
    compass: &Compass,
    me: Body,
    wish: &Wish,
    others: &[Body],
    open: impl Fn([f32; 2]) -> bool,
) -> [f32; 2] {
    let distance = (wish.goal[0] * wish.goal[0] + wish.goal[1] * wish.goal[1]).sqrt();
    if distance < 0.05 {
        return [0.; 2];
    }
    let goal = [wish.goal[0] / distance, wish.goal[1] / distance];
    let sight = SIGHT.min(distance.max(0.6));
    let speed = wish.speed.min(distance / REACTION);
    let mut best = (f32::MAX, [0.; 2], 0.);
    // The exact direction to the goal, and then the fan.
    for direction in std::iter::once(goal).chain(compass.0) {
        let toward = direction[0] * goal[0] + direction[1] * goal[1];
        if toward < if wish.all_around { -0.95 } else { 0.1 } {
            continue;
        }
        let velocity = [direction[0] * wish.speed, direction[1] * wish.speed];
        let mut free = sight;
        for step in [0.12, 0.35, 0.7, 1.2, 2., 3., 4.] {
            if step >= free {
                break;
            }
            if !open([direction[0] * step, direction[1] * step]) {
                free = step - 0.12;
                break;
            }
        }
        for other in others {
            if free <= 0. {
                break;
            }
            free = free.min(until_contact(me, velocity, wish.speed, other));
        }
        // Distance left to the goal after walking the free part of this direction.
        let mut cost = if wish.all_around {
            // Any way out is better than none.
            -free.min(1.5) * (toward + 1.2)
        } else {
            sight * sight + free * free - 2. * sight * free * toward
        };
        // Meet others on their left, as they do.
        cost -= 0.6 * (goal[0] * direction[1] - goal[1] * direction[0]);
        // Do not swing between two equal ways.
        let same = velocity[0] * me.velocity[0] + velocity[1] * me.velocity[1];
        cost -= 0.12 * same;
        if cost < best.0 {
            best = (cost, direction, free);
        }
    }
    let (_, direction, free) = best;
    // In a jam, press on slowly into any gap. The caller stops real contact.
    let speed = speed.min((free / REACTION).max(if wish.all_around { 0.4 } else { 0. }));
    [direction[0] * speed, direction[1] * speed]
}

/// How far I get with this velocity before I touch the other person.
fn until_contact(me: Body, velocity: [f32; 2], speed: f32, other: &Body) -> f32 {
    let [x, z] = [other.at[0] - me.at[0], other.at[1] - me.at[1]];
    let [u, w] = [
        velocity[0] - other.velocity[0],
        velocity[1] - other.velocity[1],
    ];
    let closing = x * u + z * w;
    if closing <= 0. {
        return f32::MAX;
    }
    let reach = me.radius + other.radius + COMFORT;
    let square = x * x + z * z;
    let rate = u * u + w * w;
    let gap = square - reach * reach;
    if gap <= 0. {
        // Already close. Sliding past is fine, walking into them is not.
        let direct = closing * closing > 0.06 * square * rate;
        return if direct { 0. } else { f32::MAX };
    }
    let root = closing * closing - rate * gap;
    if root <= 0. {
        return f32::MAX;
    }
    (closing - root.sqrt()) / rate * speed
}
