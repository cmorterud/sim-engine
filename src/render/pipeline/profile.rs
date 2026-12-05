//! Where a frame's time goes, on any adapter, for `--polish --profile`. Apple's graphics cards
//! cannot write timestamps inside a render pass, so the scene's parts are timed by the clock
//! instead: the same view is drawn with its parts added one at a time, each frame submitted and
//! waited for, and each part's cost is how much it adds. Then the costly features are turned
//! off one at a time, and what each saves is how much faster the whole frame gets.
//!
//! Splitting the scene into one pass a part would time it too, but on tiled graphics cards
//! (Apple's, and most phones') every extra pass writes the whole picture out and reads it back,
//! which would cost more than some of the parts. Adding parts keeps the one pass the game draws.

use web_time::Instant;

use super::{FrameScene, Quality, Renderer, Shape};

/// Parts of the scene left out, as bits: none in play, for profiling only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skip(u16);

impl Skip {
    pub const TERRAIN: Self = Self(1);
    /// Battle scars and every shadow on the ground.
    pub const SHADOWS: Self = Self(1 << 1);
    /// Units, buildings, and scenery at full detail.
    pub const NEAR: Self = Self(1 << 2);
    /// Middle and far models (meshes::mid_model, far boxes).
    pub const DISTANT: Self = Self(1 << 3);
    pub const WATER: Self = Self(1 << 4);
    /// Ships' wakes on the water.
    pub const WAKES: Self = Self(1 << 5);
    pub const SMOKE: Self = Self(1 << 7);
    /// Shield domes.
    pub const DOMES: Self = Self(1 << 8);
    /// Trees, rocks, and boulders, wherever they are drawn.
    pub const SCENERY: Self = Self(1 << 6);
    pub const NONE: Self = Self(0);

    pub const fn has(self, part: Self) -> bool {
        self.0 & part.0 != 0
    }

    const fn with(self, part: Self) -> Self {
        Self(self.0 | part.0)
    }

    const fn without(self, part: Self) -> Self {
        Self(self.0 & !part.0)
    }

    /// Whether `shape` is drawn under this mask.
    pub const fn draws(self, shape: Shape) -> bool {
        !(self.has(Self::SCENERY) && is_scenery(shape))
    }
}

const fn is_scenery(shape: Shape) -> bool {
    matches!(shape, Shape::Tree | Shape::Rock | Shape::Broadleaf | Shape::Palm | Shape::Shrub | Shape::Snag | Shape::Boulder | Shape::Slab)
}

/// The parts of the scene, in the order they are drawn, each with its name in the table.
pub const PARTS: [(&str, Skip); 8] = [
    ("terrain", Skip::TERRAIN),
    ("shadows", Skip::SHADOWS),
    ("near", Skip::NEAR),
    ("distant", Skip::DISTANT),
    ("water", Skip::WATER),
    ("wakes", Skip::WAKES),
    ("smoke", Skip::SMOKE),
    ("domes", Skip::DOMES),
];

/// The features turned off one at a time, with their names in the table.
pub const FEATURES: [&str; 3] = ["-scenery", "-lowq", "-bloom"];

/// One view's profile, in milliseconds of wall-clock time a frame: the median of the frames
/// drawn, each submitted and waited for.
pub struct Profile {
    /// The whole frame, as the game draws it.
    pub frame: f64,
    /// A frame with nothing in it: clearing the picture, submitting, and waiting.
    pub empty: f64,
    /// What each of `PARTS` adds, drawn on top of the parts before it.
    pub parts: [f64; PARTS.len()],
    /// What turning off each of `FEATURES` saves from the whole frame, or `None` where it is
    /// already off (bloom not on).
    pub saves: [Option<f64>; FEATURES.len()],
}

impl Renderer {
    /// Draws `scene` offscreen `frames` times for each way of drawing it and returns its profile.
    pub fn profile_scene(&mut self, scene: &FrameScene<'_>, frames: u32) -> Profile {
        let frames = frames.max(3);
        let timer = self.gpu_timer.take();
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("profile"),
            size: wgpu::Extent3d { width: self.config.width, height: self.config.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let time = |renderer: &mut Self, skip: Skip| {
            renderer.skip = skip;
            renderer.prepare(scene);
            let mut times: Vec<f64> = (0..=frames)
                .map(|_| {
                    let started = Instant::now();
                    let mut encoder = renderer.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("profile") });
                    renderer.encode(&mut encoder, &view);
                    renderer.queue.submit([encoder.finish()]);
                    renderer.device.poll(wgpu::Maintain::Wait);
                    started.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            // The first frame after a change is left out: it may still be uploading.
            times.remove(0);
            median(&mut times)
        };

        let frame = time(self, Skip::NONE);
        let everything = PARTS.iter().fold(Skip::NONE, |skip, (_, part)| skip.with(*part));
        let empty = time(self, everything);
        let mut parts = [0.0; PARTS.len()];
        let mut skip = everything;
        let mut before = empty;
        for (cost, (_, part)) in parts.iter_mut().zip(PARTS) {
            skip = skip.without(part);
            let now = time(self, skip);
            *cost = now - before;
            before = now;
        }

        let mut saves = [None; FEATURES.len()];
        saves[0] = Some(frame - time(self, Skip::SCENERY));
        let quality = self.quality;
        if quality == Quality::High {
            self.quality = Quality::Low;
            saves[1] = Some(frame - time(self, Skip::NONE));
            self.quality = quality;
        }
        if self.bloom_on {
            self.bloom_on = false;
            saves[2] = Some(frame - time(self, Skip::NONE));
            self.bloom_on = true;
        }

        self.skip = Skip::NONE;
        self.gpu_timer = timer;
        Profile { frame, empty, parts, saves }
    }
}

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    let middle = times.len() / 2;
    if times.len().is_multiple_of(2) { (times[middle - 1] + times[middle]) / 2.0 } else { times[middle] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert!((median(&mut [3.0, 1.0, 2.0]) - 2.0).abs() < 1e-9);
        assert!((median(&mut [4.0, 1.0, 3.0, 2.0]) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn scenery_is_left_out_only_when_asked() {
        assert!(Skip::NONE.draws(Shape::Tree));
        assert!(!Skip::SCENERY.draws(Shape::Boulder));
        assert!(Skip::SCENERY.draws(Shape::Tank));
    }
}
