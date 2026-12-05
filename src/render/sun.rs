//! The sun's shadow map: what is nearest the sun over the ground round the camera, drawn from
//! the sun's side each frame, so that units shadow each other and themselves. The ground keeps
//! its own shadows, units flattened onto it along the sunlight (vs_shadow), which reach as far
//! as the eye can see; this map covers only what is close enough to show a shadow on a unit.

use glam::{DMat4, DVec3, Mat4};

/// The shadow map's texels a side: fewer in the browser, which must run on any laptop.
pub const SIDE: u32 = if cfg!(target_arch = "wasm32") { 1024 } else { 2048 };
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Towards the sun, as the shaders light everything (`LIGHT` in shaders.wgsl).
pub const TOWARD_SUN: [f64; 3] = [0.449, -0.249, 0.858];

/// How far round the camera's focus the map reaches, as a share of the camera's altitude, and
/// within what bounds, in world units.
const REACH_PER_ALTITUDE: f64 = 1.3;
const REACH_LEAST: f64 = 150.0;
const REACH_MOST: f64 = 900.0;
/// Above this altitude units are too small on screen for their shadows on each other to show,
/// and the map is not drawn.
pub const HIGHEST: f64 = 1600.0;
/// How far along the sunlight, either way of the focus, the map takes in casters.
const DEPTH_REACH: f64 = 1500.0;
/// From where, as a share of its half width, the map's shadows fade out towards its edge.
pub const EDGE_FADE: f32 = 0.8;

/// Where the map lies this frame: from camera-relative positions to the map (x and y across it
/// from -1 to 1, z its depth from 0 to 1), and a texel's size in world units.
pub struct Placement {
    pub view_proj: Mat4,
    pub texel: f32,
}

/// The map's placement for a camera at `eye` looking at `focus` on the ground from `altitude`,
/// or `None` from so high that it is not drawn. Its center snaps to whole texels in the sun's
/// view, so that shadows do not crawl as the camera moves.
pub fn place(eye: [f64; 3], focus: [f64; 3], altitude: f64) -> Option<Placement> {
    if altitude > HIGHEST {
        return None;
    }
    let reach = (altitude * REACH_PER_ALTITUDE).clamp(REACH_LEAST, REACH_MOST);
    let texel = reach * 2.0 / f64::from(SIDE);
    let toward = DVec3::from(TOWARD_SUN).normalize();
    let view = DMat4::look_to_rh(DVec3::ZERO, -toward, DVec3::Z);
    let center = view.transform_point3(DVec3::from(focus));
    let snap = |value: f64| (value / texel).round() * texel;
    let (x, y) = (snap(center.x), snap(center.y));
    // The view looks down its -z: depths along it are -z.
    let projection = DMat4::orthographic_rh(x - reach, x + reach, y - reach, y + reach, -center.z - DEPTH_REACH, -center.z + DEPTH_REACH);
    let world = projection * view * DMat4::from_translation(DVec3::from(eye));
    Some(Placement { view_proj: world.as_mat4(), texel: texel as f32 })
}

/// The map's texture, its sampler, and the group that binds them for the scene.
pub struct SunMap {
    pub view: wgpu::TextureView,
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
}

impl SunMap {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun shadow map"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Lit where the point is nearer the sun than what the map holds, each tap filtered
        // between four texels.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun shadow map"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shadow map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sun shadow map"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        Self { view, layout, bind_group }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The focus lands in the middle of the map, a point towards the sun from it lands on the
    /// same texel nearer the sun, and the map follows the camera to whole texels only.
    #[test]
    fn the_map_lies_round_the_focus_and_looks_down_the_sunlight() {
        let eye = [1000.0, 800.0, 500.0];
        let focus = [1000.0, 1200.0, 100.0];
        let placement = place(eye, focus, 400.0).expect("low enough to draw");
        let relative = |point: [f64; 3]| glam::Vec3::new((point[0] - eye[0]) as f32, (point[1] - eye[1]) as f32, (point[2] - eye[2]) as f32);
        let at = placement.view_proj.project_point3(relative(focus));
        assert!(at.x.abs() < 0.01 && at.y.abs() < 0.01, "focus in the middle: {at}");
        assert!(at.z > 0.0 && at.z < 1.0, "within its depth: {at}");
        let up_sun = std::array::from_fn(|axis| focus[axis] + TOWARD_SUN[axis] * 50.0);
        let above = placement.view_proj.project_point3(relative(up_sun));
        assert!((above.x - at.x).abs() < 0.002 && (above.y - at.y).abs() < 0.002, "along the sunlight, the same spot");
        assert!(above.z < at.z, "nearer the sun");
        assert!(place(eye, focus, HIGHEST + 1.0).is_none(), "not drawn from high up");
        assert!((placement.texel - (400.0 * REACH_PER_ALTITUDE * 2.0 / f64::from(SIDE)) as f32).abs() < 1e-4);
    }
}
