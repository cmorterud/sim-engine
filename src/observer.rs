//! Observer mode: what a watcher of an AI match or a replay sees of every player, under the
//! score panel. Each player's economy, army and what they have destroyed and lost, a graph of
//! one of them over the match, and picking a player to see through their team's eyes, with
//! their own economy at the top left. Presentation only: it reads snapshots
//! (`SimSnapshot::player_stats`) and never reaches the simulation.

use std::collections::BTreeMap;

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};

use crate::hud;
use crate::player_colors::Palette;
use crate::sim::components::{PlayerId, Team};
use crate::sim::world::{PlayerStatsView, SimSnapshot};
use crate::ui::UiAction;

/// What the graph shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Measure {
    /// What each player's mobile units cost, in mass.
    #[default]
    Army,
    /// Mass income a second.
    Income,
    /// Mass of enemy units and structures destroyed, all match.
    Destroyed,
    /// Mass of their own lost, all match.
    Lost,
}

impl Measure {
    pub const ALL: [Self; 4] = [Self::Army, Self::Income, Self::Destroyed, Self::Lost];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Army => "Army",
            Self::Income => "Income",
            Self::Destroyed => "Destroyed",
            Self::Lost => "Lost",
        }
    }

    pub const fn hint(self) -> &'static str {
        match self {
            Self::Army => "What each player's mobile units cost, in mass.",
            Self::Income => "Each player's mass income a second.",
            Self::Destroyed => "The mass of enemy units and structures each player has destroyed, all match.",
            Self::Lost => "The mass of each player's own units and structures destroyed, all match.",
        }
    }

    pub fn of(self, stats: &PlayerStatsView) -> i64 {
        match self {
            Self::Army => stats.army,
            Self::Income => stats.economy.mass_income,
            Self::Destroyed => stats.tally.mass_killed,
            Self::Lost => stats.tally.mass_lost,
        }
    }
}

/// Each player's figures once a second of the match, for the graph. A replay that seeks back
/// plays the same match again, so what was noted stays true; seeking ahead leaves a gap.
#[derive(Default)]
pub struct History {
    seconds: BTreeMap<u32, Vec<PlayerStatsView>>,
}

impl History {
    /// Notes a snapshot's figures, once for each second of the match.
    pub fn note(&mut self, snapshot: &SimSnapshot) {
        if snapshot.tick.is_multiple_of(10) && !snapshot.player_stats.is_empty() {
            self.seconds.entry(snapshot.tick / 10).or_insert_with(|| snapshot.player_stats.clone());
        }
    }

    /// Notes one second's figures from elsewhere, as `backfill` sends them.
    pub fn insert(&mut self, second: u32, stats: Vec<PlayerStatsView>) {
        self.seconds.entry(second).or_insert(stats);
    }

    pub fn clear(&mut self) {
        self.seconds.clear();
    }

    /// One player's measure, second by second, where noted.
    pub fn series(&self, player: usize, measure: Measure) -> Vec<(u32, i64)> {
        self.seconds.iter().filter_map(|(&second, players)| players.get(player).map(|stats| (second, measure.of(stats)))).collect()
    }

    /// The highest a player's measure reached, where noted.
    pub fn peak(&self, player: usize, measure: Measure) -> Option<i64> {
        self.series(player, measure).into_iter().map(|(_, value)| value).max()
    }

    /// A player's measure averaged over the seconds noted.
    pub fn average(&self, player: usize, measure: Measure) -> Option<i64> {
        let series = self.series(player, measure);
        let count = i64::try_from(series.len()).ok().filter(|&count| count > 0)?;
        Some(series.iter().map(|&(_, value)| value).sum::<i64>() / count)
    }

    /// The last second noted.
    pub fn last_second(&self) -> Option<u32> {
        self.seconds.keys().next_back().copied()
    }
}

/// Plays a replay through without drawing it, on a thread of its own, and sends each player's
/// figures once a second of the match, so that the graph covers the whole replay from the start
/// whatever is being watched. It stops when the receiver goes. Not in the browser, which has no
/// threads to spare; there the graph fills in as the replay plays.
#[cfg(not(target_arch = "wasm32"))]
pub fn backfill(replay: &'static crate::replay::Replay) -> std::sync::mpsc::Receiver<(u32, Vec<PlayerStatsView>)> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let started = std::thread::Builder::new().name("replay figures".into()).spawn(move || {
        let Ok(scenario) = replay.scenario() else {
            return;
        };
        let mut world = scenario.world;
        loop {
            if world.current_tick.is_multiple_of(10) && sender.send((world.current_tick / 10, world.player_stats())).is_err() {
                return;
            }
            if world.current_tick >= replay.end.tick {
                return;
            }
            replay.step(&mut world);
        }
    });
    if let Err(error) = started {
        eprintln!("the replay's graph fills in as it plays: {error}");
    }
    receiver
}

/// What the observer panel shows and lets the watcher change.
pub struct ObserverState<'a> {
    /// Each player's name, by player.
    pub names: &'a [String],
    /// The player picked, whose team's sight the match is seen through.
    pub focus: Option<usize>,
    pub measure: Measure,
}

/// A player's name in a match nobody named them in: "Blue 2 (AI)", or "You" for the person.
pub fn default_name(players: &[Team], slot: usize, human: bool) -> String {
    let team = players[slot];
    let number = players[..slot].iter().filter(|&&other| other == team).count() + 1;
    let side = if team == Team::Blue { "Blue" } else { "Red" };
    if human && slot == 0 {
        "You".to_string()
    } else if players.iter().filter(|&&other| other == team).count() == 1 {
        format!("{side} (AI)")
    } else {
        format!("{side} {number} (AI)")
    }
}

/// How wide the panel's contents are, in points.
const WIDTH: f32 = 330.0;
/// The graph's height, in points.
const GRAPH_HEIGHT: f32 = 96.0;
/// The table's columns after the name: their right edges, from the panel's left, and headings.
const COLUMNS: [(f32, &str, &str); 5] = [
    (168.0, "Mass/s", "Mass income a second."),
    (214.0, "Energy/s", "Energy income a second."),
    (256.0, "Army", "What their mobile units cost, in mass."),
    (293.0, "Kills", "Enemy units and structures they made the final hit on."),
    (330.0, "Lost", "Their own units and structures destroyed."),
];

/// The observer panel, on the right under the score panel. A click on a player sees through
/// their team's eyes, and another click on them goes back to seeing everything.
pub fn panel(ctx: &egui::Context, snapshot: &SimSnapshot, history: &History, state: &ObserverState, measure: &mut Measure, actions: &mut Vec<UiAction>) {
    if snapshot.player_stats.is_empty() {
        return;
    }
    let palette = Palette::of(ctx);
    let top = crate::ui::below_score_top(ctx);
    hud::panel(ctx, "observer", Align2::RIGHT_TOP, Vec2::new(-4.0, top), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.set_width(WIDTH);
        // Headings.
        let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 16.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.text(rect.left_center(), Align2::LEFT_CENTER, "Players", FontId::proportional(12.5), hud::GLOW);
        for (right, heading, hint) in COLUMNS {
            let at = Rect::from_min_size(Pos2::new(rect.left() + right - 40.0, rect.top()), Vec2::new(40.0, rect.height()));
            painter.text(Pos2::new(rect.left() + right, rect.center().y), Align2::RIGHT_CENTER, heading, FontId::proportional(11.0), hud::DIM_TEXT);
            ui.interact(at, egui::Id::new(("observer heading", heading)), egui::Sense::hover()).on_hover_text(hint);
        }
        // A row each player, by team.
        for team in [Team::Blue, Team::Red] {
            for (index, stats) in snapshot.player_stats.iter().enumerate().filter(|(index, _)| snapshot.players.get(*index).is_some_and(|player| player.team == team)) {
                let color = palette.player(team, PlayerId(index as u8)).ui;
                let out = snapshot.players.get(index).is_some_and(|player| player.out);
                let focused = state.focus == Some(index);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(WIDTH, 18.0), egui::Sense::click());
                let painter = ui.painter();
                if focused || response.hovered() {
                    painter.rect_filled(rect.expand2(Vec2::new(3.0, 0.0)), 2.0, if focused { Color32::from_rgb(64, 54, 32) } else { Color32::from_white_alpha(10) });
                }
                painter.circle_filled(Pos2::new(rect.left() + 5.0, rect.center().y), 4.5, color);
                let name = state.names.get(index).cloned().unwrap_or_else(|| format!("Player {}", index + 1));
                let text = if out { hud::DIM_TEXT } else { hud::TEXT };
                painter.text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, name.clone(), FontId::proportional(12.0), text);
                let figures = [
                    format!("+{}", stats.economy.mass_income),
                    format!("+{}", hud::compact(stats.economy.energy_income)),
                    hud::compact(stats.army),
                    stats.tally.kills.to_string(),
                    stats.tally.losses.to_string(),
                ];
                for ((right, _, _), figure) in COLUMNS.iter().zip(figures) {
                    painter.text(Pos2::new(rect.left() + right, rect.center().y), Align2::RIGHT_CENTER, figure, FontId::monospace(11.5), text);
                }
                let hint = if focused { format!("Seeing through {name}'s team's eyes, with {name}'s economy. Click to see everything again.") } else { format!("See through {name}'s team's eyes, with {name}'s economy.") };
                if response.on_hover_text(hint).clicked() {
                    actions.push(UiAction::WatchPlayer(if focused { None } else { Some(index) }));
                }
            }
        }
        ui.add_space(4.0);
        // Which measure the graph shows.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for option in Measure::ALL {
                if ui.selectable_label(*measure == option, option.name()).on_hover_text(option.hint()).clicked() {
                    *measure = option;
                }
            }
        });
        graph(ui, snapshot, history, *measure, &palette, Vec2::new(WIDTH, GRAPH_HEIGHT), &|player| format!("{}", player + 1));
    });
}

/// Each player's line of `measure` over the match so far, `size` in points. Hovering shows each
/// player's figure then, labelled by `label`.
pub fn graph(ui: &mut egui::Ui, snapshot: &SimSnapshot, history: &History, measure: Measure, palette: &Palette, size: Vec2, label: &dyn Fn(usize) -> String) {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect.expand(1.0));
    painter.rect_filled(rect, 2.0, Color32::from_black_alpha(70));
    // Up to the moment on screen: a replay's figures for later stay hidden, so as not to give
    // away how it goes.
    let now = snapshot.tick / 10;
    if history.last_second().is_none() {
        return;
    }
    let end = now.max(60);
    let series: Vec<(usize, Vec<(u32, i64)>)> = (0..snapshot.player_stats.len())
        .map(|player| (player, history.series(player, measure).into_iter().filter(|&(second, _)| second <= now).collect()))
        .collect();
    let top = series.iter().flat_map(|(_, points)| points.iter().map(|&(_, value)| value)).max().unwrap_or(0).max(1);
    let inner = rect.shrink2(Vec2::new(4.0, 6.0));
    let at = |second: u32, value: i64| Pos2::new(inner.left() + inner.width() * second as f32 / end as f32, inner.bottom() - inner.height() * value.max(0) as f32 / top as f32);
    // A faint line each five minutes.
    for minute in (5..=end / 60).step_by(5) {
        let x = at(minute * 60, 0).x;
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, Color32::from_white_alpha(14)));
    }
    for (player, points) in &series {
        let Some(team) = snapshot.players.get(*player).map(|player| player.team) else {
            continue;
        };
        let color = palette.player(team, PlayerId(*player as u8)).ui;
        // A gap in the seconds noted, from seeking ahead, breaks the line.
        let mut run: Vec<Pos2> = Vec::new();
        let mut previous: Option<u32> = None;
        for &(second, value) in points {
            if previous.is_some_and(|previous| second > previous + 2) && run.len() > 1 {
                painter.add(egui::Shape::line(std::mem::take(&mut run), Stroke::new(1.6_f32, color)));
            }
            if previous.is_some_and(|previous| second > previous + 2) {
                run.clear();
            }
            run.push(at(second, value));
            previous = Some(second);
        }
        if run.len() > 1 {
            painter.add(egui::Shape::line(run, Stroke::new(1.6_f32, color)));
        }
    }
    painter.text(rect.left_top() + Vec2::new(4.0, 2.0), Align2::LEFT_TOP, hud::compact(top), FontId::proportional(10.0), hud::DIM_TEXT);
    if let Some(pointer) = response.hover_pos() {
        let second = ((((pointer.x - inner.left()) / inner.width()).clamp(0.0, 1.0) * end as f32) as u32).min(now);
        let lines: Vec<String> = series
            .iter()
            .filter_map(|(player, points)| {
                let index = points.partition_point(|&(at, _)| at <= second).checked_sub(1)?;
                Some(format!("{}  {}", label(*player), hud::compact(points[index].1)))
            })
            .collect();
        response.on_hover_text_at_pointer(format!("{} at {}:{:02}\n{}", measure.name(), second / 60, second % 60, lines.join("\n")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_are_named_by_team_and_number() {
        let players = [Team::Blue, Team::Blue, Team::Red, Team::Red];
        assert_eq!(default_name(&players, 0, true), "You");
        assert_eq!(default_name(&players, 1, true), "Blue 2 (AI)");
        assert_eq!(default_name(&players, 3, false), "Red 2 (AI)");
        assert_eq!(default_name(&[Team::Blue, Team::Red], 1, false), "Red (AI)");
    }

    #[test]
    fn history_keeps_one_sample_a_second_and_gaps_from_seeking() {
        let mut history = History::default();
        let stats = |army: i64| vec![PlayerStatsView { army, ..PlayerStatsView::default() }];
        for tick in [0, 5, 10, 20, 90] {
            history.note(&SimSnapshot { tick, player_stats: stats(i64::from(tick)), ..SimSnapshot::default() });
        }
        // Seeking back plays the same match: a second already noted stays as it was.
        history.note(&SimSnapshot { tick: 10, player_stats: stats(999), ..SimSnapshot::default() });
        assert_eq!(history.series(0, Measure::Army), vec![(0, 0), (1, 10), (2, 20), (9, 90)]);
        assert_eq!(history.last_second(), Some(9));
    }
}
