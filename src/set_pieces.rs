//! Set pieces (data/set_pieces.toml): short, staged moments of the game for showing it off, each
//! a playtest scenario played with both sides fighting, any strategic launches on fixed ticks, and
//! a camera that moves along fixed keys. The simulation is deterministic and ticked in-process,
//! so a set piece looks the same on every machine and every run, and the frames between ticks
//! are drawn at fixed fractions of a tick. `--set-pieces <dir>` saves their frames, and
//! scripts/set_pieces.sh turns them into the README's animations.

use serde::Deserialize;

const SOURCE: &str = include_str!("../data/set_pieces.toml");

/// Ticks in a second of game time.
pub const TICKS_PER_SECOND: f64 = 10.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPiece {
    /// The folder its frames go in, and its animation's file name.
    pub name: String,
    /// What it shows, for the README's alt text.
    pub title: String,
    /// The playtest scenario it stages (data/scenarios.toml).
    pub scenario: String,
    /// Blue attack-moves at Red's start from the first tick, as well as Red following its own
    /// opening orders, so that both sides fight. False leaves Blue as the scenario has it: idle.
    #[serde(default)]
    pub blue_attacks: bool,
    /// Strategic launches: Blue's launchers fire at a point on a tick.
    #[serde(default)]
    pub launch: Vec<Launch>,
    /// The first and last tick filmed.
    pub start: u32,
    pub end: u32,
    /// How fast the game plays in the animation: 1 is as fast as the game runs, 0.5 half as fast.
    #[serde(default = "one")]
    pub speed: f64,
    /// The camera's path, in tick order. Between keys it eases from one to the next.
    pub camera: Vec<CameraKey>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub tick: u32,
    /// Where it lands, in world units.
    pub at: [i32; 2],
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CameraKey {
    pub tick: f64,
    /// The point the camera looks at, and how high above the ground it is, in world units.
    pub look_at: [f64; 3],
    /// Which way it looks, in degrees clockwise from north, seen from above.
    #[serde(default)]
    pub yaw: f64,
    /// How steeply it looks down, in degrees; the game's tilt for the altitude if not given.
    pub pitch: Option<f64>,
}

const fn one() -> f64 {
    1.0
}

#[derive(Deserialize)]
struct File {
    piece: Vec<SetPiece>,
}

/// Every set piece, in the file's order. Panics if the file is malformed, which a test checks.
pub fn all() -> Vec<SetPiece> {
    toml::from_str::<File>(SOURCE).expect("data/set_pieces.toml parses").piece
}

impl SetPiece {
    /// The game times of its frames, in ticks, at `fps` frames a second of animation: from its
    /// start to its end, every `speed / fps` seconds of game time.
    pub fn frame_ticks(&self, fps: f64) -> Vec<f64> {
        let step = self.speed * TICKS_PER_SECOND / fps.max(0.01);
        let span = f64::from(self.end.saturating_sub(self.start));
        let count = (span / step).floor() as usize + 1;
        (0..count).map(|index| f64::from(self.start) + index as f64 * step).collect()
    }

    /// Where the camera is at a game time, in ticks: on a key, or eased between the two either
    /// side of it, and held at the first and last key outside them.
    pub fn camera_at(&self, tick: f64) -> CameraKey {
        let keys = &self.camera;
        let first = keys[0];
        let Some(next) = keys.iter().position(|key| key.tick > tick) else {
            return *keys.last().expect("a set piece has a camera key");
        };
        if next == 0 {
            return first;
        }
        let (from, to) = (keys[next - 1], keys[next]);
        let linear = ((tick - from.tick) / (to.tick - from.tick)).clamp(0.0, 1.0);
        let t = linear * linear * (3.0 - 2.0 * linear);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        // Altitude eases in proportion, as zooming does, so a long climb doesn't rush at the start.
        let altitude = (from.look_at[2].ln() + (to.look_at[2].ln() - from.look_at[2].ln()) * t).exp();
        // The shorter way round.
        let turn = (to.yaw - from.yaw + 540.0).rem_euclid(360.0) - 180.0;
        CameraKey {
            tick,
            look_at: [mix(from.look_at[0], to.look_at[0]), mix(from.look_at[1], to.look_at[1]), altitude],
            yaw: (from.yaw + turn * t).rem_euclid(360.0),
            pitch: match (from.pitch, to.pitch) {
                (Some(a), Some(b)) => Some(mix(a, b)),
                (one, other) => one.or(other),
            },
        }
    }

    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let name = &self.name;
        if crate::sim::playtest_scenarios::find(&self.scenario).is_none() {
            problems.push(format!("{name}: no scenario {}", self.scenario));
        }
        if self.end <= self.start {
            problems.push(format!("{name}: ends before it starts"));
        }
        if !(0.05..=4.0).contains(&self.speed) {
            problems.push(format!("{name}: speed {} is out of 0.05 to 4", self.speed));
        }
        if self.camera.is_empty() {
            problems.push(format!("{name}: no camera keys"));
        }
        if self.camera.windows(2).any(|pair| pair[1].tick <= pair[0].tick) {
            problems.push(format!("{name}: camera keys out of tick order"));
        }
        if self.camera.iter().any(|key| key.look_at[2] <= 0.0) {
            problems.push(format!("{name}: a camera key at or below the ground"));
        }
        if self.launch.iter().any(|launch| launch.tick >= self.end) {
            problems.push(format!("{name}: a launch after the end"));
        }
        if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            problems.push(format!("{name}: names are lower-case letters, digits and _"));
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_piece_is_well_formed() {
        let pieces = all();
        assert!(!pieces.is_empty());
        let problems: Vec<String> = pieces.iter().flat_map(SetPiece::problems).collect();
        assert!(problems.is_empty(), "{problems:#?}");
        for (index, piece) in pieces.iter().enumerate() {
            assert!(pieces[..index].iter().all(|other| other.name != piece.name), "{} twice", piece.name);
        }
    }

    fn piece(keys: Vec<CameraKey>) -> SetPiece {
        SetPiece { name: "test".into(), title: String::new(), scenario: "t3_combined_arms".into(), blue_attacks: false, launch: Vec::new(), start: 10, end: 30, speed: 0.5, camera: keys }
    }

    fn key(tick: f64, x: f64, altitude: f64, yaw: f64) -> CameraKey {
        CameraKey { tick, look_at: [x, 0.0, altitude], yaw, pitch: None }
    }

    #[test]
    fn frames_step_by_speed_over_fps() {
        let ticks = piece(vec![key(0.0, 0.0, 100.0, 0.0)]).frame_ticks(20.0);
        // Half speed at 20 frames a second is a quarter of a tick a frame: 20 ticks, 81 frames.
        assert_eq!(ticks.len(), 81);
        assert_eq!(ticks[1] - ticks[0], 0.25);
        assert_eq!(*ticks.last().unwrap(), 30.0);
    }

    #[test]
    fn the_camera_eases_between_keys_and_holds_outside_them() {
        let piece = piece(vec![key(10.0, 0.0, 100.0, 350.0), key(20.0, 100.0, 400.0, 10.0)]);
        assert_eq!(piece.camera_at(5.0).look_at, [0.0, 0.0, 100.0]);
        assert_eq!(piece.camera_at(25.0).look_at, [100.0, 0.0, 400.0]);
        let middle = piece.camera_at(15.0);
        assert!((middle.look_at[0] - 50.0).abs() < 1e-9);
        assert!((middle.look_at[2] - 200.0).abs() < 1e-9, "altitude eases in proportion: {}", middle.look_at[2]);
        assert!(middle.yaw.abs() < 1e-9 || (middle.yaw - 360.0).abs() < 1e-9, "turns the short way through north: {}", middle.yaw);
        assert!(piece.camera_at(11.0).look_at[0] < 10.0, "starts slowly");
    }
}
