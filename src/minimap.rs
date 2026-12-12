//! The minimap: the whole map in a framed panel under the economy, with the land shaded by
//! height, what is out of sight darkened, every unit and blip as a dot, and the camera's view
//! outlined. Clicking or dragging on it moves the camera there, and right-clicking sends the
//! selection there.
#![allow(clippy::disallowed_types)]

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::hud;
use crate::render::camera::{Camera, HeightField};
use crate::render::climate::{to_screen, Climate, TEMPERATE};
use crate::render::land::{LandField, SUN_DIRECTION};
use crate::render::pipeline::FOG_CELL_UNITS;
use crate::sim::world::SimSnapshot;
use crate::ui::UiAction;

/// The minimap's side, in points.
pub const MINIMAP_SIZE: f32 = 200.0;
/// How many squares the grid over the minimap has a side, lettered A–H across the top and
/// numbered 1–8 down the left, so that a spot on the map can be named.
pub const GRID_SQUARES: usize = 8;
/// The room for the grid's letters and numbers along the minimap's top and left, in points.
pub const GRID_LABEL: f32 = 12.0;
/// The nuclear marker's radius on the minimap, in points.
const MINIMAP_NUCLEAR_RADIUS: f32 = 5.0;
/// The most pixels a side the land's picture has.
const MOST_PIXELS: usize = 256;
/// Where the panel below the economy starts, remembered from the last frame.
const BELOW_ECONOMY: &str = "below economy";
/// Where the map itself last drew on screen, kept in the context's memory for others to mark
/// places on it, such as the campaign's objectives.
pub const MAP_RECT: &str = "minimap map rect";
/// Where the panel below the minimap starts, remembered from the last frame.
const BELOW_MINIMAP: &str = "below minimap";

/// How much steeper slopes are lit than they are, so that hills stand out at this size.
const RELIEF: f64 = 3.5;

/// The minimap's colors, from the map's climate, as the screen shows them.
struct Palette {
    deep: Color32,
    shallow: Color32,
    sand: Color32,
    low: Color32,
    lush: Color32,
    high: Color32,
    rock: Color32,
}

impl Palette {
    /// The temperate climate's colors, as the minimap has always drawn them, shifted for other
    /// climates by how much each of theirs differs from the temperate one in light, so that a
    /// temperate map's minimap is unchanged and the others follow their land on screen.
    fn of(climate: &Climate) -> Self {
        let shifted = |[r, g, b]: [u8; 3], ours: [f32; 4], temperate: [f32; 4]| {
            let linear = [r, g, b].map(from_screen);
            let shifted: [f32; 4] = std::array::from_fn(|channel| if channel < 3 { linear[channel] * ours[channel] / temperate[channel].max(0.001) } else { 0.0 });
            let [r, g, b] = to_screen(shifted);
            Color32::from_rgb(r, g, b)
        };
        Self {
            deep: shifted([22, 52, 78], climate.water_deep, TEMPERATE.water_deep),
            shallow: shifted([52, 108, 128], shallow_water(climate), shallow_water(&TEMPERATE)),
            sand: shifted([170, 158, 116], climate.sand, TEMPERATE.sand),
            low: shifted([78, 104, 52], climate.grass_low, TEMPERATE.grass_low),
            lush: shifted([58, 92, 46], climate.grass_lush, TEMPERATE.grass_lush),
            high: shifted([132, 132, 82], climate.grass_high, TEMPERATE.grass_high),
            rock: shifted([118, 112, 104], climate.rock, TEMPERATE.rock),
        }
    }
}

/// Shallow water's color in light: sand seen through a few units of it, over deep water.
fn shallow_water(climate: &Climate) -> [f32; 4] {
    let through: [f32; 4] = std::array::from_fn(|channel| (-climate.absorption[channel] * 12.0).exp());
    let clear = (through[0] + through[1] + through[2]) / 3.0;
    std::array::from_fn(|channel| climate.sand[channel] * through[channel] + climate.water_deep[channel] * (1.0 - clear))
}

/// A screen color's channel, from 0 to 255, in linear light.
fn from_screen(channel: u8) -> f32 {
    let encoded = f32::from(channel) / 255.0;
    if encoded <= 0.040_45 { encoded / 12.92 } else { ((encoded + 0.055) / 1.055).powf(2.4) }
}

/// The land seen from above, `side` pixels a side, row by row from the map's top edge: water
/// darker with depth, grass from low to high and lusher where it is damp, sand along the shore,
/// rock where it is steep, and lit by the same sun as the land on screen, with the hills'
/// shadows (render/land.rs), so that hills stand out the same way in both.
pub fn land_colors(heights: &HeightField, water_level: f64, climate: &Climate, side: usize) -> Vec<Color32> {
    let palette = Palette::of(climate);
    let size = (heights.samples() - 1) as f64 * heights.cell_units();
    let step = size / side as f64;
    let at = |x: f64, y: f64| heights.height_at(x.clamp(0.0, size), y.clamp(0.0, size));
    let (lowest, highest) = (0..side * side).fold((f64::MAX, f64::MIN), |(lo, hi), index| {
        let height = at((index % side) as f64 * step, (index / side) as f64 * step);
        (lo.min(height), hi.max(height))
    });
    let span = (highest - water_level.max(lowest)).max(1.0);
    let land = LandField::bake_sized(heights, SUN_DIRECTION, water_level, side);
    let sun = SUN_DIRECTION.map(f64::from);
    let mut colors = Vec::with_capacity(side * side);
    // North, the way the camera looks, is up, as on the screen: the top row is the far edge.
    for row in 0..side {
        for column in 0..side {
            let (x, y) = ((column as f64 + 0.5) * step, size - (row as f64 + 0.5) * step);
            let height = at(x, y);
            let (east, south) = (at(x + step, y) - at(x - step, y), at(x, y - step) - at(x, y + step));
            let slope = (east.hypot(south) / (2.0 * step)) as f32;
            // Lit by the sun, where no hill shades it, and by the sky, as far as it is open.
            // The slopes are steepened, since a pixel here spans many height samples and the
            // hills would otherwise read flat.
            let normal = [-east / (2.0 * step) * RELIEF, south / (2.0 * step) * RELIEF, 1.0];
            let facing = ((normal[0] * sun[0] + normal[1] * sun[1] + normal[2] * sun[2]) / (normal[0].hypot(normal[1]).hypot(1.0))).max(0.0) as f32;
            let texel = |channel: usize| f32::from(land.channel(column.min(side - 1), side - 1 - row, channel)) / 255.0;
            // Flat open ground in the sun stays as bright as before.
            let light = (0.45 * (0.5 + 0.5 * texel(1)) + 0.75 * facing * texel(0)).clamp(0.4, 1.35) / (0.45 + 0.75 * sun[2] as f32);
            let color = if height < water_level {
                hud::lerp_color(palette.shallow, palette.deep, ((water_level - height) / 60.0) as f32)
            } else {
                let rise = ((height - water_level.max(lowest)) / span) as f32;
                let grass = hud::lerp_color(hud::lerp_color(palette.low, palette.high, rise), palette.lush, texel(2) * 0.5);
                let shore = if height - water_level < 4.0 { 1.0 - ((height - water_level) / 4.0) as f32 } else { 0.0 };
                let ground = hud::lerp_color(grass, palette.sand, shore * 0.8);
                hud::lerp_color(ground, palette.rock, ((slope - 0.35) / 0.4).clamp(0.0, 1.0))
            };
            let lit = |channel: u8| (f32::from(channel) * light).clamp(0.0, 255.0) as u8;
            colors.push(Color32::from_rgb(lit(color.r()), lit(color.g()), lit(color.b())));
        }
    }
    colors
}

/// Where a world point falls on the minimap.
fn to_minimap(rect: Rect, map_size: f64, point: [f64; 2]) -> Pos2 {
    // North up, as the camera looks: the map's far edge, +y, is the minimap's top.
    Pos2::new(rect.left() + (point[0] / map_size) as f32 * rect.width(), rect.bottom() - (point[1] / map_size) as f32 * rect.height())
}

/// The world point under a spot on the minimap, kept on the map.
pub fn from_minimap(rect: Rect, map_size: f64, spot: Pos2) -> [f64; 2] {
    let share = |offset: f32, length: f32| f64::from((offset / length).clamp(0.0, 1.0)) * map_size;
    [share(spot.x - rect.left(), rect.width()), share(rect.bottom() - spot.y, rect.height())]
}

/// The ground at the corners of the screen: bottom left, bottom right, top right, top left. A
/// top corner that looks over the horizon is moved down the screen until it meets the ground.
pub fn view_corners(camera: &Camera, heights: &HeightField) -> Vec<[f64; 2]> {
    let [width, height] = camera.viewport();
    let mut corners = Vec::with_capacity(4);
    for (x, bottom) in [(0.0, true), (width, true), (width, false), (0.0, false)] {
        let ground = if bottom {
            camera.screen_to_ground([x, height], heights)
        } else {
            (0..20).find_map(|step| camera.screen_to_ground([x, height * f64::from(step) / 20.0], heights))
        };
        if let Some(ground) = ground {
            corners.push(ground);
        }
    }
    corners
}

/// A grid square's name, by its column and row from the minimap's top left: "A1" to "H8".
pub fn grid_square_name(column: usize, row: usize) -> String {
    format!("{}{}", char::from(b'A' + column as u8), row + 1)
}

/// The grid square of a world point, by column and row from the minimap's top left. North is
/// up, so the map's far edge is row 1.
pub fn grid_square(map_size: f64, point: [f64; 2]) -> (usize, usize) {
    let square = |value: f64| ((value / map_size * GRID_SQUARES as f64).floor().max(0.0) as usize).min(GRID_SQUARES - 1);
    (square(point[0]), GRID_SQUARES - 1 - square(point[1]))
}

/// The grid's letters across the top of the minimap and numbers down its left.
fn draw_grid_labels(painter: &egui::Painter, map: Rect) {
    let step = map.width() / GRID_SQUARES as f32;
    let font = egui::FontId::proportional(9.5);
    for index in 0..GRID_SQUARES {
        let middle = (index as f32 + 0.5) * step;
        let letter = grid_square_name(index, 0)[..1].to_string();
        painter.text(Pos2::new(map.left() + middle, map.top() - GRID_LABEL / 2.0 - 1.0), Align2::CENTER_CENTER, letter, font.clone(), hud::DIM_TEXT);
        painter.text(Pos2::new(map.left() - GRID_LABEL / 2.0 - 1.0, map.top() + middle), Align2::CENTER_CENTER, (index + 1).to_string(), font.clone(), hud::DIM_TEXT);
    }
}

/// Faint lines between the grid's squares, over the land and under the units.
fn draw_grid_lines(painter: &egui::Painter, map: Rect) {
    let step = map.width() / GRID_SQUARES as f32;
    let stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(28));
    for index in 1..GRID_SQUARES {
        let offset = index as f32 * step;
        painter.line_segment([Pos2::new(map.left() + offset, map.top()), Pos2::new(map.left() + offset, map.bottom())], stroke);
        painter.line_segment([Pos2::new(map.left(), map.top() + offset), Pos2::new(map.right(), map.top() + offset)], stroke);
    }
}

/// How bright a remembered enemy structure's square is, against one in sight.
const REMEMBERED_DIM: f32 = 0.55;

/// The minimap's pictures, made once for the land and again as the fog changes.
#[derive(Default)]
pub struct Minimap {
    land: Option<egui::TextureHandle>,
    fog: Option<egui::TextureHandle>,
    fog_tick: Option<u32>,
}

impl Minimap {
    /// Draws the minimap under the economy panel. `fog_side` is the size of the fog grid, if the
    /// match has fog. Returns nothing; a click or drag on it asks to move the camera.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ctx: &egui::Context, camera: &Camera, heights: &HeightField, water_level: f64, climate: &Climate, snapshot: &SimSnapshot, fog_side: Option<usize>, actions: &mut Vec<UiAction>) {
        let map_size = (heights.samples() - 1) as f64 * heights.cell_units();
        let land = self.land.get_or_insert_with(|| {
            let side = (heights.samples() - 1).clamp(16, MOST_PIXELS);
            let image = egui::ColorImage { size: [side, side], pixels: land_colors(heights, water_level, climate, side) };
            ctx.load_texture("minimap land", image, egui::TextureOptions::LINEAR)
        });
        let land_id = land.id();
        // The fog, as dark where out of sight, updated when a new snapshot brings it.
        if let (Some(fog), Some(side)) = (&snapshot.fog, fog_side) {
            if self.fog_tick != Some(snapshot.tick) {
                self.fog_tick = Some(snapshot.tick);
                let pixels = fog.iter().map(|&seen| if seen == u8::MAX { Color32::TRANSPARENT } else { Color32::from_black_alpha(130) }).collect();
                let image = egui::ColorImage { size: [side, side], pixels };
                match &mut self.fog {
                    Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                    None => self.fog = Some(ctx.load_texture("minimap fog", image, egui::TextureOptions::LINEAR)),
                }
            }
        } else {
            self.fog = None;
        }
        let fog = self.fog.as_ref().zip(fog_side).map(|(texture, side)| (texture.id(), side));
        let top = ctx.data(|data| data.get_temp::<f32>(egui::Id::new(BELOW_ECONOMY))).unwrap_or(96.0);
        let area = egui::Area::new(egui::Id::new("minimap")).anchor(Align2::LEFT_TOP, Vec2::new(4.0, top)).show(ctx, |ui| {
            hud::framed(ui, Vec2::new(8.0, 8.0), |ui| {
                let (outer, _) = ui.allocate_exact_size(Vec2::splat(MINIMAP_SIZE + GRID_LABEL), Sense::hover());
                let rect = Rect::from_min_size(outer.min + Vec2::splat(GRID_LABEL), Vec2::splat(MINIMAP_SIZE));
                let response = ui.interact(rect, egui::Id::new("minimap map"), Sense::click_and_drag());
                ui.ctx().data_mut(|data| data.insert_temp(egui::Id::new(MAP_RECT), rect));
                draw_grid_labels(ui.painter(), rect);
                let painter = ui.painter_at(rect);
                painter.image(land_id, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                if let Some((fog, side)) = fog {
                    // The fog grid can reach past the map's edge.
                    let reach = (map_size / (side as f64 * FOG_CELL_UNITS)) as f32;
                    // Its first row is the map's near edge, at the bottom.
                    painter.image(fog, rect, Rect::from_min_max(Pos2::new(0.0, reach), Pos2::new(reach, 0.0)), Color32::WHITE);
                }
                draw_grid_lines(&painter, rect);
                let raw = |value: i32| f64::from(value) / 4096.0;
                // Every dot in one mesh: a battle has thousands, and shapes one by one cost
                // more to lay out than the rest of the interface.
                let mut dots = egui::epaint::Mesh::default();
                let palette = crate::player_colors::Palette::of(ui.ctx());
                for blip in &snapshot.blips {
                    dots.add_colored_rect(Rect::from_center_size(to_minimap(rect, map_size, [raw(blip[0]), raw(blip[1])]), Vec2::splat(2.5)), Color32::from_gray(170));
                }
                for unit in &snapshot.units {
                    let at = to_minimap(rect, map_size, [raw(unit.x), raw(unit.y)]);
                    // In its player's color, or with ally colors shared, its team's or the allies' shade.
                    let color = palette.unit(unit.team, unit.owner, unit.ally).ui;
                    // A structure remembered out of sight is dimmer, as it may be gone.
                    let color = if unit.remembered { color.gamma_multiply(REMEMBERED_DIM) } else { color };
                    if unit.is_structure {
                        // A dark rim, so that structures stand apart from units.
                        dots.add_colored_rect(Rect::from_center_size(at, Vec2::splat(4.6)), Color32::from_black_alpha(200));
                        dots.add_colored_rect(Rect::from_center_size(at, Vec2::splat(3.4)), color);
                    } else {
                        dots.add_colored_rect(Rect::from_center_size(at, Vec2::splat(2.2)), color);
                    }
                }
                painter.add(egui::Shape::mesh(dots));
                // Strategic missiles in flight, marked as on the map, smaller (2026-11-25).
                let phase = (ui.input(|input| input.time) * crate::icons::NUCLEAR_PULSES).fract() as f32;
                for missile in snapshot.projectiles.iter().filter(|projectile| projectile.kind == crate::sim::world::ProjectileKind::StrategicMissile) {
                    let at = to_minimap(rect, map_size, [raw(missile.x), raw(missile.y)]);
                    for shape in crate::icons::nuclear_shapes(at, MINIMAP_NUCLEAR_RADIUS, phase) {
                        painter.add(shape);
                    }
                }
                // The camera's view.
                let corners: Vec<Pos2> = view_corners(camera, heights).into_iter().map(|point| to_minimap(rect, map_size, point)).collect();
                if corners.len() >= 3 {
                    painter.add(egui::Shape::closed_line(corners, Stroke::new(1.4_f32, Color32::WHITE)));
                }
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, hud::RIM.gamma_multiply(0.7)));
                // Only the left button moves the view: the right gives orders.
                if response.is_pointer_button_down_on() && ui.input(|input| input.pointer.primary_down()) {
                    if let Some(spot) = response.interact_pointer_pos() {
                        let [x, y] = from_minimap(rect, map_size, spot);
                        actions.push(UiAction::CenterCamera([x.round() as i32, y.round() as i32]));
                    }
                }
                if response.secondary_clicked() {
                    if let Some(spot) = response.interact_pointer_pos() {
                        let [x, y] = from_minimap(rect, map_size, spot);
                        actions.push(UiAction::MinimapOrder([x.round() as i32, y.round() as i32]));
                    }
                }
                response.on_hover_text("Click or drag to move the view. Right-click to send the selection there (or, with nothing selected, to move the view): Shift queues, Alt attack-moves, Ctrl keeps formation.");
            });
        });
        ctx.data_mut(|data| data.insert_temp(egui::Id::new(BELOW_MINIMAP), area.response.rect.bottom() + 6.0));
    }
}

/// Remembers where the economy panel ends, so that the minimap sits under it.
pub fn note_economy_bottom(ctx: &egui::Context, bottom: f32) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(BELOW_ECONOMY), bottom + 6.0));
}

/// Where the panels under the minimap start, or under the economy if there is no minimap.
pub fn below_minimap(ctx: &egui::Context) -> Option<f32> {
    ctx.data(|data| data.get_temp::<f32>(egui::Id::new(BELOW_MINIMAP)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_temperate_map_keeps_the_minimap_colors_it_always_had() {
        let palette = Palette::of(&TEMPERATE);
        assert_eq!(palette.deep, Color32::from_rgb(22, 52, 78));
        assert_eq!(palette.shallow, Color32::from_rgb(52, 108, 128));
        assert_eq!(palette.high, Color32::from_rgb(132, 132, 82));
        assert_eq!(palette.rock, Color32::from_rgb(118, 112, 104));
    }

    fn bowl() -> HeightField {
        // A 33-sample map, 20 units a cell, low in the middle and high at the edges, in steps of
        // a quarter of a unit.
        let samples = 33;
        let heights = (0..samples * samples)
            .map(|index| {
                let (x, y) = ((index % samples) as f64 - 16.0, (index / samples) as f64 - 16.0);
                ((x * x + y * y) * 0.6 - 40.0) as i16 * 4
            })
            .collect();
        HeightField::new(samples, heights, 20.0, 0.25)
    }

    #[test]
    fn the_land_picture_shows_water_in_the_lows_and_grass_above() {
        let heights = bowl();
        let side = 32;
        let colors = land_colors(&heights, 0.0, &Climate::default(), side);
        assert_eq!(colors.len(), side * side);
        let middle = colors[side / 2 * side + side / 2];
        let edge = colors[side / 2 * side + 1];
        assert!(middle.b() > middle.g() && middle.b() > middle.r(), "the bowl's bottom is under water: {middle:?}");
        assert!(edge.g() >= edge.b(), "its rim is land: {edge:?}");
    }

    #[test]
    fn minimap_spots_and_world_points_match_and_stay_on_the_map() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::splat(200.0));
        let size = 5_120.0;
        let point = [1_280.0, 3_840.0];
        let spot = to_minimap(rect, size, point);
        assert_eq!(spot, Pos2::new(60.0, 70.0), "north, the far edge, is up");
        let back = from_minimap(rect, size, spot);
        assert!((back[0] - point[0]).abs() < 1e-6 && (back[1] - point[1]).abs() < 1e-6);
        assert_eq!(from_minimap(rect, size, Pos2::new(-50.0, 500.0)), [0.0, 0.0], "a drag past the edge stops at it");
    }

    /// Clicks the middle of the minimap through real egui input, and returns what came out.
    fn click_middle(button: egui::PointerButton) -> Vec<UiAction> {
        let heights = bowl();
        let mut camera = Camera::new(640.0, [800.0, 600.0]);
        camera.look_at(320.0, 320.0, 300.0);
        camera.update(0.0, &heights);
        let snapshot = SimSnapshot::default();
        let ctx = egui::Context::default();
        let mut minimap = Minimap::default();
        // The panel sits at (4, 96), and the map starts inside its 8 point margin, past the
        // grid's letters and numbers.
        let at = Pos2::new(12.0 + GRID_LABEL + MINIMAP_SIZE / 2.0, 104.0 + GRID_LABEL + MINIMAP_SIZE / 2.0);
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 800.0));
        let press = |pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE };
        let mut actions = Vec::new();
        for events in [vec![], vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)], vec![]] {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..egui::RawInput::default() };
            let _ = ctx.run(input, |ctx| minimap.show(ctx, &camera, &heights, 0.0, &Climate::default(), &snapshot, None, &mut actions));
        }
        actions
    }

    #[test]
    fn clicking_the_minimap_moves_the_view_and_right_clicking_sends_the_selection() {
        let left = click_middle(egui::PointerButton::Primary);
        assert!(!left.is_empty() && left.iter().all(|action| *action == UiAction::CenterCamera([320, 320])), "{left:?}");
        assert_eq!(click_middle(egui::PointerButton::Secondary), [UiAction::MinimapOrder([320, 320])]);
    }

    #[test]
    fn grid_squares_are_lettered_across_and_numbered_down_from_the_top_left() {
        let size = 1000.0;
        // North is up: the map's far edge, high y, is row 1.
        assert_eq!(grid_square(size, [0.0, size]), (0, 0));
        assert_eq!(grid_square_name(0, 0), "A1");
        assert_eq!(grid_square(size, [size, 0.0]), (GRID_SQUARES - 1, GRID_SQUARES - 1));
        assert_eq!(grid_square_name(7, 7), "H8");
        assert_eq!(grid_square(size, [380.0, 620.0]), (3, 3));
        assert_eq!(grid_square(size, [-5.0, 2000.0]), (0, 0), "points past the edge fall in the edge squares");
    }

    #[test]
    fn the_view_outline_has_a_corner_for_each_corner_of_the_screen() {
        let heights = bowl();
        let mut camera = Camera::new(640.0, [800.0, 600.0]);
        camera.look_at(320.0, 320.0, 300.0);
        camera.update(0.0, &heights);
        let corners = view_corners(&camera, &heights);
        assert_eq!(corners.len(), 4);
        // Looking along +Y, the top of the screen is farther up the map than the bottom.
        assert!(corners[3][1] > corners[0][1] && corners[1][0] > corners[0][0]);
    }
}
