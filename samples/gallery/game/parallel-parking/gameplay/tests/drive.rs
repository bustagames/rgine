//! The car must keep handling like the one it was ported from. The numbers were
//! measured there, over the same commands at the same 60 steps a second.
use gallery_parallel_parking::{
    lot::{Drive, Lot, PLAYER, heading},
    space::{around, turn},
};

/// Tick, x, y, z and yaw.
type Measured = [f64; 5];

fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    let square = |axis: usize| (a[axis] - b[axis]).powi(2);
    (square(0) + square(1) + square(2)).sqrt()
}

/// Drives and compares each point with a tolerance in meters. Returns the first crash.
fn follow(mut lot: Lot, drive: impl Fn(i64) -> Drive, measured: &[(Measured, f64)]) -> Option<i64> {
    let mut hit = None;
    for tick in 0..=600 {
        for &([at, x, y, z, yaw], tolerance) in measured {
            if at == tick as f64 {
                let car = &lot.cars[PLAYER];
                let distance = far(car.at, [x, y, z]);
                assert!(distance < tolerance, "tick {tick} is {distance} m away");
                let [now, _] = heading(turn(car.turn, [0., 0., -1.]));
                assert!((now - yaw).abs() < 0.6, "tick {tick} faces {now}");
            }
        }
        if lot.step(drive(tick)).is_some() {
            hit = hit.or(Some(tick));
        }
    }
    hit
}

fn on(tick: i64, from: i64, to: i64) -> f64 {
    f64::from((from..to).contains(&tick))
}

#[test]
fn drives_bumps_a_parked_car_and_backs_away() {
    let hit = follow(
        Lot::new(),
        |tick| Drive {
            gas: on(tick, 60, 180) - on(tick, 330, 450),
            steer: on(tick, 180, 240) - on(tick, 330, 450),
            brake: (240..330).contains(&tick),
        },
        &[
            ([60., 2., 0.394, 15.751, 0.], 0.005),
            ([120., 2., 0.393, 13.734, 0.], 0.005),
            ([180., 2., 0.392, 7.576, 0.], 0.005),
            ([195., 2.166, 0.4, 5.681, 6.54], 0.005),
            ([330., 2.495, 0.394, 4.408, 15.98], 0.05),
            ([450., 0.478, 0.395, 8.846, 51.72], 0.1),
            ([600., -1.475, 0.394, 10.257, 58.55], 0.1),
        ],
    );
    assert!(hit.is_some_and(|tick| (195..210).contains(&tick)));
}

#[test]
fn turns_into_a_parked_car() {
    let hit = follow(
        Lot::new(),
        |tick| Drive {
            gas: on(tick, 60, 400),
            steer: on(tick, 60, 110),
            brake: false,
        },
        &[
            ([90., 2.058, 0.393, 15.265, 2.98], 0.005),
            ([120., 2.429, 0.393, 13.859, 13.37], 0.005),
            ([135., 2.743, 0.392, 12.789, 15.68], 0.005),
            ([600., 2.984, 0.394, 11.746, 19.83], 0.1),
        ],
    );
    assert!(hit.is_some_and(|tick| (135..150).contains(&tick)));
}

#[test]
fn flies_off_the_ramp() {
    let mut lot = Lot::new();
    lot.cars[PLAYER].at = [-22., 0.4, -13.4];
    lot.cars[PLAYER].turn = around([0., 1., 0.], -std::f64::consts::FRAC_PI_2);
    follow(
        lot,
        |tick| Drive {
            gas: on(tick, 60, 300),
            ..Drive::default()
        },
        &[
            ([120., -19.972, 0.393, -13.4, 90.], 0.01),
            ([180., -13.8, 0.392, -13.4, 90.], 0.01),
            ([210., -10.353, 1.378, -13.372, 90.66], 0.12),
            ([240., -7.394, 2.326, -13.309, 89.02], 0.6),
        ],
    );
}

#[test]
fn a_saved_street_goes_on_the_same() {
    let drive = |tick| Drive {
        gas: on(tick, 0, 200),
        steer: on(tick, 60, 110),
        brake: false,
    };
    let (mut kept, mut saved) = (Lot::new(), Lot::new());
    for tick in 0..300 {
        kept.step(drive(tick));
        saved = Lot::load(&saved.save());
        saved.step(drive(tick));
    }
    assert!(kept.save().to_string().len() < 32 * 1024);
    assert!(far(kept.cars[PLAYER].at, saved.cars[PLAYER].at) < 1e-6);
}

#[test]
fn parked_cars_stay_until_they_are_hit() {
    let mut lot = Lot::new();
    let before = lot.clone();
    for _ in 0..600 {
        lot.step(Drive::default());
    }
    for (now, then) in lot.cars.iter().zip(&before.cars).skip(1) {
        assert_eq!(now.at, then.at);
        assert_eq!(now.turn, then.turn);
    }
}
