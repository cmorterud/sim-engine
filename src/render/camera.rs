//! Strategic Zoom camera. Positions are `f64` world coordinates, and everything sent
//! to the GPU is relative to the camera, because `f32` only resolves about 0.008 units
//! at the far edge of a maximum-size map.

use glam::{Mat4, Vec3, Vec4};

pub const MIN_ALTITUDE: f64 = 10.0;
/// Enough for a 45° vertical field of view to show a maximum-size map.
const ALTITUDE_PER_MAP_UNIT: f64 = 100_000.0 / 81_920.0;
const NEAR_PITCH_DEGREES: f64 = 45.0;
const FAR_PITCH_DEGREES: f64 = 89.0;
/// The lowest an orbit can tilt the camera, from the horizontal: low enough to look across the
/// land, not so low that the horizon fills the screen.
const LOWEST_ORBIT_PITCH_DEGREES: f64 = 20.0;
const VERTICAL_FOV_DEGREES: f32 = 45.0;
const NEAR_PLANE: f32 = 0.5;
/// How quickly the altitude closes on its target, per second.
const ZOOM_RATE: f64 = 8.0;
/// One scroll step changes altitude by this factor.
const ZOOM_STEP: f64 = 1.18;

/// Render-side copy of the height map, for keeping the camera above ground and for clicks.
pub struct HeightField {
    samples: usize,
    heights: Vec<i16>,
    cell_units: f64,
    units_per_step: f64,
}

impl HeightField {
    pub fn new(samples: usize, heights: Vec<i16>, cell_units: f64, units_per_step: f64) -> Self {
        Self { samples, heights, cell_units, units_per_step }
    }

    pub const fn samples(&self) -> usize {
        self.samples
    }

    pub fn heights(&self) -> &[i16] {
        &self.heights
    }

    pub const fn cell_units(&self) -> f64 {
        self.cell_units
    }

    pub const fn units_per_step(&self) -> f64 {
        self.units_per_step
    }

    pub fn height_at(&self, x: f64, y: f64) -> f64 {
        let last = (self.samples - 1) as f64;
        let fx = (x / self.cell_units).clamp(0.0, last - 1e-6);
        let fy = (y / self.cell_units).clamp(0.0, last - 1e-6);
        let (cx, cy) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - cx as f64, fy - cy as f64);
        let at = |ix: usize, iy: usize| f64::from(self.heights[iy * self.samples + ix]);
        let near = at(cx, cy) + (at(cx + 1, cy) - at(cx, cy)) * tx;
        let far = at(cx, cy + 1) + (at(cx + 1, cy + 1) - at(cx, cy + 1)) * tx;
        (near + (far - near) * ty) * self.units_per_step
    }

    /// The height on the triangles the terrain draws at full detail, which split each cell
    /// from its (1, 0) corner to its (0, 1) corner (`ground_at` in shaders.wgsl), rather than
    /// blended across all four corners as `height_at` does: the two differ inside a cell.
    pub fn drawn_height_at(&self, x: f64, y: f64) -> f64 {
        let last = (self.samples - 1) as f64;
        let fx = (x / self.cell_units).clamp(0.0, last - 1e-6);
        let fy = (y / self.cell_units).clamp(0.0, last - 1e-6);
        let (cx, cy) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - cx as f64, fy - cy as f64);
        let at = |ix: usize, iy: usize| f64::from(self.heights[iy * self.samples + ix]);
        let (a, b, c, d) = (at(cx, cy), at(cx + 1, cy), at(cx, cy + 1), at(cx + 1, cy + 1));
        let height = if tx + ty <= 1.0 { a + (b - a) * tx + (c - a) * ty } else { d + (c - d) * (1.0 - tx) + (b - d) * (1.0 - ty) };
        height * self.units_per_step
    }

    /// The lowest and highest the drawn ground goes (`drawn_height_at`) over the square
    /// `half` either way of `x`, `y`: exactly, from every height sample inside it and every
    /// point where its edge crosses a grid line or a cell's diagonal, the corners of the flat
    /// triangles it covers. Probing it at points a cell apart missed the samples between them,
    /// and a crest there showed through a structure's slab.
    pub fn drawn_range(&self, x: f64, y: f64, half: f64) -> (f64, f64) {
        let cell = self.cell_units;
        let (min_x, max_x, min_y, max_y) = (x - half, x + half, y - half, y + half);
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        let mut take = |px: f64, py: f64| {
            let height = self.drawn_height_at(px, py);
            (low, high) = (low.min(height), high.max(height));
        };
        let lines = |from: f64, to: f64| ((from / cell).ceil() as i64)..=((to / cell).floor() as i64);
        for row in lines(min_y, max_y) {
            for column in lines(min_x, max_x) {
                take(column as f64 * cell, row as f64 * cell);
            }
        }
        for (px, py) in [(min_x, min_y), (max_x, min_y), (min_x, max_y), (max_x, max_y)] {
            take(px, py);
        }
        for edge in [min_y, max_y] {
            for column in lines(min_x, max_x) {
                take(column as f64 * cell, edge);
            }
            // The diagonals, where x + y is a whole number of cells.
            for sum in lines(min_x + edge, max_x + edge) {
                take(sum as f64 * cell - edge, edge);
            }
        }
        for edge in [min_x, max_x] {
            for row in lines(min_y, max_y) {
                take(edge, row as f64 * cell);
            }
            for sum in lines(min_y + edge, max_y + edge) {
                take(edge, sum as f64 * cell - edge);
            }
        }
        (low, high)
    }
}

pub struct Camera {
    map_units: f64,
    viewport: [f64; 2],
    focus: [f64; 2],
    ground: f64,
    altitude: f64,
    target_altitude: f64,
    min_altitude: f64,
    max_altitude: f64,
    zoom_anchor: Option<[f64; 2]>,
    /// Screen pixels to an interface point, for what is sized in points, such as map icons.
    pixels_per_point: f64,
    /// While orbiting, how far the camera has turned round its focus, in radians clockwise
    /// from looking north (+y), and its tilt in degrees. Otherwise it looks north, tilted by zoom.
    orbit: Option<(f64, f64)>,
    /// A shake running (`jolt`): how hard, as a share of the altitude, and how long ago it began,
    /// in seconds. Only where the eye is drawn from moves; the view itself stays put.
    shake: Option<(f64, f64)>,
}

/// How long a jolt shakes the view, in seconds, and how far at its hardest, as a share of the
/// camera's altitude, so that it looks the same size on screen at every zoom.
const SHAKE_SECONDS: f64 = 0.45;
const SHAKE_SHARE: f64 = 0.006;

impl Camera {
    pub fn new(map_units: f64, viewport: [f64; 2]) -> Self {
        let center = map_units / 2.0;
        Self {
            map_units,
            viewport: [viewport[0].max(1.0), viewport[1].max(1.0)],
            focus: [center, center],
            ground: 0.0,
            altitude: 400.0,
            target_altitude: 400.0,
            min_altitude: MIN_ALTITUDE,
            max_altitude: map_units * ALTITUDE_PER_MAP_UNIT,
            zoom_anchor: None,
            pixels_per_point: 1.0,
            orbit: None,
            shake: None,
        }
    }

    pub const fn altitude(&self) -> f64 {
        self.altitude
    }

    pub const fn min_altitude(&self) -> f64 {
        self.min_altitude
    }

    /// Limits how close the camera can get. Pitch still follows altitude on the same curve.
    pub fn set_min_altitude(&mut self, altitude: f64) {
        self.min_altitude = altitude;
        self.set_altitude(self.altitude);
    }

    pub const fn max_altitude(&self) -> f64 {
        self.max_altitude
    }

    pub const fn viewport(&self) -> [f64; 2] {
        self.viewport
    }

    /// Pixels on screen for each unit of length a unit away, near the middle of the picture:
    /// something `size` across `distance` away looks about `size / distance * screen_scale()`
    /// pixels across.
    pub fn screen_scale(&self) -> f64 {
        self.viewport[1] / (2.0 * (f64::from(VERTICAL_FOV_DEGREES).to_radians() * 0.5).tan())
    }

    pub fn set_viewport(&mut self, viewport: [f64; 2]) {
        self.viewport = [viewport[0].max(1.0), viewport[1].max(1.0)];
    }

    pub const fn pixels_per_point(&self) -> f64 {
        self.pixels_per_point
    }

    pub fn set_pixels_per_point(&mut self, pixels_per_point: f64) {
        self.pixels_per_point = pixels_per_point.max(0.25);
    }

    /// Jumps straight to a view, with no smoothing.
    pub fn look_at(&mut self, x: f64, y: f64, altitude: f64) {
        self.focus = [x, y];
        self.set_altitude(if altitude > 0.0 { altitude } else { self.altitude });
    }

    pub fn set_altitude(&mut self, altitude: f64) {
        self.altitude = altitude.clamp(self.min_altitude, self.max_altitude);
        self.target_altitude = self.altitude;
    }

    /// One scroll step. Positive is in. The world point under `anchor` stays under the cursor.
    pub fn zoom(&mut self, steps: f64, anchor: Option<[f64; 2]>) {
        self.target_altitude = (self.target_altitude * ZOOM_STEP.powf(-steps)).clamp(self.min_altitude, self.max_altitude);
        self.zoom_anchor = anchor;
    }

    /// Pans by a fraction of the current view per call, so speed scales with altitude. Right and
    /// up are the screen's, whichever way an orbit has turned the camera.
    pub fn pan(&mut self, dx: f64, dy: f64, dt: f64) {
        let speed = self.altitude * 1.2;
        let (sin, cos) = self.yaw().sin_cos();
        let (x, y) = (dx * cos + dy * sin, dy * cos - dx * sin);
        self.focus[0] = (self.focus[0] + x * speed * dt).clamp(0.0, self.map_units);
        self.focus[1] = (self.focus[1] + y * speed * dt).clamp(0.0, self.map_units);
    }

    /// Turns the camera round the point at the middle of the view by `yaw` radians clockwise, seen
    /// from above, and tilts it by `pitch` degrees, positive looking down more steeply. The
    /// point it looks at stays where it is.
    pub fn orbit(&mut self, yaw: f64, pitch: f64) {
        let (turned, tilt) = self.orbit.unwrap_or((0.0, self.zoom_pitch_degrees()));
        let turned = (turned + yaw).rem_euclid(std::f64::consts::TAU);
        self.orbit = Some((turned, (tilt + pitch).clamp(LOWEST_ORBIT_PITCH_DEGREES, FAR_PITCH_DEGREES)));
    }

    /// Looks `yaw` degrees clockwise from north, seen from above, tilted down by `pitch` degrees,
    /// or by the usual tilt for the altitude if not given, over the same point. For a camera
    /// that follows a path (the set pieces, `crate::set_pieces`) rather than the player.
    pub fn set_view(&mut self, yaw_degrees: f64, pitch: Option<f64>) {
        let tilt = pitch.unwrap_or_else(|| self.zoom_pitch_degrees());
        self.orbit = Some((yaw_degrees.to_radians().rem_euclid(std::f64::consts::TAU), tilt.clamp(LOWEST_ORBIT_PITCH_DEGREES, FAR_PITCH_DEGREES)));
    }

    /// Back to the usual view, looking north and tilted by zoom, over the same point.
    pub fn end_orbit(&mut self) {
        self.orbit = None;
    }

    pub const fn is_orbiting(&self) -> bool {
        self.orbit.is_some()
    }

    /// How far an orbit has turned the camera, in radians clockwise from north.
    pub fn yaw(&self) -> f64 {
        self.orbit.map_or(0.0, |(yaw, _)| yaw)
    }

    /// Shakes the view for a moment, `strength` from 0 to 1, as a heavy gun going off nearby
    /// does. A harder jolt takes over from a softer one still running.
    pub fn jolt(&mut self, strength: f64) {
        let strength = strength.clamp(0.0, 1.0);
        let running = self.shake.map_or(0.0, |(hard, age)| hard * Self::fading(age));
        if strength > running {
            self.shake = Some((strength, 0.0));
        }
    }

    /// How much of a jolt is left after `age` seconds: all at first, none by its end.
    fn fading(age: f64) -> f64 {
        (1.0 - age / SHAKE_SECONDS).clamp(0.0, 1.0).powi(2)
    }

    /// Where the eye is moved to by a shake: a quick, uneven judder, side to side and up and
    /// down, dying away.
    fn shaken(&self) -> [f64; 3] {
        let Some((strength, age)) = self.shake else { return [0.0; 3] };
        let reach = strength * Self::fading(age) * SHAKE_SHARE * self.altitude;
        [reach * (age * 83.0).sin(), reach * (age * 61.0 + 1.7).sin(), reach * 0.6 * (age * 97.0 + 0.4).sin()]
    }

    /// Exponential decay towards the target altitude, in log space so that it feels even at every scale.
    pub fn update(&mut self, dt: f64, heights: &HeightField) {
        if let Some((strength, age)) = self.shake {
            self.shake = (age + dt < SHAKE_SECONDS).then_some((strength, age + dt));
        }
        let before = self.altitude;
        let blend = 1.0 - (-ZOOM_RATE * dt).exp();
        let log_altitude = before.ln() + (self.target_altitude.ln() - before.ln()) * blend;
        self.altitude = log_altitude.exp().clamp(self.min_altitude, self.max_altitude);
        if let Some(anchor) = self.zoom_anchor {
            let keep = 1.0 - self.altitude / before;
            self.focus[0] = (self.focus[0] + (anchor[0] - self.focus[0]) * keep).clamp(0.0, self.map_units);
            self.focus[1] = (self.focus[1] + (anchor[1] - self.focus[1]) * keep).clamp(0.0, self.map_units);
        }
        let ground = heights.height_at(self.focus[0], self.focus[1]);
        self.ground += (ground - self.ground) * (1.0 - (-6.0 * dt).exp());
    }

    /// 0 at minimum altitude and 1 at maximum, on a log scale.
    pub fn zoom_fraction(&self) -> f64 {
        ((self.altitude / MIN_ALTITUDE).ln() / (self.max_altitude / MIN_ALTITUDE).ln()).clamp(0.0, 1.0)
    }

    /// How far out the camera is from the closest it is allowed to go, from 0 to 1. Unlike
    /// `zoom_fraction`, this is 0 at the closest zoom in every mode.
    pub fn zoom_from_closest(&self) -> f64 {
        ((self.altitude / self.min_altitude).ln() / (self.max_altitude / self.min_altitude).ln()).clamp(0.0, 1.0)
    }

    pub fn pitch_degrees(&self) -> f64 {
        self.orbit.map_or_else(|| self.zoom_pitch_degrees(), |(_, tilt)| tilt)
    }

    /// The tilt for the altitude, steeper further out: the usual view's.
    fn zoom_pitch_degrees(&self) -> f64 {
        self.usual_pitch_at(self.altitude)
    }

    /// The usual view's tilt at `altitude`, in degrees: where a camera following a path of its
    /// own (`render::planetfall`) must end to hand back to the player without a jump.
    pub fn usual_pitch_at(&self, altitude: f64) -> f64 {
        let fraction = ((altitude / MIN_ALTITUDE).ln() / (self.max_altitude / MIN_ALTITUDE).ln()).clamp(0.0, 1.0);
        NEAR_PITCH_DEGREES + (FAR_PITCH_DEGREES - NEAR_PITCH_DEGREES) * fraction
    }

    fn direction(&self) -> [f64; 3] {
        let pitch = self.pitch_degrees().to_radians();
        let (sin, cos) = self.yaw().sin_cos();
        [sin * pitch.cos(), cos * pitch.cos(), -pitch.sin()]
    }

    /// The camera's world position.
    pub fn eye(&self) -> [f64; 3] {
        let direction = self.direction();
        let reach = self.altitude / -direction[2];
        let shaken = self.shaken();
        [
            self.focus[0] - direction[0] * reach + shaken[0],
            self.focus[1] - direction[1] * reach + shaken[1],
            self.ground + self.altitude + shaken[2],
        ]
    }

    pub const fn focus(&self) -> [f64; 2] {
        self.focus
    }

    /// The view-projection matrix for camera-relative coordinates, with reversed Z.
    pub fn view_projection(&self) -> Mat4 {
        let direction = self.direction();
        let forward = Vec3::new(direction[0] as f32, direction[1] as f32, direction[2] as f32);
        let aspect = (self.viewport[0] / self.viewport[1].max(1.0)) as f32;
        let projection = Mat4::perspective_infinite_reverse_rh(VERTICAL_FOV_DEGREES.to_radians(), aspect, NEAR_PLANE);
        projection * Mat4::look_to_rh(Vec3::ZERO, forward, Vec3::Z)
    }

    /// Where a world point lands on screen in pixels, or `None` if it is behind the camera.
    pub fn world_to_screen(&self, world: [f64; 3]) -> Option<[f64; 2]> {
        let eye = self.eye();
        let relative = Vec3::new((world[0] - eye[0]) as f32, (world[1] - eye[1]) as f32, (world[2] - eye[2]) as f32);
        let clip = self.view_projection() * relative.extend(1.0);
        if clip.w <= 0.0 {
            return None;
        }
        let (ndc_x, ndc_y) = (f64::from(clip.x / clip.w), f64::from(clip.y / clip.w));
        Some([(ndc_x + 1.0) * 0.5 * self.viewport[0], (1.0 - ndc_y) * 0.5 * self.viewport[1]])
    }

    /// The point on the ground under a screen position, found by marching the view ray over the height map.
    pub fn screen_to_ground(&self, screen: [f64; 2], heights: &HeightField) -> Option<[f64; 2]> {
        let ndc_x = (screen[0] / self.viewport[0] * 2.0 - 1.0) as f32;
        let ndc_y = (1.0 - screen[1] / self.viewport[1] * 2.0) as f32;
        let inverse = self.view_projection().inverse();
        // In reversed Z, depth 1 is the near plane and smaller values are farther away.
        let near = inverse * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let far = inverse * Vec4::new(ndc_x, ndc_y, 0.01, 1.0);
        let near = near.truncate() / near.w;
        let far = far.truncate() / far.w;
        let ray = (far - near).normalize();
        if ray.z >= 0.0 {
            return None;
        }
        let ray = [f64::from(ray.x), f64::from(ray.y), f64::from(ray.z)];
        let eye = self.eye();
        // Intersect a horizontal plane at the local ground height, and refine with what is found there.
        let mut plane = self.ground;
        let mut point = None;
        for _ in 0..8 {
            let distance = (plane - eye[2]) / ray[2];
            let hit = [eye[0] + ray[0] * distance, eye[1] + ray[1] * distance];
            point = Some(hit);
            plane = heights.height_at(hit[0], hit[1]);
        }
        point.map(|hit| [hit[0].clamp(0.0, self.map_units - 1.0), hit[1].clamp(0.0, self.map_units - 1.0)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> HeightField {
        HeightField::new(3, vec![0; 9], 20.0, 1.0 / 16.0)
    }

    /// Orbiting (Space held) turns and tilts the camera round the point in the middle of the view,
    /// which stays there; letting go puts it back looking north at its usual tilt.
    #[test]
    fn an_orbit_turns_round_the_middle_of_the_view_and_ends_where_it_began() {
        let mut camera = Camera::new(10_240.0, [1600.0, 1000.0]);
        camera.look_at(5_000.0, 5_000.0, 600.0);
        let (eye, pitch) = (camera.eye(), camera.pitch_degrees());
        let middle = |camera: &Camera| camera.world_to_screen([5_000.0, 5_000.0, 0.0]).unwrap();
        // A quarter turn clockwise: the camera now looks east, from the west.
        camera.orbit(std::f64::consts::FRAC_PI_2, 0.0);
        assert!(camera.is_orbiting());
        let [x, y] = middle(&camera);
        assert!((x - 800.0).abs() < 0.5 && (y - 500.0).abs() < 0.5, "the focus stays in the middle: {x}, {y}");
        let turned = camera.eye();
        assert!(turned[0] < 5_000.0 - 100.0 && (turned[1] - 5_000.0).abs() < 1.0, "looking east from the west: {turned:?}");
        assert!((turned[2] - eye[2]).abs() < 1e-9, "at the same height");
        // A point east of the focus is now straight up the screen from it.
        let ahead = camera.world_to_screen([5_200.0, 5_000.0, 0.0]).unwrap();
        assert!((ahead[0] - 800.0).abs() < 0.5 && ahead[1] < 500.0, "{ahead:?}");
        // Up on the screen pans east, the way it now looks.
        let before = camera.focus();
        camera.pan(0.0, 1.0, 0.1);
        assert!(camera.focus()[0] > before[0] && (camera.focus()[1] - before[1]).abs() < 1e-9);
        camera.look_at(5_000.0, 5_000.0, 600.0);
        // Tilting stays between 20 degrees and nearly straight down.
        camera.orbit(0.0, -500.0);
        assert!((camera.pitch_degrees() - LOWEST_ORBIT_PITCH_DEGREES).abs() < 1e-9);
        camera.orbit(0.0, 500.0);
        assert!((camera.pitch_degrees() - FAR_PITCH_DEGREES).abs() < 1e-9);
        let [x, y] = middle(&camera);
        assert!((x - 800.0).abs() < 0.5 && (y - 500.0).abs() < 0.5);
        camera.end_orbit();
        assert!(!camera.is_orbiting());
        assert_eq!(camera.yaw(), 0.0);
        assert!((camera.pitch_degrees() - pitch).abs() < 1e-9, "back to the usual tilt");
        let back = camera.eye();
        assert!((back[0] - eye[0]).abs() < 1e-9 && (back[1] - eye[1]).abs() < 1e-9, "and the usual place: {back:?} against {eye:?}");
    }


    /// Sound fades on this, so being above 0 at the closest zoom would silence the game.
    /// A jolt moves the eye a little, about the same on screen at every zoom, and is gone in
    /// under half a second; the camera ends where it began.
    #[test]
    fn a_jolt_shakes_the_eye_and_dies_away() {
        let heights = flat();
        let mut camera = Camera::new(1_000.0, [800.0, 600.0]);
        camera.look_at(500.0, 500.0, 200.0);
        camera.update(0.0, &heights);
        let still = camera.eye();
        camera.jolt(1.0);
        let mut most: f64 = 0.0;
        for _ in 0..6 {
            camera.update(1.0 / 60.0, &heights);
            let eye = camera.eye();
            most = most.max((0..3).map(|axis| (eye[axis] - still[axis]).abs()).fold(0.0, f64::max));
        }
        assert!(most > 0.1 && most < 200.0 * SHAKE_SHARE * 1.01, "shaken by {most}");
        camera.jolt(0.2);
        for _ in 0..40 {
            camera.update(1.0 / 60.0, &heights);
        }
        assert_eq!(camera.eye(), still, "still again");
        assert_eq!(camera.focus(), [500.0, 500.0]);
    }

    #[test]
    fn zoom_from_closest_starts_at_zero_whatever_the_closest_zoom_is() {
        let mut camera = Camera::new(10_240.0, [1600.0, 1000.0]);
        camera.set_min_altitude(130.0);
        camera.set_altitude(130.0);
        assert!(camera.zoom_from_closest() < 1e-9, "at {}", camera.zoom_from_closest());
        assert!(camera.zoom_fraction() > 0.3, "this test is only useful if the two differ");
        camera.set_altitude(camera.max_altitude());
        assert!((camera.zoom_from_closest() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn maximum_altitude_shows_a_whole_maximum_size_map() {
        let mut camera = Camera::new(81_920.0, [1000.0, 1000.0]);
        camera.look_at(40_960.0, 40_960.0, f64::MAX);
        assert!(camera.altitude() >= 100_000.0);
        for corner in [[0.0, 0.0, 0.0], [81_920.0, 0.0, 0.0], [0.0, 81_920.0, 0.0], [81_920.0, 81_920.0, 0.0]] {
            let p = camera.world_to_screen(corner).unwrap();
            assert!(p[0] >= 0.0 && p[0] <= 1000.0 && p[1] >= 0.0 && p[1] <= 1000.0, "{corner:?} is at {p:?}");
        }
    }

    #[test]
    fn the_zoom_limit_stops_scrolling_and_jumps() {
        let heights = flat();
        let mut camera = Camera::new(10_240.0, [1000.0, 800.0]);
        camera.set_min_altitude(130.0);
        camera.look_at(5_000.0, 5_000.0, 5.0);
        assert_eq!(camera.altitude(), 130.0);
        camera.set_altitude(500.0);
        camera.zoom(100.0, None);
        for _ in 0..300 {
            camera.update(1.0 / 60.0, &heights);
        }
        assert!((camera.altitude() - 130.0).abs() < 1e-6, "scrolled to {}", camera.altitude());
    }

    #[test]
    fn pitch_follows_altitude() {
        let mut camera = Camera::new(81_920.0, [1000.0, 800.0]);
        camera.set_altitude(MIN_ALTITUDE);
        assert!((camera.pitch_degrees() - 45.0).abs() < 1e-9);
        camera.set_altitude(f64::MAX);
        assert!((camera.pitch_degrees() - 89.0).abs() < 1e-9);
    }

    #[test]
    fn smaller_maps_have_lower_maximum_altitude() {
        let camera = Camera::new(5_120.0, [1000.0, 800.0]);
        assert!((camera.max_altitude() - 6_250.0).abs() < 1.0);
    }

    #[test]
    fn zoom_is_smooth_and_converges() {
        let mut camera = Camera::new(81_920.0, [1000.0, 800.0]);
        let heights = flat();
        camera.set_altitude(1_000.0);
        camera.zoom(5.0, None);
        camera.update(1.0 / 60.0, &heights);
        assert!(camera.altitude() < 1_000.0 && camera.altitude() > 900.0, "jumped to {}", camera.altitude());
        for _ in 0..300 {
            camera.update(1.0 / 60.0, &heights);
        }
        assert!((camera.altitude() - 1_000.0 / 1.18f64.powf(5.0)).abs() < 0.01);
    }

    #[test]
    fn screen_and_ground_round_trip() {
        let heights = flat();
        let mut camera = Camera::new(81_920.0, [1280.0, 720.0]);
        camera.look_at(40_000.0, 40_000.0, 300.0);
        for world in [[40_000.0, 40_000.0], [40_080.0, 40_050.0], [39_950.0, 40_120.0]] {
            let screen = camera.world_to_screen([world[0], world[1], 0.0]).unwrap();
            let ground = camera.screen_to_ground(screen, &heights).unwrap();
            assert!((ground[0] - world[0]).abs() < 0.5 && (ground[1] - world[1]).abs() < 0.5, "{world:?} became {ground:?}");
        }
    }

    #[test]
    fn zoom_keeps_the_anchor_near_the_cursor() {
        let heights = flat();
        let mut camera = Camera::new(81_920.0, [1280.0, 720.0]);
        camera.look_at(40_000.0, 40_000.0, 2_000.0);
        let anchor = [40_600.0, 40_000.0];
        let before = camera.world_to_screen([anchor[0], anchor[1], 0.0]).unwrap();
        camera.zoom(4.0, Some(anchor));
        for _ in 0..240 {
            camera.update(1.0 / 60.0, &heights);
        }
        let after = camera.world_to_screen([anchor[0], anchor[1], 0.0]).unwrap();
        assert!((after[0] - before[0]).abs() < 8.0, "x moved from {} to {}", before[0], after[0]);
    }

    /// A canvas before layout or when minimized can give a 0x0 viewport; the camera stays valid
    /// and view projection does not panic on a zero aspect ratio.
    #[test]
    fn zero_viewport_clamps_to_one_pixel_and_does_not_panic_view_projection() {
        let mut camera = Camera::new(10_240.0, [0.0, 0.0]);
        assert_eq!(camera.viewport(), [1.0, 1.0]);
        assert!(camera.view_projection().is_finite());

        camera.set_viewport([0.0, 0.0]);
        assert_eq!(camera.viewport(), [1.0, 1.0]);
        assert!(camera.view_projection().is_finite());
    }
}

#[cfg(test)]
mod height_field_tests {
    use super::HeightField;

    /// A crest along one row of samples, between the points a cell apart that the slab's
    /// ground was once probed at, is found.
    #[test]
    fn the_drawn_range_finds_a_crest_between_probes() {
        let samples = 11;
        let heights = (0..samples * samples).map(|index| if index / samples == 5 { 160 } else { 0 }).collect();
        let ground = HeightField::new(samples, heights, 20.0, 1.0 / 16.0);
        // A square 33 either way of a point 10 off the crest's row: no probe a cell apart from
        // its corner lands on the row.
        let (low, high) = ground.drawn_range(100.0, 110.0, 33.0);
        assert!((high - 10.0).abs() < 1e-9, "the crest's height: {high}");
        assert!(low.abs() < 1e-9);
    }
}

