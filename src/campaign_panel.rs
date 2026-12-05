//! The campaign's interface: the briefing before a level, the objectives panel and the radio
//! while it is played, markers on the ground and the minimap for the places objectives and
//! warnings point at, and the debriefing at the end.
//!
//! This is presentation code. It shows the `CampaignStatus` each snapshot carries, which the
//! level's script (`crate::campaign::Director`) works out, and gives no orders: what it asks the
//! game to do comes back as `CampaignAction`s.

use egui::{Align2, Color32, Pos2, Rect, RichText, Stroke, Vec2};

use crate::hud;
use crate::render::camera::{Camera, HeightField};
use crate::sim::campaign::{CampaignStatus, Kind, Level, ObjectiveState, Outcome};

/// Primary objectives' markers: the HUD's brass.
const PRIMARY: Color32 = hud::GLOW;
/// Secondary objectives' markers.
const SECONDARY: Color32 = Color32::from_rgb(150, 200, 235);
/// Warnings.
const ALERT: Color32 = Color32::from_rgb(255, 96, 72);
const DONE: Color32 = Color32::from_rgb(132, 214, 92);
const PANEL_WIDTH: f32 = 330.0;
/// Room left at the right of the screen for the quick select column of portraits.
const QUICK_SELECT_CLEARANCE: f32 = 66.0;
/// How long a radio line stays up, in ticks, and how long it takes to fade at the end.
const RADIO_TICKS: u32 = 140;
const RADIO_FADE_TICKS: u32 = 30;
/// Radio lines shown at once.
const RADIO_SHOWN: usize = 3;
/// The minimap's square, as it last drew, which it leaves for markers (`minimap::MAP_RECT`).
const MINIMAP_RECT: &str = crate::minimap::MAP_RECT;
const TICKS_PER_SECOND: u32 = 10;

/// What the campaign's interface asks the game to do.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum CampaignAction {
    /// Start the clock: the player has read the briefing.
    Begin,
    /// Start the level again from the beginning.
    Restart,
    /// Move the camera over this point.
    LookAt([i32; 2]),
}

/// The interface's own state: whether the briefing is still up.
pub struct CampaignPanel {
    level: &'static Level,
    index: usize,
    level_number: usize,
    briefing: bool,
    /// The objective the player last clicked, to show its details instead of the newest's.
    focused: Option<usize>,
}

/// Minutes and seconds.
pub fn clock(tick: u32) -> String {
    let seconds = tick / TICKS_PER_SECOND;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl CampaignPanel {
    /// The panel for the level at `index` in `sim::campaign::all()`, with its briefing up.
    pub fn new(index: usize) -> Self {
        Self { level: &crate::sim::campaign::all()[index], index, level_number: index + 1, briefing: true, focused: None }
    }

    pub fn level(&self) -> &'static Level {
        self.level
    }

    /// The level's position in `sim::campaign::all()`.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Whether the briefing is up, with the clock stopped behind it.
    pub fn briefing(&self) -> bool {
        self.briefing
    }

    /// Straight into the level, as when a test runs it.
    pub fn skip_briefing(&mut self) {
        self.briefing = false;
    }

    /// Back to the briefing, for a restart.
    pub fn reset(&mut self) {
        self.briefing = true;
        self.focused = None;
    }

    /// Draws everything for this frame. `status` is the latest snapshot's, `tick` its tick.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ctx: &egui::Context, camera: &Camera, heights: &HeightField, status: Option<&CampaignStatus>, tick: u32, pixels_per_point: f32, web: bool, actions: &mut Vec<CampaignAction>) {
        let level = self.level;
        if self.briefing {
            self.show_briefing(ctx, actions);
            return;
        }
        let Some(status) = status else {
            return;
        };
        let pulse = (ctx.input(|input| input.time) * 3.0).sin().mul_add(0.25, 0.75) as f32;
        ctx.request_repaint();
        // Markers for the objectives being worked on, and the warnings.
        let painter = ctx.layer_painter(egui::LayerId::background());
        let mut minimap_marks = Vec::new();
        for (index, objective) in level.objective.iter().enumerate() {
            if status.objectives[index].0 != ObjectiveState::Active {
                continue;
            }
            let Some(area) = objective.area.as_deref().and_then(|id| level.area(id)) else {
                continue;
            };
            let color = if objective.kind == Kind::Primary { PRIMARY } else { SECONDARY };
            ground_ring(&painter, camera, heights, area.at, area.radius, color, pulse, pixels_per_point, Some(&objective.title));
            if objective.kind == Kind::Primary {
                edge_arrow(&painter, camera, heights, area.at, color, pixels_per_point);
            }
            minimap_marks.push((area.at, area.radius, color, false));
        }
        for &(area, _) in &status.alerts {
            let area = &level.area[area];
            let flash = ((ctx.input(|input| input.time) * 6.0).sin() * 0.5 + 0.5) as f32;
            ground_ring(&painter, camera, heights, area.at, area.radius, ALERT, flash.max(0.3), pixels_per_point, Some(&area.name));
            edge_arrow(&painter, camera, heights, area.at, ALERT, pixels_per_point);
            minimap_marks.push((area.at, area.radius, ALERT, true));
        }
        if let Some(rect) = ctx.data(|data| data.get_temp::<Rect>(egui::Id::new(MINIMAP_RECT))) {
            let map_size = (heights.samples() - 1) as f64 * heights.cell_units();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("campaign minimap marks"))).with_clip_rect(rect);
            for (at, radius, color, alert) in minimap_marks {
                let center = Pos2::new(rect.left() + (f64::from(at[0]) / map_size) as f32 * rect.width(), rect.bottom() - (f64::from(at[1]) / map_size) as f32 * rect.height());
                let radius = ((f64::from(radius) / map_size) as f32 * rect.width()).max(4.0);
                let strength = if alert { pulse } else { 1.0 };
                painter.circle_stroke(center, radius + 1.0, Stroke::new(3.0_f32, Color32::from_black_alpha(140)));
                painter.circle_stroke(center, radius, Stroke::new(1.8_f32, color.gamma_multiply(strength)));
            }
        }
        self.show_objectives(ctx, status, tick, actions);
        show_radio(ctx, level, status, tick);
        if let Some((outcome, at)) = status.outcome {
            self.show_debriefing(ctx, status, outcome, at, web, actions);
        }
    }

    fn show_briefing(&mut self, ctx: &egui::Context, actions: &mut Vec<CampaignAction>) {
        let level = self.level;
        egui::Area::new(egui::Id::new("campaign briefing")).anchor(Align2::CENTER_CENTER, Vec2::ZERO).order(egui::Order::Foreground).show(ctx, |ui| {
            hud::framed(ui, Vec2::new(22.0, 18.0), |ui| {
                ui.set_width(560.0);
                ui.label(RichText::new(format!("MISSION {}", self.level_number)).size(12.0).color(hud::GLOW).strong());
                ui.label(RichText::new(&level.title).size(28.0).strong().color(hud::TEXT));
                ui.add_space(8.0);
                for paragraph in &level.briefing {
                    ui.label(RichText::new(paragraph).size(14.5).color(hud::TEXT));
                    ui.add_space(6.0);
                }
                ui.add_space(4.0);
                ui.label(RichText::new("OBJECTIVES").size(12.0).color(hud::GLOW).strong());
                for objective in level.objective.iter().filter(|objective| objective.after.is_none()) {
                    ui.label(RichText::new(format!("\u{25c7}  {}", objective.title)).size(14.5).color(if objective.kind == Kind::Primary { PRIMARY } else { SECONDARY }));
                }
                ui.label(RichText::new("More will come as the mission goes on. Don't lose your command rig.").size(13.0).color(hud::DIM_TEXT));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let begin = ui.add(egui::Button::new(RichText::new("Begin mission").size(16.0).strong()).min_size(Vec2::new(170.0, 34.0)));
                    if begin.clicked() || ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        self.briefing = false;
                        actions.push(CampaignAction::Begin);
                    }
                    ui.label(RichText::new("or press Enter").size(12.0).color(hud::DIM_TEXT));
                });
            });
        });
    }

    fn show_objectives(&mut self, ctx: &egui::Context, status: &CampaignStatus, tick: u32, actions: &mut Vec<CampaignAction>) {
        let level = self.level;
        // The objective whose details show: the one clicked while it is still being worked on,
        // or else the newest primary one given.
        let focused = self.focused.filter(|&index| status.objectives[index].0 == ObjectiveState::Active).or_else(|| {
            let active = |kind: Kind| level.objective.iter().enumerate().rev().find(|(index, objective)| objective.kind == kind && status.objectives[*index].0 == ObjectiveState::Active).map(|(index, _)| index);
            active(Kind::Primary).or_else(|| active(Kind::Secondary))
        });
        hud::panel(ctx, "campaign objectives", Align2::RIGHT_TOP, Vec2::new(-QUICK_SELECT_CLEARANCE, 92.0), |ui| {
            ui.set_width(PANEL_WIDTH);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("MISSION {} \u{00b7} {}", self.level_number, level.title.to_uppercase())).size(12.0).color(hud::GLOW).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(clock(tick)).size(12.0).color(hud::DIM_TEXT).monospace());
                });
            });
            ui.add_space(2.0);
            for kind in [Kind::Primary, Kind::Secondary] {
                let shown: Vec<usize> = (0..level.objective.len()).filter(|&index| level.objective[index].kind == kind && status.objectives[index].0 != ObjectiveState::Hidden).collect();
                if shown.is_empty() {
                    continue;
                }
                ui.add_space(4.0);
                ui.label(RichText::new(if kind == Kind::Primary { "PRIMARY" } else { "SECONDARY" }).size(11.0).color(hud::DIM_TEXT));
                for index in shown {
                    let objective = &level.objective[index];
                    let (state, note) = &status.objectives[index];
                    let done = matches!(state, ObjectiveState::Done(_));
                    let color = if done {
                        DONE.gamma_multiply(0.8)
                    } else if kind == Kind::Primary {
                        PRIMARY
                    } else {
                        SECONDARY
                    };
                    let mark = if done { "\u{2714}" } else { "\u{25c7}" };
                    let mut title = RichText::new(format!("{mark}  {}", objective.title)).size(14.5).color(color);
                    if done {
                        title = title.strikethrough();
                    }
                    let response = ui.add(egui::Label::new(title).sense(egui::Sense::click()));
                    if response.clicked() && !done {
                        self.focused = Some(index);
                        if let Some(area) = objective.area.as_deref().and_then(|id| level.area(id)) {
                            actions.push(CampaignAction::LookAt(area.at));
                        }
                    }
                    if objective.area.is_some() && !done {
                        response.on_hover_text("Click to look there");
                    }
                    if let Some(note) = note {
                        ui.label(RichText::new(format!("      {note}")).size(12.5).color(hud::DIM_TEXT));
                    }
                    if Some(index) == focused {
                        ui.indent("campaign objective details", |ui| {
                            ui.label(crate::ui::bold_keys(&objective.text));
                        });
                        ui.add_space(2.0);
                    }
                }
            }
        });
    }

    fn show_debriefing(&mut self, ctx: &egui::Context, status: &CampaignStatus, outcome: Outcome, at: u32, web: bool, actions: &mut Vec<CampaignAction>) {
        let level = self.level;
        let won = outcome == Outcome::Won;
        // A veil over the battlefield, so that the result reads as the end.
        ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("campaign veil"))).rect_filled(ctx.screen_rect(), 0.0, Color32::from_black_alpha(110));
        egui::Area::new(egui::Id::new("campaign debriefing")).anchor(Align2::CENTER_CENTER, Vec2::ZERO).order(egui::Order::Foreground).show(ctx, |ui| {
            hud::framed(ui, Vec2::new(22.0, 18.0), |ui| {
                ui.set_width(460.0);
                ui.label(RichText::new(format!("MISSION {} \u{00b7} {}", self.level_number, level.title.to_uppercase())).size(12.0).color(hud::GLOW).strong());
                ui.label(RichText::new(if won { "Mission complete" } else { "Mission failed" }).size(28.0).strong().color(if won { DONE } else { ALERT }));
                ui.add_space(6.0);
                ui.label(RichText::new(if won { &level.victory } else { &level.defeat }).size(14.5).color(hud::TEXT));
                ui.add_space(10.0);
                let secondary: Vec<usize> = (0..level.objective.len()).filter(|&index| level.objective[index].kind == Kind::Secondary).collect();
                let secondary_done = secondary.iter().filter(|&&index| matches!(status.objectives[index].0, ObjectiveState::Done(_))).count();
                egui::Grid::new("campaign results").num_columns(2).spacing(Vec2::new(24.0, 4.0)).show(ui, |ui| {
                    ui.label(RichText::new("Time").color(hud::DIM_TEXT));
                    ui.label(RichText::new(clock(at)).color(hud::TEXT).monospace());
                    ui.end_row();
                    ui.label(RichText::new("Secondary objectives").color(hud::DIM_TEXT));
                    ui.label(RichText::new(format!("{secondary_done} of {}", secondary.len())).color(hud::TEXT));
                    ui.end_row();
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let again = if won { "Play it again" } else { "Try again" };
                    if ui.add(egui::Button::new(RichText::new(again).size(15.0).strong()).min_size(Vec2::new(140.0, 30.0))).clicked() {
                        actions.push(CampaignAction::Restart);
                    }
                    if web {
                        ui.hyperlink_to(RichText::new("Back to the main page").size(14.0), "./");
                    }
                });
            });
        });
    }
}

/// The last few radio lines, at the top of the screen in the middle, fading out.
fn show_radio(ctx: &egui::Context, level: &Level, status: &CampaignStatus, tick: u32) {
    let recent: Vec<&(u32, usize, String)> = status.radio.iter().filter(|(said, _, _)| tick < said + RADIO_TICKS).collect();
    let recent = &recent[recent.len().saturating_sub(RADIO_SHOWN)..];
    if recent.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::new("campaign radio")).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 132.0)).interactable(false).show(ctx, |ui| {
        ui.set_max_width(560.0);
        for (said, who, text) in recent {
            let left = (said + RADIO_TICKS).saturating_sub(tick);
            let fade = (left as f32 / RADIO_FADE_TICKS as f32).min(1.0);
            let speaker = &level.speaker[*who];
            let [r, g, b] = speaker.color;
            egui::Frame::none().fill(Color32::from_black_alpha((170.0 * fade) as u8)).inner_margin(egui::Margin::symmetric(10.0, 5.0)).rounding(3.0).show(ui, |ui| {
                ui.label(RichText::new(&speaker.name).size(12.0).strong().color(Color32::from_rgb(r, g, b).gamma_multiply(fade)));
                ui.label(RichText::new(text).size(14.5).color(hud::TEXT.gamma_multiply(fade)));
            });
            ui.add_space(3.0);
        }
    });
}

fn screen(camera: &Camera, heights: &HeightField, x: f64, y: f64, pixels_per_point: f32) -> Option<Pos2> {
    camera.world_to_screen([x, y, heights.height_at(x, y)]).map(|pixels| Pos2::new(pixels[0] as f32 / pixels_per_point, pixels[1] as f32 / pixels_per_point))
}

/// A ring on the ground, faintly filled, with a label over its middle.
#[allow(clippy::too_many_arguments)]
fn ground_ring(painter: &egui::Painter, camera: &Camera, heights: &HeightField, at: [i32; 2], radius: i32, color: Color32, strength: f32, pixels_per_point: f32, label: Option<&str>) {
    const SEGMENTS: usize = 72;
    let (x, y, radius) = (f64::from(at[0]), f64::from(at[1]), f64::from(radius));
    let points: Vec<Option<Pos2>> = (0..=SEGMENTS)
        .map(|index| {
            let angle = index as f64 / SEGMENTS as f64 * std::f64::consts::TAU;
            screen(camera, heights, x + radius * angle.cos(), y + radius * angle.sin(), pixels_per_point)
        })
        .collect();
    if points.iter().all(Option::is_some) {
        let outline: Vec<Pos2> = points.iter().flatten().copied().collect();
        painter.add(egui::Shape::convex_polygon(outline, color.gamma_multiply(0.08 * strength), Stroke::NONE));
    }
    for pair in points.windows(2) {
        if let [Some(from), Some(to)] = pair {
            painter.line_segment([*from, *to], Stroke::new(5.0_f32, Color32::from_black_alpha(90)));
            painter.line_segment([*from, *to], Stroke::new(2.5_f32, color.gamma_multiply(strength)));
        }
    }
    if let (Some(label), Some(center)) = (label, screen(camera, heights, x, y, pixels_per_point)) {
        let font = egui::FontId::proportional(15.0);
        let galley = painter.layout_no_wrap(label.to_string(), font, color);
        let rect = Rect::from_center_size(center - Vec2::new(0.0, 18.0), galley.size() + Vec2::new(14.0, 6.0));
        painter.rect_filled(rect, 3.0, Color32::from_black_alpha(160));
        painter.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, color.gamma_multiply(0.7)));
        painter.galley(rect.center() - galley.size() / 2.0, galley, color);
        painter.circle_filled(center, 4.0, color.gamma_multiply(strength));
    }
}

/// An arrow at the edge of the screen pointing at a marker that is off it.
fn edge_arrow(painter: &egui::Painter, camera: &Camera, heights: &HeightField, at: [i32; 2], color: Color32, pixels_per_point: f32) {
    const MARGIN: f32 = 46.0;
    let viewport = camera.viewport();
    let screen_size = Vec2::new(viewport[0] as f32 / pixels_per_point, viewport[1] as f32 / pixels_per_point);
    let center = Pos2::new(screen_size.x / 2.0, screen_size.y / 2.0);
    let (x, y) = (f64::from(at[0]), f64::from(at[1]));
    let target = screen(camera, heights, x, y, pixels_per_point);
    let inner = Rect::from_min_max(Pos2::new(MARGIN, MARGIN + 60.0), Pos2::new(screen_size.x - MARGIN, screen_size.y - MARGIN - 120.0));
    let direction = match target {
        Some(point) if inner.contains(point) => return,
        Some(point) => point - center,
        // Behind the camera: point the way it lies on the ground from the view's focus.
        None => {
            let focus = camera.focus();
            Vec2::new((x - focus[0]) as f32, -(y - focus[1]) as f32)
        }
    };
    if direction.length() < 1.0 {
        return;
    }
    let direction = direction.normalized();
    // Where the line from the middle leaves the inner rectangle.
    let half = inner.size() / 2.0;
    let scale = (half.x / direction.x.abs().max(1e-3)).min(half.y / direction.y.abs().max(1e-3));
    let tip = inner.center() + direction * scale;
    let side = Vec2::new(-direction.y, direction.x);
    let points = vec![tip + direction * 12.0, tip - direction * 6.0 + side * 9.0, tip - direction * 6.0 - side * 9.0];
    painter.add(egui::Shape::convex_polygon(points.clone(), Color32::from_black_alpha(150), Stroke::new(4.0_f32, Color32::from_black_alpha(120))));
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}
