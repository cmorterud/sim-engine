//! The tutorial's interface: a panel that walks the player through a lesson's steps
//! (`crate::sim::lessons`, data/tutorial.toml), moving on as each is done, a ring on the ground
//! for steps that send units somewhere, and buttons to retry a lesson or move to the next.
//!
//! This is presentation code. It only reads what the player can see, the snapshot, the selection
//! and the camera, and gives no orders: the player plays every step.

use std::sync::Arc;

use egui::{Align2, Color32, Pos2, Stroke, Vec2};

use crate::render::camera::{Camera, HeightField};
use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::components::{SimId, Team};
use crate::sim::lessons::{Goal, Lesson, Step};
use crate::sim::world::{MatchResult, SimSnapshot, UnitView};

/// How far the camera has to move, in world units, for a pan step.
pub const PAN_DISTANCE: f64 = 400.0;
/// How many times higher or lower the camera has to go for a zoom step.
pub const ZOOM_FACTOR: f64 = 1.6;
/// Raw `Fp` units in a world unit.
const RAW_PER_UNIT: f64 = 4096.0;
/// The ring's color: the green of a go-here marker.
const RING_COLOR: Color32 = Color32::from_rgb(120, 235, 140);
const PANEL_WIDTH: f32 = 360.0;
/// Room left at the right of the screen for the quick select column of portraits.
const QUICK_SELECT_CLEARANCE: f32 = 66.0;

/// What the player sees this frame, which is everything a step is checked against.
pub struct Seen<'a> {
    pub snapshot: &'a SimSnapshot,
    pub selected: &'a [SimId],
    pub db: &'a BlueprintDb,
    /// The camera's focus on the ground, in world units, and its altitude.
    pub focus: [f64; 2],
    pub altitude: f64,
}

/// Where the camera was when a step began, for the pan and zoom steps.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CameraStart {
    pub focus: [f64; 2],
    pub altitude: f64,
}

/// How far along a step is, for the panel: done, and a count to show if it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: bool,
    pub note: Option<String>,
}

fn is_players(unit: &UnitView) -> bool {
    unit.team == Team::Blue && !unit.ally && !unit.remembered
}

fn of_unit(unit: &UnitView, wanted: Option<BlueprintId>) -> bool {
    wanted.is_none_or(|id| unit.blueprint == id.0)
}

/// How far along `step` is, from what the player sees. `start` is where the camera was when the
/// step began. A `next` step is never done here: the player presses Next.
pub fn progress(step: &Step, seen: &Seen, start: CameraStart) -> Progress {
    let wanted = step.unit.as_deref().and_then(|key| seen.db.find(key));
    let count = step.count() as usize;
    let counted = |have: usize, what: &str| Progress { done: have >= count, note: (count > 1).then(|| format!("{} of {count} {what}", have.min(count))) };
    match step.goal {
        Goal::Next => Progress { done: false, note: None },
        Goal::Pan => {
            let moved = (seen.focus[0] - start.focus[0]).hypot(seen.focus[1] - start.focus[1]);
            Progress { done: moved >= PAN_DISTANCE, note: None }
        }
        Goal::Zoom => {
            let ratio = seen.altitude / start.altitude.max(1.0);
            Progress { done: !(1.0 / ZOOM_FACTOR..=ZOOM_FACTOR).contains(&ratio), note: None }
        }
        Goal::Select => {
            let have = seen.snapshot.units.iter().filter(|unit| is_players(unit) && of_unit(unit, wanted) && seen.selected.contains(&unit.id)).count();
            counted(have, "selected")
        }
        Goal::Reach => {
            let ([x, y], radius) = (step.at.unwrap_or_default(), f64::from(step.radius.unwrap_or_default()));
            let inside = |unit: &&UnitView| (f64::from(unit.x) / RAW_PER_UNIT - f64::from(x)).hypot(f64::from(unit.y) / RAW_PER_UNIT - f64::from(y)) <= radius;
            let have = seen.snapshot.units.iter().filter(|unit| is_players(unit) && !unit.is_structure && of_unit(unit, wanted)).filter(inside).count();
            counted(have, "in the ring")
        }
        Goal::Destroy => {
            let left = seen.snapshot.units.iter().filter(|unit| unit.team == Team::Red && !unit.remembered).count();
            // The first snapshots can come before the world has anything in it to see.
            let started = seen.snapshot.tick > 0;
            Progress { done: started && left == 0, note: (left > 0).then(|| format!("{left} enemies left")) }
        }
        Goal::Have => {
            let have = seen.snapshot.units.iter().filter(|unit| is_players(unit) && of_unit(unit, wanted) && unit.built_permille >= 1000).count();
            counted(have, "built")
        }
    }
}

/// Whether the player has lost the lesson: their commander destroyed, or, where the lesson says,
/// every unit they had, with enemies still about.
pub fn failed(lesson: &Lesson, snapshot: &SimSnapshot) -> bool {
    if matches!(snapshot.match_result, Some(MatchResult::Winner(Team::Red) | MatchResult::Draw)) {
        return true;
    }
    if !lesson.fail_if_wiped || snapshot.tick == 0 {
        return false;
    }
    let players = snapshot.units.iter().filter(|unit| is_players(unit) && !unit.is_structure).count();
    let enemies = snapshot.units.iter().filter(|unit| unit.team == Team::Red && !unit.remembered).count();
    players == 0 && enemies > 0
}

/// What the panel asks the game to do.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TutorialAction {
    /// Start the lesson at this position from the beginning.
    Start(usize),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum State {
    Playing,
    Done,
    Failed,
}

/// The tutorial under way: which lesson, which step, and how it stands.
pub struct Tutorial {
    lessons: Vec<Arc<Lesson>>,
    lesson: usize,
    step: usize,
    state: State,
    camera_start: Option<CameraStart>,
    note: Option<String>,
    /// The tick of the snapshot the lesson last saw: a lower one means the match restarted.
    last_tick: u32,
}

impl Tutorial {
    /// The tutorial, starting at the lesson at `lesson`.
    pub fn new(lessons: Vec<Lesson>, lesson: usize) -> Self {
        let lessons: Vec<Arc<Lesson>> = lessons.into_iter().map(Arc::new).collect();
        let lesson = lesson.min(lessons.len().saturating_sub(1));
        Self { lessons, lesson, step: 0, state: State::Playing, camera_start: None, note: None, last_tick: 0 }
    }

    /// The lesson being played, to build its match.
    pub fn lesson(&self) -> Arc<Lesson> {
        Arc::clone(&self.lessons[self.lesson])
    }

    pub fn lesson_index(&self) -> usize {
        self.lesson
    }

    pub fn step_index(&self) -> usize {
        self.step
    }

    pub fn lesson_count(&self) -> usize {
        self.lessons.len()
    }

    /// Whether the lesson's last step is done.
    pub fn lesson_done(&self) -> bool {
        self.state == State::Done
    }

    /// Moves to the lesson at `index`, from its first step. The game restarts the match with it.
    pub fn start(&mut self, index: usize) {
        self.lesson = index.min(self.lessons.len() - 1);
        self.step = 0;
        self.state = State::Playing;
        self.camera_start = None;
        self.note = None;
        self.last_tick = 0;
    }

    fn current_step(&self) -> Option<&Step> {
        self.lessons[self.lesson].step.get(self.step)
    }

    fn advance(&mut self) {
        self.step += 1;
        self.camera_start = None;
        self.note = None;
        if self.step >= self.lessons[self.lesson].step.len() {
            self.state = State::Done;
        }
    }

    /// Checks the current step against what the player sees, and moves on if it is done. Steps
    /// done at once, such as a selection already made, all pass in one frame.
    pub fn update(&mut self, seen: &Seen) {
        if seen.snapshot.tick < self.last_tick {
            // The match restarted under the lesson, as Play again does.
            self.start(self.lesson);
        }
        self.last_tick = seen.snapshot.tick;
        if self.state != State::Playing {
            return;
        }
        if failed(&self.lessons[self.lesson], seen.snapshot) {
            self.state = State::Failed;
            return;
        }
        let lesson = Arc::clone(&self.lessons[self.lesson]);
        while let Some(step) = lesson.step.get(self.step) {
            let start = *self.camera_start.get_or_insert(CameraStart { focus: seen.focus, altitude: seen.altitude });
            let progress = progress(step, seen, start);
            if !progress.done {
                self.note = progress.note;
                return;
            }
            self.advance();
        }
    }

    /// Draws the panel and the current step's ring, and handles Next. Asks for a lesson to start
    /// through `actions`.
    pub fn show(&mut self, ctx: &egui::Context, camera: &Camera, heights: &HeightField, db: &BlueprintDb, pixels_per_point: f32, actions: &mut Vec<TutorialAction>) {
        if self.state == State::Playing {
            if let Some((at, radius)) = self.current_step().and_then(|step| Some((step.at?, step.radius?))) {
                draw_ring(ctx, camera, heights, at, radius, pixels_per_point);
            }
        }
        let lesson = Arc::clone(&self.lessons[self.lesson]);
        let mut next = false;
        // On the right, under the score panel and left of the quick select column.
        egui::Area::new(egui::Id::new("tutorial")).anchor(Align2::RIGHT_TOP, Vec2::new(-QUICK_SELECT_CLEARANCE, 92.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(PANEL_WIDTH);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Lesson {} of {}", self.lesson + 1, self.lessons.len())).size(12.0).weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("Lessons", |ui| {
                            for (index, other) in self.lessons.iter().enumerate() {
                                if ui.selectable_label(index == self.lesson, format!("{}. {}", index + 1, other.title)).clicked() {
                                    actions.push(TutorialAction::Start(index));
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                });
                ui.label(egui::RichText::new(&lesson.title).size(20.0).strong());
                ui.add_space(4.0);
                match self.state {
                    State::Playing => {
                        if self.step == 0 {
                            ui.label(egui::RichText::new(crate::sim::lessons::fill(&lesson.intro, db)).italics());
                            ui.add_space(6.0);
                        }
                        let Some(step) = self.current_step() else {
                            return;
                        };
                        ui.label(egui::RichText::new(format!("Step {} of {}", self.step + 1, lesson.step.len())).size(12.0).weak());
                        ui.label(crate::ui::bold_keys(&crate::input::hotkeys::relabel(&step.text(db))));
                        let goal = step.goal;
                        if let Some(note) = &self.note {
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(note).color(RING_COLOR));
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if goal == Goal::Next {
                                next = ui.button("Next").clicked();
                            } else if ui.small_button("Skip step").clicked() {
                                next = true;
                            }
                            if ui.small_button("Restart lesson").clicked() {
                                actions.push(TutorialAction::Start(self.lesson));
                            }
                        });
                    }
                    State::Done => {
                        ui.label(egui::RichText::new("Lesson complete").color(RING_COLOR).strong());
                        ui.label(crate::sim::lessons::fill(&lesson.outro, db));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if self.lesson + 1 < self.lessons.len() && ui.button(format!("Next lesson: {}", self.lessons[self.lesson + 1].title)).clicked() {
                                actions.push(TutorialAction::Start(self.lesson + 1));
                            }
                            if ui.small_button("Play it again").clicked() {
                                actions.push(TutorialAction::Start(self.lesson));
                            }
                        });
                    }
                    State::Failed => {
                        ui.label(egui::RichText::new("Not this time").color(Color32::from_rgb(255, 140, 120)).strong());
                        ui.label("Your units were destroyed. Have another go: the hints in the last step say how to win it.");
                        ui.add_space(6.0);
                        if ui.button("Try again").clicked() {
                            actions.push(TutorialAction::Start(self.lesson));
                        }
                    }
                }
            });
        });
        if next {
            self.advance();
        }
    }
}

/// A pulsing ring on the ground where a step sends units.
fn draw_ring(ctx: &egui::Context, camera: &Camera, heights: &HeightField, at: [i32; 2], radius: i32, pixels_per_point: f32) {
    const SEGMENTS: usize = 72;
    let painter = ctx.layer_painter(egui::LayerId::background());
    let (x, y, radius) = (f64::from(at[0]), f64::from(at[1]), f64::from(radius));
    let pulse = (ctx.input(|input| input.time) * 3.0).sin().mul_add(0.25, 0.75) as f32;
    ctx.request_repaint();
    let points: Vec<Option<Pos2>> = (0..=SEGMENTS)
        .map(|index| {
            let angle = index as f64 / SEGMENTS as f64 * std::f64::consts::TAU;
            let (px, py) = (x + radius * angle.cos(), y + radius * angle.sin());
            camera.world_to_screen([px, py, heights.height_at(px, py)]).map(|pixels| Pos2::new(pixels[0] as f32 / pixels_per_point, pixels[1] as f32 / pixels_per_point))
        })
        .collect();
    // A faint fill, so that the ring reads as a place even zoomed far out.
    if points.iter().all(Option::is_some) {
        let outline: Vec<Pos2> = points.iter().flatten().copied().collect();
        painter.add(egui::Shape::convex_polygon(outline, RING_COLOR.gamma_multiply(0.12 * pulse), Stroke::NONE));
    }
    for pair in points.windows(2) {
        if let [Some(from), Some(to)] = pair {
            painter.line_segment([*from, *to], Stroke::new(5.0_f32, Color32::from_black_alpha(90)));
            painter.line_segment([*from, *to], Stroke::new(2.5_f32, RING_COLOR.gamma_multiply(pulse)));
        }
    }
    if let Some(center) = camera.world_to_screen([x, y, heights.height_at(x, y)]) {
        let center = Pos2::new(center[0] as f32 / pixels_per_point, center[1] as f32 / pixels_per_point);
        painter.circle_filled(center, 4.0, RING_COLOR.gamma_multiply(pulse));
    }
}
