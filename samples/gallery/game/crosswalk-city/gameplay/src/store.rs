//! Packs the agents into text. A module keeps no memory between ticks except its
//! state, a JSON object of at most 64 KiB, and numbers in JSON are long.

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Steps of a stored position in one meter. An `f32` holds each step exactly.
const STEPS: f32 = 131_072.;

#[derive(Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    pub fn byte(&mut self, value: u8) {
        self.0.push(value);
    }

    pub fn word(&mut self, value: u16) {
        self.0.extend(value.to_le_bytes());
    }

    /// A position that went through [`snap`].
    pub fn place(&mut self, value: f32) {
        let steps = ((value + 64.) * STEPS) as u32;
        self.0.extend(&steps.to_le_bytes()[..3]);
    }

    pub fn finish(mut self) -> String {
        while !self.0.len().is_multiple_of(3) {
            self.0.push(0);
        }
        let mut text = String::with_capacity(self.0.len() / 3 * 4);
        for group in self.0.as_chunks::<3>().0 {
            let bits = u32::from_be_bytes([0, group[0], group[1], group[2]]);
            for shift in [18, 12, 6, 0] {
                text.push(DIGITS[(bits >> shift) as usize & 63] as char);
            }
        }
        text
    }
}

/// Reads what [`Writer`] wrote. Damaged or missing text reads as zeros.
pub struct Reader {
    bytes: Vec<u8>,
    at: usize,
}

impl Reader {
    pub fn new(text: &str) -> Self {
        let digit = |c: u8| match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            _ => 63,
        };
        let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
        for group in text.as_bytes().as_chunks::<4>().0 {
            let bits = group
                .iter()
                .fold(0, |bits, c| bits << 6 | u32::from(digit(*c)));
            bytes.extend(&bits.to_be_bytes()[1..]);
        }
        Self { bytes, at: 0 }
    }

    pub fn byte(&mut self) -> u8 {
        let value = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        value
    }

    pub fn word(&mut self) -> u16 {
        u16::from_le_bytes([self.byte(), self.byte()])
    }

    pub fn place(&mut self) -> f32 {
        let steps = u32::from_le_bytes([self.byte(), self.byte(), self.byte(), 0]);
        steps as f32 / STEPS - 64.
    }
}

/// The nearest position from -64 to 64 that the state can hold.
pub fn snap(value: f32) -> f32 {
    ((value + 64.) * STEPS).round() / STEPS - 64.
}

/// A repeatable number for a choice of one agent.
pub fn pick(agent: usize, turn: u32) -> u32 {
    let mut hash = (agent as u32)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(turn.wrapping_mul(0x85eb_ca6b));
    hash = (hash ^ hash >> 15).wrapping_mul(0x2c1b_3c6d);
    hash = (hash ^ hash >> 12).wrapping_mul(0x297a_2d39);
    hash ^ hash >> 15
}

/// The same as a share from 0 to 1.
pub fn share(agent: usize, turn: u32) -> f32 {
    (pick(agent, turn) >> 8) as f32 / (1 << 24) as f32
}
