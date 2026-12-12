//! Set pieces (data/set_pieces.toml): short, staged battles for showing the game off. Each sets
//! out its own armies of the game's units (or plays a playtest scenario), gives them orders on
//! fixed ticks, fires strategic launches, and films it with a camera that moves along fixed keys,
//! cuts between shots, and can track an army as it moves. The simulation is deterministic and ticked in-process,
//! so a set piece looks the same on every machine and every run, and the frames between ticks
//! are drawn at fixed fractions of a tick. `--set-pieces <dir>` saves their frames, and
//! scripts/set_pieces.sh turns them into the README's animations.

use serde::Deserialize;

use sim_core::sim::grounds::Ground;
use sim_core::sim::playtest_scenarios::{Group, PlaytestScenario};

const SOURCE: &str = include_str!("../../../data/set_pieces.toml");

/// Ticks in a second of game time.
pub const TICKS_PER_SECOND: f64 = 10.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPiece {
    /// The folder its frames go in, and its animation's file name.
    pub name: String,
    /// What it shows, for the README's alt text.
    pub title: String,
    /// A playtest scenario to stage (data/scenarios.toml), or none for the armies below.
    pub scenario: Option<String>,
    /// Where it is fought, when it sets out its own armies: a bundled map's ground (data/maps,
    /// `sim::maps::bundled`), with its hills, water, trees and rocks, or else one of the
    /// playtest grounds, flat land unless it says.
    pub map: Option<String>,
    #[serde(default)]
    pub ground: Ground,
    /// Its own armies, laid out as a playtest scenario's are (data/scenarios.toml's header).
    #[serde(default)]
    pub blue: Vec<Group>,
    #[serde(default)]
    pub red: Vec<Group>,
    /// Orders on fixed ticks, in the order given.
    #[serde(default)]
    pub order: Vec<TimedOrder>,
    /// Strategic launches: Blue's launchers fire at a point on a tick.
    #[serde(default)]
    pub launch: Vec<Launch>,
    /// The first and last tick filmed.
    pub start: u32,
    pub end: u32,
    /// Spans of ticks, from the first to before the second, played but not filmed: a jump in
    /// time, as when a missile is a long while in the air. A camera cut on the span's end
    /// makes it read as a new shot.
    #[serde(default)]
    pub skip: Vec<[u32; 2]>,
    /// How fast the game plays in the animation: 1 is as fast as the game runs, 0.5 half as fast.
    #[serde(default = "one")]
    pub speed: f64,
    /// The camera's path, in tick order. Between keys it eases from one to the next.
    pub camera: Vec<CameraKey>,
}

/// Which side.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Blue,
    Red,
    /// For a camera to follow only: where the two sides are fighting, the middle of the units
    /// within reach of an enemy, or before they meet, the closest two.
    Fight,
}

/// What an order tells its units to do.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrderKind {
    Move,
    AttackMove,
    /// Fan out on the way in and strike across a front (`SimCommand::SpreadAttack`).
    SpreadAttack,
    /// A formation move: the group keeps its shape at the pace of its slowest.
    FormationMove,
    /// Loop through `at` and `via`.
    Patrol,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimedOrder {
    pub tick: u32,
    pub side: Side,
    /// Only that side's units of these kinds (data/units.toml's keys); all its mobile units if
    /// none.
    #[serde(default)]
    pub units: Vec<String>,
    pub kind: OrderKind,
    /// Where to, in world units.
    pub at: [i32; 2],
    /// A patrol's other points.
    #[serde(default)]
    pub via: Vec<[i32; 2]>,
    /// After what the units are already doing, rather than instead of it.
    #[serde(default)]
    pub queued: bool,
}

/// What a camera key keeps in view: one side's mobile units, or those of some kinds, at the
/// middle of where they are.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub side: Side,
    #[serde(default)]
    pub units: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub tick: u32,
    /// Where it lands, in world units.
    pub at: [i32; 2],
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CameraKey {
    pub tick: f64,
    /// The point the camera looks at, and how high above the ground it is, in world units. With
    /// `follow`, x and y are from the middle of what it follows.
    pub look_at: [f64; 3],
    /// Keeps these units in view, `look_at` from the middle of them.
    pub follow: Option<Follow>,
    /// The camera jumps to this key on its tick rather than easing to it from the last: a cut to
    /// a new shot.
    #[serde(default)]
    pub cut: bool,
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
        let skipped = |time: f64| self.skip.iter().any(|&[from, to]| (f64::from(from)..f64::from(to)).contains(&time));
        (0..count).map(|index| f64::from(self.start) + index as f64 * step).filter(|&time| !skipped(time)).collect()
    }

    /// Where the camera is at a game time, in ticks: on a key, or eased between the two either
    /// side of it, held at the first and last key outside them, and held on a key until the
    /// next one if that is a cut. `ground` gives the point on the ground a key looks at: its own
    /// `look_at`, or that from the middle of what it follows. Returns that point, the altitude,
    /// the yaw, and the pitch.
    pub fn camera_at(&self, tick: f64, ground: impl Fn(&CameraKey) -> [f64; 2]) -> ([f64; 2], f64, f64, Option<f64>) {
        let keys = &self.camera;
        let still = |key: &CameraKey| (ground(key), key.look_at[2], key.yaw.rem_euclid(360.0), key.pitch);
        let Some(next) = keys.iter().position(|key| key.tick > tick) else {
            return still(keys.last().expect("a set piece has a camera key"));
        };
        if next == 0 || keys[next].cut {
            return still(&keys[next.saturating_sub(1)]);
        }
        let (from, to) = (&keys[next - 1], &keys[next]);
        let linear = ((tick - from.tick) / (to.tick - from.tick)).clamp(0.0, 1.0);
        let t = linear * linear * (3.0 - 2.0 * linear);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        let (a, b) = (ground(from), ground(to));
        // Altitude eases in proportion, as zooming does, so a long climb doesn't rush at the start.
        let altitude = (from.look_at[2].ln() + (to.look_at[2].ln() - from.look_at[2].ln()) * t).exp();
        // The shorter way round.
        let turn = (to.yaw - from.yaw + 540.0).rem_euclid(360.0) - 180.0;
        let pitch = match (from.pitch, to.pitch) {
            (Some(a), Some(b)) => Some(mix(a, b)),
            (one, other) => one.or(other),
        };
        ([mix(a[0], b[0]), mix(a[1], b[1])], altitude, (from.yaw + turn * t).rem_euclid(360.0), pitch)
    }

    /// The playtest scenario it plays: the one it names, or one made of its own armies.
    pub fn playtest(&self) -> Option<PlaytestScenario> {
        match &self.scenario {
            Some(id) => sim_core::sim::playtest_scenarios::find(id),
            None => Some(PlaytestScenario {
                id: format!("set_piece_{}", self.name),
                title: self.title.clone(),
                // Only the scenarios page reads a theme; a set piece is filed by its ground.
                theme: match self.ground {
                    sim_core::sim::grounds::Ground::Land | sim_core::sim::grounds::Ground::Hills => sim_core::sim::playtest_scenarios::Theme::Land,
                    sim_core::sim::grounds::Ground::Water => sim_core::sim::playtest_scenarios::Theme::Navy,
                    sim_core::sim::grounds::Ground::Shore => sim_core::sim::playtest_scenarios::Theme::Coast,
                },
                shows: self.title.clone(),
                to_try: String::new(),
                ground: self.ground,
                tier: None,
                target: None,
                blue_over_red: None,
                blue: self.blue.clone(),
                red: self.red.clone(),
            }),
        }
    }

    /// The bundled map it is fought on, if any.
    pub fn map_data(&self) -> Option<sim_core::sim::scenario::MapData> {
        self.map.as_deref().and_then(sim_core::sim::maps::bundled)
    }

    /// Its world, with its armies set out and any opening orders a scenario gives Red, fog of
    /// war off.
    pub fn scenario(&self, seed: u64) -> Option<sim_core::sim::scenario::Scenario> {
        let playtest = self.playtest()?;
        let Some(map) = self.map_data() else {
            return Some(playtest.build(seed, false));
        };
        use sim_core::sim::config::SimConfig;
        let config = SimConfig { map_units: map.map_units, friendly_fire: true, fog_of_war: false, ..SimConfig::default() };
        let terrain = sim_core::sim::terrain::Terrain::from_heights(map.map_units, map.heights.clone(), &map.blocked, map.water_level);
        let mut world = sim_core::sim::world::SimWorld::with_terrain(config, seed, terrain);
        world.deposits.clone_from(&map.deposits);
        world.vents.clone_from(&map.vents);
        sim_core::sim::scenario::spawn_map_scenery(&mut world, &map);
        Some(playtest.stage(world))
    }

    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let name = &self.name;
        match (&self.scenario, self.blue.is_empty() && self.red.is_empty()) {
            (Some(id), true) if sim_core::sim::playtest_scenarios::find(id).is_none() => problems.push(format!("{name}: no scenario {id}")),
            (Some(_), false) => problems.push(format!("{name}: a scenario or its own armies, not both")),
            (None, true) => problems.push(format!("{name}: no scenario and no armies")),
            _ => {}
        }
        if self.map.is_some() && self.map_data().is_none() {
            problems.push(format!("{name}: no map {}", self.map.as_deref().unwrap_or_default()));
        }
        if self.map.is_some() && self.scenario.is_some() {
            problems.push(format!("{name}: a map is for its own armies, not a scenario"));
        }
        if let Some(playtest) = self.playtest().filter(|_| self.scenario.is_none()) {
            let db = sim_core::sim::blueprints::BlueprintDb::standard();
            // On a map, the playtest ground's rule for where blocks may stand does not apply:
            // the test below checks each unit against the map itself.
            let ground_rule = |problem: &String| self.map.is_some() && problem.contains("stands where it cannot");
            problems.extend(playtest.problems(&db).into_iter().filter(|problem| !ground_rule(problem)).map(|problem| format!("{name}: {problem}")));
            let known = |key: &String| db.find(key).is_some();
            for key in self.order.iter().flat_map(|order| &order.units).chain(self.camera.iter().filter_map(|key| key.follow.as_ref()).flat_map(|follow| &follow.units)) {
                if !known(key) {
                    problems.push(format!("{name}: no unit {key}"));
                }
            }
        }
        if self.order.iter().any(|order| order.side == Side::Fight) {
            problems.push(format!("{name}: orders are for blue or red, not fight"));
        }
        if self.order.iter().any(|order| order.tick >= self.end) {
            problems.push(format!("{name}: an order after the end"));
        }
        if self.camera.first().is_some_and(|key| key.cut) {
            problems.push(format!("{name}: the first camera key cannot be a cut"));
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
        if self.skip.iter().any(|&[from, to]| from >= to || from <= self.start || to >= self.end) {
            problems.push(format!("{name}: a skip must run forwards, inside the start and end"));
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

    /// Every unit of every set piece stands where it can, on the map's own ground, and none
    /// is lost on the way in: as many units stand as the file sets out.
    #[test]
    fn every_unit_stands_where_it_can() {
        use sim_core::sim::components::{Position, UnitStats};
        for piece in all() {
            // Each block's units on ground they can stand on, checked before they are set out,
            // which would panic.
            if let Some(map) = piece.map_data() {
                let terrain = sim_core::sim::terrain::Terrain::from_heights(map.map_units, map.heights.clone(), &map.blocked, map.water_level);
                let db = sim_core::sim::blueprints::BlueprintDb::standard();
                for (team, groups) in [(sim_core::sim::components::Team::Blue, &piece.blue), (sim_core::sim::components::Team::Red, &piece.red)] {
                    for group in groups.iter().filter(|group| group.at.is_some()) {
                        let class = db.get(db.id(&group.unit)).move_class();
                        let bad: Vec<(i32, i32)> = sim_core::sim::playtest_scenarios::block_points(&db, group, team)
                            .into_iter()
                            .filter(|&(x, y)| !terrain.passable_for(class, sim_core::math::fp::Vec2Fp::new(sim_core::math::fp::fp_int(x), sim_core::math::fp::fp_int(y))))
                            .collect();
                        assert!(bad.is_empty(), "{}: {} cannot stand at {bad:?}", piece.name, group.unit);
                    }
                }
            }
            let scenario = piece.scenario(1).expect("it builds");
            let world = &scenario.world;
            if piece.scenario.is_none() {
                let wanted: u32 = piece.blue.iter().chain(&piece.red).map(|group| group.count).sum();
                assert_eq!(world.units.len() as u32, wanted, "{}: a unit was not set out", piece.name);
            }
            for &(id, entity) in &world.units {
                let stats = world.ecs.get::<&UnitStats>(entity).expect("units have stats");
                if stats.is_structure {
                    continue;
                }
                let at = world.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
                assert!(world.terrain.passable_for(stats.move_class, at), "{}: {id:?} ({:?}) at {}, {} cannot stand there", piece.name, stats.move_class, at.x, at.y);
            }
        }
    }

    fn piece(keys: Vec<CameraKey>) -> SetPiece {
        SetPiece { name: "test".into(), title: String::new(), scenario: Some("t3_combined_arms".into()), map: None, ground: Ground::Land, blue: Vec::new(), red: Vec::new(), order: Vec::new(), launch: Vec::new(), start: 10, end: 30, skip: Vec::new(), speed: 0.5, camera: keys }
    }

    fn key(tick: f64, x: f64, altitude: f64, yaw: f64) -> CameraKey {
        CameraKey { tick, look_at: [x, 0.0, altitude], follow: None, cut: false, yaw, pitch: None }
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
    fn skipped_ticks_are_not_filmed() {
        let mut piece = piece(vec![key(0.0, 0.0, 100.0, 0.0)]);
        piece.skip = vec![[15, 25]];
        let ticks = piece.frame_ticks(20.0);
        assert_eq!(ticks.len(), 41, "a span of 10 ticks of 20 left out: {ticks:?}");
        assert!(ticks.iter().all(|&tick| !(15.0..25.0).contains(&tick)));
        assert!(ticks.contains(&14.75) && ticks.contains(&25.0));
        assert!(piece.problems().is_empty(), "{:?}", piece.problems());
        piece.skip = vec![[25, 15]];
        assert!(!piece.problems().is_empty());
    }

    fn own(key: &CameraKey) -> [f64; 2] {
        [key.look_at[0], key.look_at[1]]
    }

    #[test]
    fn the_camera_eases_between_keys_and_holds_outside_them() {
        let piece = piece(vec![key(10.0, 0.0, 100.0, 350.0), key(20.0, 100.0, 400.0, 10.0)]);
        assert_eq!(piece.camera_at(5.0, own).0, [0.0, 0.0]);
        assert_eq!(piece.camera_at(25.0, own).1, 400.0);
        let (ground, altitude, yaw, _) = piece.camera_at(15.0, own);
        assert!((ground[0] - 50.0).abs() < 1e-9);
        assert!((altitude - 200.0).abs() < 1e-9, "altitude eases in proportion: {altitude}");
        assert!(yaw.abs() < 1e-9 || (yaw - 360.0).abs() < 1e-9, "turns the short way through north: {yaw}");
        assert!(piece.camera_at(11.0, own).0[0] < 10.0, "starts slowly");
    }

    #[test]
    fn a_cut_holds_the_last_shot_then_jumps() {
        let mut cut = key(20.0, 100.0, 400.0, 0.0);
        cut.cut = true;
        let piece = piece(vec![key(10.0, 0.0, 100.0, 0.0), cut, key(30.0, 200.0, 400.0, 0.0)]);
        assert_eq!(piece.camera_at(19.9, own).0, [0.0, 0.0]);
        assert_eq!(piece.camera_at(20.0, own).0, [100.0, 0.0]);
        assert!((piece.camera_at(25.0, own).0[0] - 150.0).abs() < 1e-9);
    }
}
