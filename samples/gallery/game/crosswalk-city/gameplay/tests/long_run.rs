//! Runs the city for a long time and measures it from outside: nobody walks
//! through anybody, nobody is hit by a car, and nobody gets stuck.
use gallery_crosswalk_city::{
    cars,
    city::OBSTACLES,
    people::{Mode, radius},
    simulation::City,
};
use std::time::Instant;

const MINUTE: usize = 3600;

struct Report {
    overlaps: usize,
    hits: usize,
    crashes: usize,
    /// Longest time that a walker stayed within one meter, in ticks.
    still: usize,
    waited: usize,
    parked: usize,
    corners: usize,
    junctions: usize,
    speed: f32,
    slowest: f64,
    average: f64,
}

/// Distance from a point to a car seen from above. Zero is inside.
fn gap(index: usize, car: &cars::Car, at: [f32; 2]) -> f32 {
    let place = car.place();
    let (sin, cos) = place.yaw.to_radians().sin_cos();
    let [x, z] = [at[0] - place.at[0], at[1] - place.at[1]];
    let along = (x * sin - z * cos).abs() - cars::half(index);
    let across = (x * cos + z * sin).abs() - cars::width(index) / 2.;
    along.max(0.).hypot(across.max(0.))
}

fn run(people: usize, cars: usize, seed: u32, ticks: usize) -> Report {
    // Start with few, and let the others arrive.
    let mut city = City::new(100, 10, seed);
    for tick in 0..7200 {
        city.step(people, cars);
        if tick > 600 && (city.people.len(), city.cars.len()) == (people, cars) {
            break;
        }
    }
    assert_eq!((city.people.len(), city.cars.len()), (people, cars));
    let mut report = Report {
        overlaps: 0,
        hits: 0,
        crashes: 0,
        still: 0,
        waited: 0,
        parked: 0,
        corners: 0,
        junctions: 0,
        speed: 0.,
        slowest: 0.,
        average: 0.,
    };
    let mut anchors: Vec<_> = city.people.iter().map(|p| (p.at, 0, 0)).collect();
    let mut stops: Vec<_> = city.cars.iter().map(|car| (car.place().at, 0)).collect();
    let mut trips: Vec<_> = city.people.iter().map(|p| p.trips).collect();
    let mut rounds: Vec<_> = city.cars.iter().map(|car| car.trips).collect();
    let mut walked = (0., 0_u64);
    for _ in 0..ticks {
        // Every tick goes through the saved state, as in the game.
        let started = Instant::now();
        city = City::load(&city.save());
        city.step(people, cars);
        let spent = started.elapsed().as_secs_f64() * 1000.;
        report.slowest = report.slowest.max(spent);
        report.average += spent / ticks as f64;
        // Sort by X, so that only close pairs are compared.
        let mut order: Vec<_> = (0..people).collect();
        order.sort_by(|a, b| city.people[*a].at[0].total_cmp(&city.people[*b].at[0]));
        for (place, one) in order.iter().enumerate() {
            let [x, z] = city.people[*one].at;
            for other in &order[place + 1..] {
                let [u, w] = city.people[*other].at;
                if u - x > 0.72 {
                    break;
                }
                let apart = (u - x).hypot(w - z);
                report.overlaps += usize::from(apart < radius(*one) + radius(*other));
            }
            for (post, size) in OBSTACLES {
                let apart = (post[0] - x).hypot(post[1] - z);
                report.overlaps += usize::from(apart < radius(*one) + size);
            }
        }
        for (index, car) in city.cars.iter().enumerate() {
            let place = car.place();
            for (one, person) in city.people.iter().enumerate() {
                let [x, z] = [person.at[0] - place.at[0], person.at[1] - place.at[1]];
                if x * x + z * z < 36. {
                    report.hits += usize::from(gap(index, car, person.at) < radius(one));
                }
            }
            // Corners and middles of the other cars.
            for (other, next) in city.cars.iter().enumerate() {
                let there = next.place();
                let apart = (there.at[0] - place.at[0]).hypot(there.at[1] - place.at[1]);
                if other == index || apart > 12. {
                    continue;
                }
                let (sin, cos) = there.yaw.to_radians().sin_cos();
                for along in [-1., -0.5, 0., 0.5, 1.] {
                    for across in [-0.5, 0., 0.5] {
                        let along = along * cars::half(other);
                        let across = across * cars::width(other);
                        let at = [
                            there.at[0] + sin * along + cos * across,
                            there.at[1] - cos * along + sin * across,
                        ];
                        report.crashes += usize::from(gap(index, car, at) <= 0.);
                    }
                }
            }
            let (anchor, since) = &mut stops[index];
            *since += 1;
            if (place.at[0] - anchor[0]).hypot(place.at[1] - anchor[1]) > 1. {
                (*anchor, *since) = (place.at, 0);
            }
            report.parked = report.parked.max(*since);
            report.junctions += usize::from(rounds[index] != car.trips);
            rounds[index] = car.trips;
        }
        for (index, person) in city.people.iter().enumerate() {
            let (anchor, since, waited) = &mut anchors[index];
            if person.mode == Mode::Wait {
                *waited += 1;
                *since = 0;
                *anchor = person.at;
            } else {
                *waited = 0;
                *since += 1;
                walked = (walked.0 + f64::from(person.speed), walked.1 + 1);
            }
            if (person.at[0] - anchor[0]).hypot(person.at[1] - anchor[1]) > 1. {
                (*anchor, *since) = (person.at, 0);
            }
            report.still = report.still.max(*since);
            report.waited = report.waited.max(*waited);
            report.corners += usize::from(trips[index] != person.trips);
            trips[index] = person.trips;
        }
    }
    report.speed = (walked.0 / walked.1 as f64) as f32;
    println!(
        "{people} people, {cars} cars, seed {seed}, {} min: {} overlaps, {} hits, {} crashes, still {:.1} s, \
         waited {:.1} s, car stopped {:.1} s, {} corners, {} junctions, {:.2} m/s, \
         tick {:.3} ms, slowest {:.3} ms, state {} bytes",
        ticks / MINUTE,
        report.overlaps,
        report.hits,
        report.crashes,
        report.still as f32 / 60.,
        report.waited as f32 / 60.,
        report.parked as f32 / 60.,
        report.corners,
        report.junctions,
        report.speed,
        report.average,
        report.slowest,
        city.save().to_string().len(),
    );
    report
}

fn check(people: usize, cars: usize) {
    let minutes = std::env::var("CROSSWALK_CITY_MINUTES");
    let minutes: usize = minutes.map_or(3, |text| text.parse().expect("minutes"));
    let seed = std::env::var("CROSSWALK_CITY_SEED");
    let seed: u32 = seed.map_or(42, |text| text.parse().expect("a seed"));
    let report = run(people, cars, seed, minutes * MINUTE);
    assert_eq!(report.overlaps, 0, "people overlap");
    assert_eq!(report.hits, 0, "a car hits a person");
    assert_eq!(report.crashes, 0, "cars overlap");
    assert!(report.still < MINUTE, "a walker is stuck");
    assert!(report.waited < 2 * MINUTE, "a person never crosses");
    assert!(report.parked < 2 * MINUTE, "a car is stuck");
    assert!(report.speed > 0.9, "the crowd is jammed");
    assert!(report.corners > people * minutes, "too few corners passed");
    assert!(
        report.junctions > cars * minutes,
        "too few junctions passed"
    );
}

#[test]
fn few_people_and_few_cars() {
    check(100, 10);
}

#[test]
fn few_people_and_many_cars() {
    check(100, 70);
}

#[test]
fn many_people_and_few_cars() {
    check(1200, 10);
}

#[test]
fn many_people_and_many_cars() {
    check(1200, 70);
}
