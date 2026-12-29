//! Drives every track alone, to check that the slot car rules make a race of it.
use gallery_tabletop_circuit::{
    car::{Car, DRIVERS, Event, LANES, frame, point},
    tracks::{ANGLES, TRACKS, Track},
};
use rgine_module_api::RandomV1;

struct Run {
    laps: i64,
    outs: usize,
    ticks: i64,
    best: i64,
}

fn run(track: &Track, ticks: i64, mut press: impl FnMut(&mut Car, i64) -> bool) -> Run {
    let mut car = Car::default();
    let mut outs = 0;
    for clock in 0..ticks {
        car.gas = press(&mut car, clock);
        outs += usize::from(car.step(track, LANES[1], clock) == Event::Leaves);
        let (place, yaw, pitch) = car.pose(track, LANES[1]);
        assert!(place.iter().all(|v| v.is_finite()) && yaw.is_finite() && pitch.is_finite());
        assert!((0. ..=track.length).contains(&car.at));
        assert!((frame(pitch) as usize) < ANGLES.len());
    }
    Run {
        laps: car.laps,
        outs,
        ticks,
        best: car.best,
    }
}

#[test]
fn computer_drivers_finish_and_the_better_ones_are_faster() {
    for track in &TRACKS {
        let mut speeds = Vec::new();
        for (skill, driver) in DRIVERS.into_iter().enumerate() {
            let (mut laps, mut outs, mut best) = (0, 0, i64::MAX);
            for seed in 1..=8 {
                let report = run(track, 7200, |car, clock| {
                    let mut random = RandomV1::new(seed * 100_003 + clock as u64);
                    car.decide(track, driver, &mut random)
                });
                laps += report.laps;
                outs += report.outs;
                best = best.min(report.best);
            }
            println!(
                "{} · driver {skill}: {laps} laps in 16 minutes, {:.2} s each, best {:.2} s, {outs} times out",
                track.name,
                960. / laps as f64,
                best as f64 / 60.
            );
            assert!(outs as i64 * 4 < laps, "driver {skill} leaves too often");
            speeds.push(laps);
        }
        assert!(speeds[0] < speeds[1] && speeds[1] < speeds[2], "{speeds:?}");
    }
}

#[test]
fn holding_the_button_all_the_time_loses() {
    for track in &TRACKS {
        let flat = run(track, 7200, |_, _| true);
        let careful = run(track, 7200, |car, clock| {
            car.decide(track, DRIVERS[0], &mut RandomV1::new(clock as u64))
        });
        println!(
            "{}: {} laps and {} times out flat, {} laps with care",
            track.name, flat.laps, flat.outs, careful.laps
        );
        assert!(flat.outs > 5 && flat.laps < careful.laps && flat.ticks == careful.ticks);
    }
}

#[test]
fn a_slow_car_drops_out_of_the_loop() {
    let track = TRACKS.iter().find(|t| t.points.iter().any(|p| p[4] > 170.));
    let track = track.expect("a track with a loop");
    let foot = track.points.iter().position(|p| p[4] > 20.).expect("foot") as f64;
    let foot = foot * track.length / track.points.len() as f64;
    let enter = |speed: f64, gas: bool| {
        let mut car = Car {
            at: foot,
            speed,
            gas,
            ..Car::default()
        };
        (0..240).any(|clock| {
            car.step(track, 0., clock) == Event::Leaves && point(track, car.at).pitch > 60.
        })
    };
    assert!(enter(17., false), "too slow without the motor");
    assert!(!enter(24., true), "fast enough with the button held");
}
