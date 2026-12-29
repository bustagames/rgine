//! The whole city in one tick. Signals, cars and people only see what is around
//! them. There is no plan for the traffic as a whole.
use crate::{
    cars::{self, Car},
    people::{self, Person},
    signals::{JUNCTIONS, Signal},
    store::{Reader, Writer},
};
use rgine_module_api::{Value, json};

/// People that arrive in or leave the city in one tick, after a change.
const ARRIVALS: usize = 24;

pub struct City {
    pub clock: u64,
    pub signals: [Signal; JUNCTIONS],
    pub cars: Vec<Car>,
    pub people: Vec<Person>,
}

impl City {
    /// A city that is already busy. The seed decides where everybody starts.
    pub fn new(people: usize, cars: usize, seed: u32) -> Self {
        let mut city = Self {
            clock: 0,
            signals: std::array::from_fn(Signal::start),
            cars: Vec::new(),
            people: Vec::new(),
        };
        for round in 0..200 {
            city.populate(people, cars, seed.wrapping_add(round * 1000));
        }
        city
    }

    /// Move the numbers toward the wanted ones, where there is room.
    fn populate(&mut self, people: usize, cars: usize, turn: u32) {
        self.cars.truncate(cars);
        if self.cars.len() < cars {
            let mut places = (0..12).map(|attempt: u32| turn.wrapping_add(attempt * 131));
            places.any(|place| cars::spawn(&mut self.cars, place));
        }
        if self.people.len() > people {
            let left = self.people.len() - ARRIVALS.min(self.people.len() - people);
            self.people.truncate(left);
        } else if self.people.len() < people {
            let count = ARRIVALS.min(people - self.people.len());
            people::spawn(&mut self.people, count, turn);
        }
    }

    pub fn step(&mut self, people: usize, cars: usize) {
        self.clock += 1;
        self.populate(people, cars, self.clock as u32);
        let crossing = people::crossing(&self.people);
        let busy = cars::busy(&self.cars);
        for (junction, signal) in self.signals.iter_mut().enumerate() {
            signal.step(busy[junction], crossing[junction]);
        }
        cars::step(&mut self.cars, &self.signals, &crossing);
        people::step(&mut self.people, &self.signals, self.clock as usize);
    }

    pub fn save(&self) -> Value {
        let mut cars = Writer::default();
        self.cars.iter().for_each(|car| car.save(&mut cars));
        let mut people = Writer::default();
        self.people.iter().for_each(|one| one.save(&mut people));
        let signals = self
            .signals
            .map(|signal| [signal.number(), signal.time.into()]);
        json!({"clock":self.clock, "signals":signals,
            "cars":self.cars.len(), "carData":cars.finish(),
            "people":self.people.len(), "peopleData":people.finish()})
    }

    pub fn load(value: &Value) -> Self {
        let number = |value: &Value| value.as_u64().unwrap_or(0);
        let reader = |name: &str| Reader::new(value[name].as_str().unwrap_or(""));
        let (mut cars, mut people) = (reader("carData"), reader("peopleData"));
        Self {
            clock: number(&value["clock"]),
            signals: std::array::from_fn(|index| {
                let signal = &value["signals"][index];
                Signal::load(number(&signal[0]), number(&signal[1]))
            }),
            cars: (0..number(&value["cars"]).min(200))
                .map(|_| Car::load(&mut cars))
                .collect(),
            people: (0..number(&value["people"]).min(4000))
                .map(|_| Person::load(&mut people))
                .collect(),
        }
    }
}
