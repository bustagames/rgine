//! One automatic controller for each of the nine junctions. It knows only its own
//! clock and whether its junction is empty, and works on its own.

pub const JUNCTIONS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Cars on the street drive.
    Street,
    StreetClears,
    /// Cars on the avenue drive.
    Avenue,
    AvenueClears,
    /// People cross on all four sides. All cars wait.
    Walk,
    WalkClears,
}

const ORDER: [Phase; 6] = [
    Phase::Street,
    Phase::StreetClears,
    Phase::Avenue,
    Phase::AvenueClears,
    Phase::Walk,
    Phase::WalkClears,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signal {
    pub phase: Phase,
    /// Ticks since the phase began.
    pub time: u16,
}

impl Signal {
    /// Neighboring junctions start at different points of the cycle.
    pub fn start(junction: usize) -> Self {
        Self {
            phase: ORDER[(junction * 2 + 4) % 6],
            time: (junction * 47 % 180) as u16,
        }
    }

    pub fn load(phase: u64, time: u64) -> Self {
        Self {
            phase: ORDER[phase as usize % 6],
            time: time.min(9999) as u16,
        }
    }

    pub fn number(self) -> usize {
        self.phase as usize
    }

    /// `cars` and `people` say whether any are still inside the junction. A new
    /// side never starts before the last one has left.
    pub fn step(&mut self, cars: bool, people: bool) {
        self.time = (self.time + 1).min(9999);
        let done = match self.phase {
            Phase::Street | Phase::Avenue => self.time >= 480,
            Phase::Walk => self.time >= 540,
            Phase::StreetClears | Phase::AvenueClears => self.time >= 110 && !cars,
            Phase::WalkClears => self.time >= 60 && !people,
        };
        if done {
            self.phase = ORDER[(self.number() + 1) % 6];
            self.time = 0;
        }
    }

    pub fn cars_go(self, on_street: bool) -> bool {
        self.phase
            == if on_street {
                Phase::Street
            } else {
                Phase::Avenue
            }
    }

    pub fn people_go(self) -> bool {
        self.phase == Phase::Walk
    }
}
