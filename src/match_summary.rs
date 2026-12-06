//! The match summary: what the person sees when a match against the AI ends. Who won and how
//! long it took, a row of figures for every player (what they destroyed and lost, their
//! largest army and their income), and a graph over the match of the measure picked, from the
//! figures noted each second (`observer::History`). Presentation only: it reads snapshots and
//! never reaches the simulation.

use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Vec2};

use crate::hud;
use crate::observer::{self, History, Measure};
use crate::player_colors::Palette;
use crate::sim::components::{PlayerId, Team};
use crate::sim::world::{MatchResult, SimSnapshot};
use crate::ui::UiAction;
use crate::world_tally::{self, Counts, WorldLine};

/// The window's width, in points.
const WIDTH: f32 = 560.0;
const GRAPH_HEIGHT: f32 = 150.0;
/// The table's columns after the name: their right edges from the window's left, headings and
/// what each means.
const COLUMNS: [(f32, &str, &str); 5] = [
    (250.0, "Destroyed", "Enemy units and structures they made the final hit on, and what those cost in mass."),
    (340.0, "Lost", "Their own units and structures destroyed, and what those cost in mass."),
    (410.0, "Top army", "The most their mobile units were worth at once, in mass."),
    (480.0, "Mass/s", "Their mass income a second, on average over the match."),
    (560.0, "Result", "Whether they won, lost, or were still standing at the end."),
];

/// The summary's state between frames.
#[derive(Debug, Default)]
pub struct SummaryState {
    pub measure: Measure,
    /// Put away, to look over the battlefield, with a button to bring it back.
    pub hidden: bool,
}

/// What the summary shows.
pub struct Summary<'a> {
    pub result: MatchResult,
    /// The person's team.
    pub player: Team,
    pub snapshot: &'a SimSnapshot,
    pub history: &'a History,
    /// Each player's name, by player.
    pub names: &'a [String],
    pub map: &'a str,
    /// Whether "Play again" is offered.
    pub can_restart: bool,
    /// What this match added to the world tally, and the world's totals, where it counts.
    pub world: Option<WorldLine>,
}

/// How long the match took, as minutes and seconds (hours past the hour).
pub fn match_length(tick: u32) -> String {
    let seconds = tick / 10;
    if seconds >= 3600 {
        format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

/// The title and a line under it.
pub fn headline(result: MatchResult, player: Team) -> (&'static str, &'static str, Color32) {
    match result {
        MatchResult::Winner(team) if team == player => ("Victory", "The enemy commanders have been destroyed.", hud::GAIN),
        MatchResult::Winner(_) => ("Defeat", "Your side's commanders have been destroyed.", hud::LOSS),
        MatchResult::Draw => ("Draw", "The last commanders on both sides were destroyed together.", hud::TEXT),
    }
}

/// A player's result: won, lost, or out early on the winning side.
fn player_result(result: MatchResult, team: Team, out: bool) -> (&'static str, Color32) {
    match result {
        MatchResult::Winner(winner) if winner == team && out => ("Won (out)", hud::GAIN),
        MatchResult::Winner(winner) if winner == team => ("Won", hud::GAIN),
        MatchResult::Winner(_) => ("Lost", hud::DIM_TEXT),
        MatchResult::Draw => ("Draw", hud::TEXT),
    }
}

/// The summary window, or while it is put away, a button to bring it back.
pub fn window(ctx: &egui::Context, summary: &Summary, state: &mut SummaryState, actions: &mut Vec<UiAction>) {
    let (title, line, color) = headline(summary.result, summary.player);
    if state.hidden {
        egui::Area::new(egui::Id::new("summary tab")).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 64.0)).show(ctx, |ui| {
            hud::framed(ui, Vec2::new(8.0, 6.0), |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).strong().color(color));
                    if ui.button("Show the summary").clicked() {
                        state.hidden = false;
                    }
                });
            });
        });
        return;
    }
    let palette = Palette::of(ctx);
    egui::Window::new("Match summary")
        .title_bar(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(WIDTH, 0.0))
        .frame(egui::Frame::window(&ctx.style()).fill(hud::PANEL_FILL))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(title).size(30.0).strong().color(color));
                ui.label(line);
                ui.label(RichText::new(format!("{} · {}", crate::ui::short_map_name(summary.map), match_length(summary.snapshot.tick))).color(hud::DIM_TEXT));
            });
            ui.add_space(8.0);
            table(ui, summary, &palette);
            if let Some(world) = &summary.world {
                world_line(ui, world);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new("Over the match:").color(hud::DIM_TEXT));
                for option in Measure::ALL {
                    if ui.selectable_label(state.measure == option, option.name()).on_hover_text(option.hint()).clicked() {
                        state.measure = option;
                    }
                }
            });
            let names = |player: usize| summary.names.get(player).cloned().unwrap_or_else(|| format!("Player {}", player + 1));
            observer::graph(ui, summary.snapshot, summary.history, state.measure, &palette, Vec2::new(WIDTH, GRAPH_HEIGHT), &names);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if summary.can_restart && ui.button(RichText::new("Play again").size(15.0)).clicked() {
                    actions.push(UiAction::Restart);
                }
                if ui.button(RichText::new("Save replay").size(15.0)).on_hover_text("[Ctrl+S] The match is kept in your replays already: this stars it, so that it is kept for good.").clicked() {
                    actions.push(UiAction::SaveReplay);
                }
                if ui.button(RichText::new("Look at the map").size(15.0)).on_hover_text("Put the summary away to look over the battlefield.").clicked() {
                    state.hidden = true;
                }
                if ui.button(RichText::new("Menu").size(15.0)).on_hover_text("[Esc] Settings, and leaving.").clicked() {
                    actions.push(UiAction::OpenMenu);
                }
            });
        });
}

/// "This match added 412 units built and 300 destroyed to the world tally", and the world's
/// totals under it, rolling up by this match's as they arrive.
fn world_line(ui: &mut egui::Ui, world: &WorldLine) {
    let Some(added) = world.added.filter(|added| !added.is_empty()) else { return };
    ui.add_space(8.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(format!("This match added {} to the world tally.", world_tally::describe(added))).color(hud::TEXT));
        let Some((totals, arrived)) = world.world else {
            return;
        };
        let share = arrived.elapsed().as_secs_f32() / world_tally::ROLL_SECONDS;
        // Eased, so that the digits slow as they land.
        let eased = 1.0 - (1.0 - share.min(1.0)).powi(3);
        let shown = totals.saturating_sub(added).toward(totals, eased);
        if share < 1.0 {
            ui.ctx().request_repaint();
        }
        let figure = |n: u64, what: &str| format!("{} {what}", world_tally::group_digits(n));
        let Counts { built, destroyed, commanders, missiles } = shown;
        let text = [figure(built, "built"), figure(destroyed, "destroyed"), figure(commanders, "commanders fallen"), figure(missiles, "missiles launched")].join("  ·  ");
        ui.label(RichText::new(format!("Across every match: {text}")).font(FontId::monospace(12.0)).color(hud::GLOW));
    });
}

/// A row for each player, the person's team first.
fn table(ui: &mut egui::Ui, summary: &Summary, palette: &Palette) {
    let snapshot = summary.snapshot;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 16.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.text(rect.left_center(), Align2::LEFT_CENTER, "Player", FontId::proportional(12.5), hud::GLOW);
    for (right, heading, hint) in COLUMNS {
        painter.text(Pos2::new(rect.left() + right, rect.center().y), Align2::RIGHT_CENTER, heading, FontId::proportional(12.0), hud::DIM_TEXT);
        let at = Rect::from_min_size(Pos2::new(rect.left() + right - 60.0, rect.top()), Vec2::new(60.0, rect.height()));
        ui.interact(at, egui::Id::new(("summary heading", heading)), egui::Sense::hover()).on_hover_text(hint);
    }
    let other = if summary.player == Team::Blue { Team::Red } else { Team::Blue };
    for team in [summary.player, other] {
        for (index, stats) in snapshot.player_stats.iter().enumerate() {
            let Some(player) = snapshot.players.get(index).filter(|player| player.team == team) else {
                continue;
            };
            let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 20.0), egui::Sense::hover());
            let painter = ui.painter();
            if team == summary.player {
                painter.rect_filled(rect.expand2(Vec2::new(3.0, 0.0)), 2.0, Color32::from_white_alpha(8));
            }
            painter.circle_filled(Pos2::new(rect.left() + 5.0, rect.center().y), 5.0, palette.player(team, PlayerId(index as u8)).ui);
            let name = summary.names.get(index).cloned().unwrap_or_else(|| format!("Player {}", index + 1));
            painter.text(Pos2::new(rect.left() + 15.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.0), hud::TEXT);
            let peak = summary.history.peak(index, Measure::Army).unwrap_or(stats.army).max(stats.army);
            let income = summary.history.average(index, Measure::Income).unwrap_or(stats.economy.mass_income);
            let (result, color) = player_result(summary.result, team, player.out);
            let figures = [
                (format!("{} · {}", stats.tally.kills, hud::compact(stats.tally.mass_killed)), hud::TEXT),
                (format!("{} · {}", stats.tally.losses, hud::compact(stats.tally.mass_lost)), hud::TEXT),
                (hud::compact(peak), hud::TEXT),
                (format!("+{income}"), hud::MASS),
                (result.to_string(), color),
            ];
            for ((right, _, _), (figure, color)) in COLUMNS.iter().zip(figures) {
                painter.text(Pos2::new(rect.left() + right, rect.center().y), Align2::RIGHT_CENTER, figure, FontId::monospace(12.0), color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::world::{PlayerStatsView, PlayerView};

    #[test]
    fn match_length_reads_as_minutes_then_hours() {
        assert_eq!(match_length(0), "0:00");
        assert_eq!(match_length(10 * 75), "1:15");
        assert_eq!(match_length(10 * 3_725), "1:02:05");
    }

    #[test]
    fn the_headline_is_from_the_person_s_side() {
        assert_eq!(headline(MatchResult::Winner(Team::Blue), Team::Blue).0, "Victory");
        assert_eq!(headline(MatchResult::Winner(Team::Red), Team::Blue).0, "Defeat");
        assert_eq!(headline(MatchResult::Draw, Team::Red).0, "Draw");
    }

    #[test]
    fn a_player_out_early_still_won_with_their_team() {
        assert_eq!(player_result(MatchResult::Winner(Team::Blue), Team::Blue, true).0, "Won (out)");
        assert_eq!(player_result(MatchResult::Winner(Team::Blue), Team::Red, false).0, "Lost");
    }

    #[test]
    fn history_gives_each_player_s_peak_and_average() {
        let mut history = History::default();
        for (second, army) in [(0, 100), (1, 400), (2, 250)] {
            let stats = vec![PlayerStatsView { army, ..PlayerStatsView::default() }];
            history.insert(second, stats);
        }
        assert_eq!(history.peak(0, Measure::Army), Some(400));
        assert_eq!(history.average(0, Measure::Army), Some(250));
        assert_eq!(history.peak(1, Measure::Army), None);
    }

    fn player(team: Team, out: bool) -> PlayerView {
        PlayerView { team, out, units: 0, army: 0, mass_income: None, start: None }
    }

    #[test]
    #[allow(clippy::disallowed_types)] // the world line's arrival, a wall-clock time
    fn the_summary_draws_and_its_buttons_are_offered() {
        let snapshot = SimSnapshot {
            tick: 12_345,
            match_result: Some(MatchResult::Winner(Team::Blue)),
            players: vec![player(Team::Blue, false), player(Team::Red, true)],
            player_stats: vec![PlayerStatsView::default(); 2],
            ..SimSnapshot::default()
        };
        let history = History::default();
        let names = ["You".to_string(), "Red (AI)".to_string()];
        let summary = Summary { result: MatchResult::Winner(Team::Blue), player: Team::Blue, snapshot: &snapshot, history: &history, names: &names, map: "Saddleback", can_restart: true, world: None };
        let ctx = egui::Context::default();
        let mut state = SummaryState::default();
        let mut actions = Vec::new();
        for hidden in [false, true] {
            state.hidden = hidden;
            let _ = ctx.run(egui::RawInput::default(), |ctx| window(ctx, &summary, &mut state, &mut actions));
        }
        assert!(actions.is_empty(), "nothing is chosen without a click");
        // With the world tally's line, while its totals roll up and once they have.
        state.hidden = false;
        let added = Counts { built: 40, destroyed: 12, commanders: 1, missiles: 0 };
        let world = Counts { built: 1_000, destroyed: 500, commanders: 9, missiles: 3 };
        for arrived in [web_time::Instant::now(), web_time::Instant::now() - std::time::Duration::from_secs(5)] {
            let summary = Summary { world: Some(WorldLine { added: Some(added), world: Some((world, arrived)) }), ..summary };
            let _ = ctx.run(egui::RawInput::default(), |ctx| window(ctx, &summary, &mut state, &mut actions));
        }
    }
}
