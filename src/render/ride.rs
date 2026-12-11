//! How a vehicle on tracks or wheels sits on the ground as it drives: its hull lies along the
//! slope under it, squats back as it speeds up and dips as it brakes, leans out of turns, and
//! rocks back from its own gun's shots, all on one small spring, so that it settles rather than
//! snaps. Its tracks crawl at the speed it drives, each side at its own while it turns.
//!
//! Drawing only: all of it comes from how the unit moved between frames and from the ground,
//! never from or into the simulation.

/// How often a hull rocks on its spring, a second, for a vehicle `REFERENCE_LENGTH` long: a
/// longer one rocks more slowly, by the square root of its length.
const SPRING_HZ: f32 = 1.6;
const REFERENCE_LENGTH: f32 = 20.0;
/// How quickly the rocking dies away: 1 would settle without overshooting.
const DAMPING: f32 = 0.45;
/// How long, in seconds, over which a hull's speed and turning are smoothed, so that the
/// simulation's steps from tick to tick do not jolt it.
const SMOOTHING_SECONDS: f64 = 0.25;
/// How far a hull pitches back for each world unit a second per second it speeds up, and
/// leans out for each world unit a second per second it is pulled into a turn, in radians;
/// and the most either may come to.
const SQUAT: f64 = 0.0009;
const LEAN: f64 = 0.0007;
const MOST_SWAY: f64 = 0.06;
/// How hard a gun's shot kicks its hull, in radians a second of rocking, scaled by how heavy
/// its shells are drawn (`UnitLook::shot_scale`).
const KICK: f32 = 0.55;
/// A hull this far above the ground, in world units, is not on it (it is being carried, or
/// is on a factory's floor) and does not lie along the slope.
const OFF_THE_GROUND: f64 = 4.0;
/// Track links along a vehicle's whole length.
pub const LINKS: f32 = 14.0;
/// How far out either side its tracks run, as a share of its length.
const TRACK_SPREAD: f64 = 0.3;
/// The longest step a frame may take, in seconds: after a pause or a jump the spring starts
/// from where it was, rather than flying off.
const LONGEST_STEP: f64 = 0.1;
/// The spring is worked through in steps of at most this many seconds.
const SPRING_STEP: f32 = 1.0 / 120.0;

/// How a ship rides the swell: how often it rocks, a second, for one `SHIP_REFERENCE_LENGTH`
/// long, and how gently it settles; how much more it rolls than the water's slope across it,
/// as ships do, being narrow; how far its bow lifts at speed, in radians for each world unit
/// a second, and the most; how far it heels out of a turn; and how hard its own broadside
/// heels it.
const SHIP_HZ: f32 = 0.55;
const SHIP_REFERENCE_LENGTH: f32 = 40.0;
const SHIP_DAMPING: f32 = 0.45;
const SHIP_ROLL_GAIN: f32 = 1.2;
const BOW_LIFT: f64 = 0.0012;
const MOST_BOW_LIFT: f64 = 0.04;
const SHIP_HEEL: f64 = 0.0012;
const SHIP_KICK: f32 = 0.5;
/// How much harder a hovercraft leans into its turns than a vehicle leans out of them.
const HOVER_LEAN: f32 = 1.5;
/// How far a hovercraft bobs on its cushion, in world units either way, and how often, a second.
pub const HOVER_BOB: f64 = 0.5;
pub const HOVER_BOB_HZ: f64 = 0.8;
/// How a Directorate vehicle floats on its field (`Motion::ride`): lifted clear of the ground
/// and bobbing about that, as shares of its drawn length, how often it bobs, a second, and how
/// far it drifts off level, in radians either way, nose and side each at its own slow beat.
pub const GLIDE_LIFT: f64 = 0.05;
pub const GLIDE_BOB: f64 = 0.025;
pub const GLIDE_BOB_HZ: f64 = 0.45;
pub const GLIDE_DRIFT: f64 = 0.02;
pub const GLIDE_DRIFT_HZ: [f64; 2] = [0.23, 0.17];
/// How far a submarine tips its nose to dive or surface, at most, in radians.
const MOST_DIVE: f64 = 0.3;

/// The long swells on the water, as the water shader draws them (`swell_slope` in
/// shaders.wgsl, whose trains these must match): direction east and north, length in world
/// units, and steepness.
const SWELL_TRAINS: [[f64; 4]; 4] = [[0.83, 0.55, 95.0, 0.07], [0.37, 0.93, 61.0, 0.06], [0.98, -0.20, 38.0, 0.05], [-0.45, 0.89, 24.0, 0.04]];

/// How high the swell lifts the water at a point, in world units, at `time` on the waves'
/// clock: the height whose slope the water shader lights.
pub fn swell_height(at: [f64; 2], time: f64) -> f64 {
    SWELL_TRAINS
        .iter()
        .map(|&[east, north, length, steepness]| {
            let wavenumber = std::f64::consts::TAU / length;
            let speed = (9.8 * wavenumber).sqrt();
            let phase = (east * at[0] + north * at[1]) * wavenumber - speed * time;
            steepness / wavenumber * phase.sin()
        })
        .sum()
}

/// An angle on a spring, in radians, and how fast it is changing.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
struct Spring {
    angle: f32,
    rate: f32,
}

impl Spring {
    fn step(&mut self, target: f32, hz: f32, damping: f32, seconds: f32) {
        let omega = hz * std::f32::consts::TAU;
        let mut left = seconds;
        while left > 0.0 {
            let step = left.min(SPRING_STEP);
            self.rate += (omega * omega * (target - self.angle) - 2.0 * damping * omega * self.rate) * step;
            self.angle += self.rate * step;
            left -= step;
        }
    }
}

/// How one vehicle's hull is riding, kept from frame to frame.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Ride {
    at: [f64; 3],
    heading: [f32; 2],
    time: f64,
    /// Smoothed speed forward, in world units a second, and turning, in radians a second,
    /// anticlockwise from above.
    speed: f64,
    turning: f64,
    pitch: Spring,
    roll: Spring,
    /// When the latest shot it has been kicked by was fired.
    shot: f64,
    /// How far each track, left and right, has crawled, in links.
    treads: [f64; 2],
    /// Smoothed climb, in world units a second, for a submarine's dive.
    climb: f64,
    /// How high the water has lifted it.
    heave: f64,
}

/// How a hull is drawn this frame: tipped back by `pitch` (nose up), over by `roll` (right
/// side up), in radians, lifted by `heave` in world units, and how far each track has
/// crawled, in links.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Seat {
    pub pitch: f32,
    pub roll: f32,
    pub heave: f32,
    pub treads: [f32; 2],
}

/// What a vehicle's hull rides on this frame.
#[derive(Copy, Clone, Debug)]
pub struct Footing {
    /// Where it is, its middle, and which way its hull faces.
    pub at: [f64; 3],
    pub heading: [f32; 2],
    /// How long it is drawn, in world units.
    pub length: f32,
    /// The slope under it, as heights of the ground ahead of and behind its middle and to its
    /// right and left, half its length and its tracks' spread out; or none, off the map.
    pub ground: Option<[f64; 4]>,
    /// The height of the bottom of its hull.
    pub bottom: f64,
    /// Its latest shot: when, which way, and how heavy its shells are drawn.
    pub shot: Option<(f64, [f32; 2], f32)>,
    /// Whether it floats, rolling on the swell (`ground` is then the water's height there),
    /// rather than riding the ground on tracks or wheels.
    pub afloat: bool,
    /// Whether it rides a cushion of air, leaning into its turns rather than out of them.
    pub hovers: bool,
}

/// Where to sample the ground for a vehicle: ahead, behind, right, and left of its middle.
pub fn ground_points(at: [f64; 3], heading: [f32; 2], length: f32) -> [[f64; 2]; 4] {
    let [x, y] = heading.map(f64::from);
    let (along, across) = (f64::from(length) * 0.5, f64::from(length) * TRACK_SPREAD);
    [[at[0] + x * along, at[1] + y * along], [at[0] - x * along, at[1] - y * along], [at[0] + y * across, at[1] - x * across], [at[0] - y * across, at[1] + x * across]]
}

impl Ride {
    pub fn new(footing: &Footing, time: f64) -> Self {
        let (pitch, roll) = slope(footing);
        Self {
            at: footing.at,
            heading: footing.heading,
            time,
            speed: 0.0,
            turning: 0.0,
            pitch: Spring { angle: pitch, rate: 0.0 },
            roll: Spring { angle: roll, rate: 0.0 },
            shot: footing.shot.map_or(f64::MIN, |(at, _, _)| at),
            treads: [0.0; 2],
            climb: 0.0,
            heave: 0.0,
        }
    }

    /// Moves the ride on to `time`, with the vehicle at `footing`.
    pub fn update(&mut self, footing: &Footing, time: f64) -> Seat {
        let seconds = (time - self.time).clamp(0.0, LONGEST_STEP);
        self.time = time;
        let length = f64::from(footing.length.max(1.0));
        let moved = [footing.at[0] - self.at[0], footing.at[1] - self.at[1]];
        let risen = footing.at[2] - self.at[2];
        let jumped = moved[0].hypot(moved[1]) > length * 4.0;
        let [x, y] = footing.heading.map(f64::from);
        let forward = moved[0] * x + moved[1] * y;
        let [before_x, before_y] = self.heading.map(f64::from);
        let turned = (before_x * y - before_y * x).atan2(before_x * x + before_y * y);
        self.at = footing.at;
        self.heading = footing.heading;
        if seconds > 0.0 && !jumped {
            // Each track crawls as far as its side of the hull went.
            let spread = length * TRACK_SPREAD;
            let link = length / f64::from(LINKS);
            self.treads[0] = (self.treads[0] + (forward - turned * spread) / link).rem_euclid(1.0);
            self.treads[1] = (self.treads[1] + (forward + turned * spread) / link).rem_euclid(1.0);
            let share = (seconds / SMOOTHING_SECONDS).min(1.0);
            let speed = self.speed + (forward / seconds - self.speed) * share;
            let accel = (speed - self.speed) / seconds;
            self.speed = speed;
            self.turning += (turned / seconds - self.turning) * share;
            self.climb += (risen / seconds - self.climb) * share;
            let (slope_pitch, slope_roll) = slope(footing);
            // Squat back when speeding up, and lean out of a turn: a turn to the left throws
            // the hull's right side down. A ship's bow lifts with its speed, and a submarine
            // tips its nose the way it dives or rises.
            let squat = if footing.afloat {
                (self.speed * BOW_LIFT).clamp(-MOST_BOW_LIFT, MOST_BOW_LIFT) + self.climb.atan2(self.speed.abs().max(1.0)).clamp(-MOST_DIVE, MOST_DIVE)
            } else {
                (accel * SQUAT).clamp(-MOST_SWAY, MOST_SWAY)
            } as f32;
            let heel = if footing.afloat { SHIP_HEEL } else { LEAN };
            let lean = (-self.speed * self.turning * heel).clamp(-MOST_SWAY, MOST_SWAY) as f32;
            let lean = if footing.hovers { -lean * HOVER_LEAN } else { lean };
            let kick = if footing.afloat { KICK * SHIP_KICK } else { KICK };
            if let Some((at, aim, weight)) = footing.shot.filter(|(at, _, _)| *at > self.shot) {
                self.shot = at;
                // Rocked away from the way the gun fired.
                let ahead = aim[0] * footing.heading[0] + aim[1] * footing.heading[1];
                let right = aim[0] * footing.heading[1] - aim[1] * footing.heading[0];
                self.pitch.rate += kick * weight * ahead;
                self.roll.rate += kick * weight * right;
            }
            let (hz, damping) = if footing.afloat {
                (SHIP_HZ * (SHIP_REFERENCE_LENGTH / footing.length.max(1.0)).sqrt(), SHIP_DAMPING)
            } else {
                (SPRING_HZ * (REFERENCE_LENGTH / footing.length.max(1.0)).sqrt(), DAMPING)
            };
            self.pitch.step(slope_pitch + squat, hz, damping, seconds as f32);
            self.roll.step(slope_roll + lean, hz, damping, seconds as f32);
            // Afloat, it rises and falls with the water under it, a little behind it.
            if footing.afloat {
                let under = footing.ground.map_or(0.0, |heights| heights.iter().sum::<f64>() * 0.25);
                self.heave += (under - self.heave) * (seconds / 0.4).min(1.0);
            }
        }
        Seat { pitch: self.pitch.angle, roll: self.roll.angle, heave: self.heave as f32, treads: self.treads.map(|tread| tread as f32) }
    }
}

/// The pitch and roll that lay a hull along the ground under it.
fn slope(footing: &Footing) -> (f32, f32) {
    let Some([ahead, behind, right, left]) = footing.ground else {
        return (0.0, 0.0);
    };
    let under = (ahead + behind + right + left) * 0.25;
    if !footing.afloat && footing.bottom - under > OFF_THE_GROUND {
        return (0.0, 0.0);
    }
    let length = f64::from(footing.length.max(1.0));
    let roll = ((right - left) / (length * TRACK_SPREAD * 2.0)).atan() as f32;
    (((ahead - behind) / length).atan() as f32, if footing.afloat { roll * SHIP_ROLL_GAIN } else { roll })
}

/// How far an aircraft banks for each world unit a second per second it is pulled sideways
/// into a turn, as the tangent of the angle: a fighter turning hard rolls to about 40 degrees.
const BANK_PULL: f64 = 1.0 / 450.0;
/// The steepest an aircraft banks or pitches, in radians.
const MOST_BANK: f64 = 0.9;
const MOST_PITCH: f64 = 0.35;
/// How far a gunship tips its nose down at full speed, and back for each world unit a second
/// per second it slows, in radians, as it flares to stop.
const GUNSHIP_TIP: f64 = 0.22;
const GUNSHIP_FLARE: f64 = 0.004;
/// How quickly an aircraft rolls and pitches to where it is going, a second, and how gently.
const FLIGHT_HZ: f32 = 1.4;
const FLIGHT_DAMPING: f32 = 0.85;
/// Below this height above the ground, in world units, an aircraft is landing or landed and
/// levels out, fully at the ground.
const LEVEL_BELOW: f64 = 12.0;

/// How one aircraft is flying, kept from frame to frame.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Flight {
    at: [f64; 3],
    heading: [f32; 2],
    time: f64,
    /// Smoothed speed along the ground and climb, in world units a second, and turning, in
    /// radians a second, anticlockwise from above.
    speed: f64,
    climb: f64,
    turning: f64,
    /// The highest speed seen, for a gunship's tip.
    fastest: f64,
    bank: Spring,
    pitch: Spring,
}

/// What an aircraft is doing this frame.
#[derive(Copy, Clone, Debug)]
pub struct Aloft {
    pub at: [f64; 3],
    pub heading: [f32; 2],
    /// How high it is above the ground under it, or none off the map.
    pub height: Option<f64>,
    /// Whether it hangs in the air to fight, as a gunship does, rather than flying through.
    pub hangs: bool,
}

/// How an aircraft is drawn this frame: rolled by `bank` (right wing down), nose up by
/// `pitch`, in radians.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Attitude {
    pub bank: f32,
    pub pitch: f32,
}

impl Flight {
    pub fn new(aloft: &Aloft, time: f64) -> Self {
        Self { at: aloft.at, heading: aloft.heading, time, speed: 0.0, climb: 0.0, turning: 0.0, fastest: 1.0, bank: Spring::default(), pitch: Spring::default() }
    }

    pub fn update(&mut self, aloft: &Aloft, time: f64) -> Attitude {
        let seconds = (time - self.time).clamp(0.0, LONGEST_STEP);
        self.time = time;
        let moved: [f64; 3] = std::array::from_fn(|axis| aloft.at[axis] - self.at[axis]);
        let jumped = moved[0].hypot(moved[1]) > 2_000.0 * LONGEST_STEP;
        let [x, y] = aloft.heading.map(f64::from);
        let [before_x, before_y] = self.heading.map(f64::from);
        let turned = (before_x * y - before_y * x).atan2(before_x * x + before_y * y);
        self.at = aloft.at;
        self.heading = aloft.heading;
        if seconds <= 0.0 || jumped {
            return Attitude { bank: self.bank.angle, pitch: self.pitch.angle };
        }
        let share = (seconds / SMOOTHING_SECONDS).min(1.0);
        let speed = self.speed + ((moved[0] * x + moved[1] * y) / seconds - self.speed) * share;
        let accel = (speed - self.speed) / seconds;
        self.speed = speed;
        self.fastest = self.fastest.max(speed.abs());
        self.climb += (moved[2] / seconds - self.climb) * share;
        self.turning += (turned / seconds - self.turning) * share;
        // Level on the ground and as it lands.
        let aloft_share = aloft.height.map_or(1.0, |height| (height / LEVEL_BELOW).clamp(0.0, 1.0));
        // Into a turn: one to the left drops the left wing, which is a negative bank.
        let bank = -(self.speed.abs() * self.turning * BANK_PULL).atan().clamp(-MOST_BANK, MOST_BANK);
        let pitch = if aloft.hangs {
            // Nose down to fly forward, and back to slow down.
            -GUNSHIP_TIP * (self.speed / self.fastest).clamp(-1.0, 1.0) - (accel * GUNSHIP_FLARE).clamp(-GUNSHIP_TIP, GUNSHIP_TIP)
        } else {
            self.climb.atan2(self.speed.abs().max(1.0)).clamp(-MOST_PITCH, MOST_PITCH)
        };
        let step = |spring: &mut Spring, target: f64| {
            let omega = FLIGHT_HZ * std::f32::consts::TAU;
            let mut left = seconds as f32;
            while left > 0.0 {
                let step = left.min(SPRING_STEP);
                spring.rate += (omega * omega * (target as f32 - spring.angle) - 2.0 * FLIGHT_DAMPING * omega * spring.rate) * step;
                spring.angle += spring.rate * step;
                left -= step;
            }
        };
        step(&mut self.bank, bank * aloft_share);
        step(&mut self.pitch, pitch * aloft_share);
        Attitude { bank: self.bank.angle, pitch: self.pitch.angle }
    }
}

/// Packs a hull's two tracks' crawl into one number for the shader, which carries it in the
/// model's third column's last component: the left's in 256ths in the whole part, the right's
/// in the fraction.
pub fn pack_treads(treads: [f32; 2]) -> f32 {
    let left = (treads[0].rem_euclid(1.0) * 255.0).round().min(255.0);
    left + treads[1].rem_euclid(1.0).min(0.999)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(at: [f64; 3], heading: [f32; 2]) -> Footing {
        Footing { at, heading, length: 20.0, ground: Some([0.0; 4]), bottom: 0.0, shot: None, afloat: false, hovers: false }
    }

    #[test]
    fn a_hull_lies_along_the_slope_it_stands_on() {
        // Ground rising 10 over the hull's 20 ahead: a slope of about 27 degrees.
        let footing = Footing { ground: Some([5.0, -5.0, 0.0, 0.0]), ..flat([0.0; 3], [0.0, 1.0]) };
        let mut ride = Ride::new(&footing, 0.0);
        let mut seat = Seat::default();
        for frame in 1..200 {
            seat = ride.update(&footing, f64::from(frame) / 60.0);
        }
        assert!((seat.pitch - 0.5_f32.atan()).abs() < 0.01, "pitch {}", seat.pitch);
        assert!(seat.roll.abs() < 0.001);
        // Carried off the ground, it does not.
        let carried = Footing { bottom: 40.0, ..footing };
        for frame in 200..500 {
            seat = ride.update(&carried, f64::from(frame) / 60.0);
        }
        assert!(seat.pitch.abs() < 0.01);
    }

    #[test]
    fn a_hull_squats_as_it_speeds_up_and_dips_as_it_brakes() {
        let mut ride = Ride::new(&flat([0.0; 3], [0.0, 1.0]), 0.0);
        let (mut y, mut speed, mut most_back, mut most_forward) = (0.0, 0.0_f64, 0.0_f32, 0.0_f32);
        for frame in 1..240 {
            speed = if frame < 120 { (speed + 1.0).min(40.0) } else { (speed - 2.0_f64).max(0.0) };
            y += speed / 60.0;
            let seat = ride.update(&flat([0.0, y, 0.0], [0.0, 1.0]), f64::from(frame) / 60.0);
            if frame < 60 {
                most_back = most_back.max(seat.pitch);
            } else if frame >= 120 {
                most_forward = most_forward.min(seat.pitch);
            }
        }
        assert!(most_back > 0.01, "never squatted: {most_back}");
        assert!(most_forward < -0.01, "never dipped: {most_forward}");
        assert!(most_back < 0.1 && most_forward > -0.1, "too much: {most_back}, {most_forward}");
    }

    #[test]
    fn a_turn_leans_the_hull_out_and_turns_the_tracks_apart() {
        let mut ride = Ride::new(&flat([0.0; 3], [0.0, 1.0]), 0.0);
        let (mut at, mut angle) = ([0.0_f64, 0.0], std::f64::consts::FRAC_PI_2);
        let mut seat = Seat::default();
        let mut crawled = [0.0_f32; 2];
        for frame in 1..120 {
            // Driving at 30 a second, turning left at half a radian a second.
            angle += 0.5 / 60.0;
            at[0] += angle.cos() * 30.0 / 60.0;
            at[1] += angle.sin() * 30.0 / 60.0;
            let before = seat.treads;
            seat = ride.update(&flat([at[0], at[1], 0.0], [angle.cos() as f32, angle.sin() as f32]), f64::from(frame) / 60.0);
            for side in 0..2 {
                crawled[side] += (seat.treads[side] - before[side]).rem_euclid(1.0);
            }
        }
        assert!(seat.roll < -0.003, "a left turn should drop the right side: {}", seat.roll);
        assert!(crawled[1] > crawled[0] * 1.2, "the outer track should crawl further: {crawled:?}");
    }

    #[test]
    fn a_shot_rocks_the_hull_away_from_the_gun() {
        let footing = flat([0.0; 3], [0.0, 1.0]);
        let mut ride = Ride::new(&footing, 0.0);
        ride.update(&footing, 1.0 / 60.0);
        let fired = Footing { shot: Some((0.02, [0.0, 1.0], 1.0)), ..footing };
        let mut most = 0.0_f32;
        for frame in 2..60 {
            most = most.max(ride.update(&fired, f64::from(frame) / 60.0).pitch);
        }
        assert!(most > 0.01 && most < 0.08, "kick {most}");
        // And settles.
        let mut seat = Seat::default();
        for frame in 60..400 {
            seat = ride.update(&fired, f64::from(frame) / 60.0);
        }
        assert!(seat.pitch.abs() < 0.002);
    }

    #[test]
    fn treads_pack_both_sides() {
        let packed = pack_treads([0.25, 0.75]);
        assert!((packed.floor() / 255.0 - 0.25).abs() < 0.005);
        assert!((packed.fract() - 0.75).abs() < 0.001);
    }
    fn flying(at: [f64; 3], heading: [f32; 2], hangs: bool) -> Aloft {
        Aloft { at, heading, height: Some(300.0), hangs }
    }

    #[test]
    fn an_aircraft_banks_into_a_turn_and_levels_after() {
        let mut flight = Flight::new(&flying([0.0; 3], [1.0, 0.0], false), 0.0);
        let (mut at, mut angle) = ([0.0_f64, 0.0], 0.0_f64);
        let mut attitude = Attitude::default();
        for frame in 1..120 {
            // 300 a second, turning left at 1.2 radians a second.
            angle += 1.2 / 60.0;
            at[0] += angle.cos() * 5.0;
            at[1] += angle.sin() * 5.0;
            attitude = flight.update(&flying([at[0], at[1], 300.0], [angle.cos() as f32, angle.sin() as f32], false), f64::from(frame) / 60.0);
        }
        assert!(attitude.bank < -0.5 && attitude.bank > -1.0, "bank {}", attitude.bank);
        for frame in 120..300 {
            at[0] += angle.cos() * 5.0;
            at[1] += angle.sin() * 5.0;
            attitude = flight.update(&flying([at[0], at[1], 300.0], [angle.cos() as f32, angle.sin() as f32], false), f64::from(frame) / 60.0);
        }
        assert!(attitude.bank.abs() < 0.02, "still banked {}", attitude.bank);
    }

    #[test]
    fn an_aircraft_noses_up_to_climb_and_a_gunship_tips_forward_to_fly() {
        let mut plane = Flight::new(&flying([0.0; 3], [1.0, 0.0], false), 0.0);
        let mut gunship = Flight::new(&flying([0.0; 3], [1.0, 0.0], true), 0.0);
        let (mut climbing, mut tipped) = (Attitude::default(), Attitude::default());
        for frame in 1..200 {
            let t = f64::from(frame);
            climbing = plane.update(&flying([t * 4.0, 0.0, 300.0 + t * 2.0], [1.0, 0.0], false), t / 60.0);
            tipped = gunship.update(&flying([t * 1.5, 0.0, 300.0], [1.0, 0.0], true), t / 60.0);
        }
        assert!((climbing.pitch - 0.35).abs() < 0.03, "climb {}", climbing.pitch);
        assert!(tipped.pitch < -0.15, "gunship {}", tipped.pitch);
        // On the ground, level.
        let parked = Aloft { height: Some(0.0), ..flying([796.0, 0.0, 698.0], [1.0, 0.0], false) };
        let mut attitude = Attitude::default();
        for frame in 200..500 {
            attitude = plane.update(&parked, f64::from(frame) / 60.0);
        }
        assert!(attitude.pitch.abs() < 0.01 && attitude.bank.abs() < 0.01);
    }
    #[test]
    fn the_swell_matches_the_slope_the_water_is_lit_by() {
        // The shader's slope is the height's rate of change: check it numerically.
        let (at, time, step) = ([123.0, 456.0], 7.5, 0.01);
        let east = (swell_height([at[0] + step, at[1]], time) - swell_height([at[0] - step, at[1]], time)) / (2.0 * step);
        let slope: f64 = SWELL_TRAINS
            .iter()
            .map(|&[e, n, length, steepness]| {
                let wavenumber = std::f64::consts::TAU / length;
                e * steepness * ((e * at[0] + n * at[1]) * wavenumber - (9.8 * wavenumber).sqrt() * time).cos()
            })
            .sum();
        assert!((east - slope).abs() < 1e-4, "{east} against {slope}");
    }

    /// The shader writes its trains out one by one; they must be these, in this order.
    #[test]
    fn the_shader_draws_these_trains() {
        let shader = include_str!("shaders.wgsl");
        let trains: Vec<[f64; 4]> = shader
            .split("swell_train(at, time, footprint, vec2<f32>(")
            .skip(1)
            .map(|call| {
                let numbers: Vec<f64> = call.split(')').take(2).collect::<Vec<_>>().join(",").split(',').filter_map(|part| part.trim().parse().ok()).collect();
                [numbers[0], numbers[1], numbers[2], numbers[3]]
            })
            .collect();
        assert_eq!(trains, SWELL_TRAINS.to_vec());
    }

    #[test]
    fn a_small_ship_rolls_more_than_a_long_one() {
        let most_roll = |length: f32| {
            let footing = |time: f64| {
                let at = [500.0, 500.0, 0.0];
                let heading = [1.0_f32, 0.0];
                let points = ground_points(at, heading, length);
                Footing { at, heading, length, ground: Some(points.map(|point| swell_height(point, time))), bottom: -10.0, shot: None, afloat: true, hovers: false }
            };
            let mut ride = Ride::new(&footing(0.0), 0.0);
            (1..1200).map(|frame| f64::from(frame) / 60.0).map(|time| ride.update(&footing(time), time).roll.abs()).fold(0.0_f32, f32::max)
        };
        let (small, large) = (most_roll(16.0), most_roll(90.0));
        assert!(small > large * 1.3, "small {small}, large {large}");
        assert!(small > 0.02 && small < 0.25, "small {small}");
    }

}
