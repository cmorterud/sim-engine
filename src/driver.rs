//! Runs the simulation on its own thread, so that a slow tick cannot stall a frame. In the
//! browser, where threads need headers a static host cannot send, it runs on the page's own
//! thread instead, a tick at a time as frames ask for snapshots. Both have the same interface.
//! This is presentation code: it paces with wall-clock time, but ticks and their
//! commands are the only way anything reaches the simulation.
#![allow(clippy::disallowed_types)]

use std::sync::Arc;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    sync::mpsc::{self, Receiver, Sender},
    sync::Mutex,
    thread::{self, JoinHandle},
};

use web_time::Instant;

use crate::ai::{ai_commands, AiBrain, Difficulty};
use crate::ai_strategy::Strategy;
use crate::campaign::Director;
use crate::net::OnlineMatch;
use crate::replay::{Replay, ReplayHeader, Timeline};
use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::components::PlayerId;
use crate::sim::components::Team;
use crate::sim::scenario::{advance_scripted, Scenario};
use crate::sim::world::{SimSnapshot, SimWorld};

pub const TICK_DURATION: Duration = Duration::from_millis(100);

/// The fastest a watched match can play, in ticks per tick of real time.
pub const MAX_SPEED: u32 = 16;

/// Copies of a replay's world its timeline keeps for seeking (`replay::Timeline`): fewer in
/// the browser, where memory is tighter. A copy of a large team match takes about 11 MB.
#[cfg(not(target_arch = "wasm32"))]
const TIMELINE_COPIES: usize = 20;
#[cfg(target_arch = "wasm32")]
const TIMELINE_COPIES: usize = 10;

/// Ticks a seek plays between looks for a newer seek and the stop signal.
#[cfg(not(target_arch = "wasm32"))]
const SEEK_CHUNK: u32 = 20;

/// How often a long seek shows where it has got to.
#[cfg(not(target_arch = "wasm32"))]
const SEEK_VIEW_INTERVAL: Duration = Duration::from_millis(250);

/// No seek asked for.
#[cfg(not(target_arch = "wasm32"))]
const NO_SEEK: u32 = u32::MAX;

/// A viewer as one number, for sharing between threads: 0 for everything, 1 Blue, 2 Red.
#[cfg(not(target_arch = "wasm32"))]
const fn viewer_code(viewer: Option<Team>) -> u8 {
    match viewer {
        None => 0,
        Some(Team::Blue) => 1,
        Some(Team::Red) => 2,
    }
}

#[cfg(not(target_arch = "wasm32"))]
const fn viewer_from_code(code: u8) -> Option<Team> {
    match code {
        1 => Some(Team::Blue),
        2 => Some(Team::Red),
        _ => None,
    }
}

/// How long a tick lasts at a speed.
fn tick_interval(speed: u32) -> Duration {
    TICK_DURATION / speed.clamp(1, MAX_SPEED)
}

/// Where commands come from.
#[derive(Copy, Clone, Debug)]
pub enum CommandSource {
    /// Player input, sent through `SimDriver::send`.
    Player,
    /// `scenario::advance_scripted`, stopping after a fixed number of ticks.
    Script { seed: u64, ticks: u32 },
    /// The player commands Blue through `SimDriver::send`, against a scripted Red that plays
    /// `strategy` at `difficulty`.
    PlayerVsAi { seed: u64, difficulty: Difficulty, strategy: &'static Strategy },
    /// Two scripted opponents, stopping after a fixed number of ticks or at the end of the match.
    /// The same match the soak plays for the seed, so watching one replays it.
    AiVsAi { seed: u64, ticks: u32 },
    /// A saved match, played back to where its recording ends.
    Replay(&'static Replay),
    /// The player commands Blue through `SimDriver::send`, against the script of the campaign
    /// level at this position in `sim::campaign::all()` (`campaign::Director`). Its world must be
    /// that level's.
    Campaign(usize),
}

/// Extra settings for `SimDriver::start_with`.
#[derive(Copy, Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DriverOptions {
    /// Whose fog of war snapshots respect. `None` shows everything.
    pub viewer: Option<Team>,
    /// Ticks to run back to back before pacing starts, to reach a later point in a match.
    pub fast_forward_ticks: u32,
    /// Starts with the clock stopped, after any fast-forward.
    pub start_paused: bool,
    /// Keeps the last snapshot coming once the command source is done, instead of ending, so
    /// that a watcher can still look it over from either side. Test runs end, so they report.
    pub linger: bool,
}

/// The simulation's state when its thread ended.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DriverResult {
    pub tick: u32,
    pub checksum: u64,
}

#[cfg(not(target_arch = "wasm32"))]
pub struct SimDriver {
    commands: Sender<SimCommand>,
    snapshots: Receiver<Arc<SimSnapshot>>,
    tick_micros: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    controls: Arc<Controls>,
    recording: Arc<Mutex<Option<Replay>>>,
    thread: Option<JoinHandle<DriverResult>>,
}

/// What a watcher can change while a match runs: whose sight snapshots show, and how fast
/// ticks come. Neither reaches the simulation, so neither changes how the match plays out.
#[cfg(not(target_arch = "wasm32"))]
struct Controls {
    viewer: std::sync::atomic::AtomicU8,
    speed: AtomicU32,
    /// A tick of a replay to go to, or `NO_SEEK`.
    seek_target: AtomicU32,
    /// Whether a seek is asked for or under way.
    seeking: AtomicBool,
}

#[cfg(not(target_arch = "wasm32"))]
impl SimDriver {
    /// Starts the simulation. `paced` runs at 10 Hz; otherwise ticks run back to back.
    pub fn start(scenario: Scenario, source: CommandSource, paced: bool) -> Self {
        Self::start_with(scenario, source, paced, DriverOptions::default())
    }

    pub fn start_with(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions) -> Self {
        Self::start_recorded(scenario, source, paced, options, None)
    }

    /// `start_with`, recording every command applied into a replay with this header, when
    /// there is one (`SimDriver::replay`).
    pub fn start_recorded(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, record: Option<ReplayHeader>) -> Self {
        let recording = Arc::new(Mutex::new(record.map(Replay::new)));
        let thread_recording = Arc::clone(&recording);
        let (command_sender, command_receiver) = mpsc::channel();
        let (snapshot_sender, snapshot_receiver) = mpsc::channel();
        let tick_micros = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_micros = Arc::clone(&tick_micros);
        let thread_stop = Arc::clone(&stop);
        let paused = Arc::new(AtomicBool::new(options.start_paused));
        let thread_paused = Arc::clone(&paused);
        let controls = Arc::new(Controls { viewer: std::sync::atomic::AtomicU8::new(viewer_code(options.viewer)), speed: AtomicU32::new(1), seek_target: AtomicU32::new(NO_SEEK), seeking: AtomicBool::new(false) });
        let thread_controls = Arc::clone(&controls);
        let thread = thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                run(scenario, source, paced, options, &command_receiver, &snapshot_sender, &thread_micros, &thread_stop, &thread_paused, &thread_controls, &thread_recording)
            })
            .expect("simulation thread starts");
        Self {
            commands: command_sender,
            snapshots: snapshot_receiver,
            tick_micros,
            stop,
            paused,
            controls,
            recording,
            thread: Some(thread),
        }
    }

    /// Starts an online match: ticks run as their turns arrive from the relay, not on a clock,
    /// and commands sent go to the relay, coming back as part of a turn. Pausing, speed and
    /// seeking do nothing online.
    pub fn start_online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>) -> Self {
        let (command_sender, command_receiver) = mpsc::channel();
        let (snapshot_sender, snapshot_receiver) = mpsc::channel();
        let tick_micros = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (thread_micros, thread_stop) = (Arc::clone(&tick_micros), Arc::clone(&stop));
        let controls = Arc::new(Controls { viewer: std::sync::atomic::AtomicU8::new(viewer_code(viewer)), speed: AtomicU32::new(1), seek_target: AtomicU32::new(NO_SEEK), seeking: AtomicBool::new(false) });
        let thread_controls = Arc::clone(&controls);
        let thread = thread::Builder::new()
            .name("simulation".into())
            .spawn(move || run_online(scenario, online, &command_receiver, &snapshot_sender, &thread_micros, &thread_stop, &thread_controls))
            .expect("simulation thread starts");
        Self {
            commands: command_sender,
            snapshots: snapshot_receiver,
            tick_micros,
            stop,
            paused: Arc::new(AtomicBool::new(false)),
            controls,
            recording: Arc::new(Mutex::new(None)),
            thread: Some(thread),
        }
    }

    /// The match so far, as a replay, if it is being recorded.
    pub fn replay(&self) -> Option<Replay> {
        self.recording.lock().expect("the simulation thread does not panic holding it").clone()
    }

    pub fn send(&self, command: SimCommand) {
        // The thread only ends on shutdown, when a late command no longer matters.
        let _ = self.commands.send(command);
    }

    pub fn try_snapshot(&self) -> Option<Arc<SimSnapshot>> {
        self.snapshots.try_recv().ok()
    }

    /// Stops or restarts the clock. While paused no tick runs, and commands sent meanwhile wait
    /// in order for the next tick, so the player can still give orders. With one human player,
    /// the pause is theirs alone; in multiplayer it will have to be a command every peer applies.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Changes whose sight the snapshots show, from the next one on, even while paused.
    pub fn set_viewer(&self, viewer: Option<Team>) {
        self.controls.viewer.store(viewer_code(viewer), Ordering::Relaxed);
    }

    pub fn viewer(&self) -> Option<Team> {
        viewer_from_code(self.controls.viewer.load(Ordering::Relaxed))
    }

    /// Sets how many ticks run for each tick of real time, from 1 to `MAX_SPEED`.
    pub fn set_speed(&self, speed: u32) {
        self.controls.speed.store(speed.clamp(1, MAX_SPEED), Ordering::Relaxed);
    }

    pub fn speed(&self) -> u32 {
        self.controls.speed.load(Ordering::Relaxed)
    }

    /// Goes to a tick of a replay, before or after the one shown, as fast as it can, keeping
    /// the clock paused or running as it is. A newer seek replaces one under way. Only a
    /// replay seeks; for any other source this does nothing.
    pub fn seek(&self, tick: u32) {
        self.controls.seeking.store(true, Ordering::Relaxed);
        self.controls.seek_target.store(tick.min(NO_SEEK - 1), Ordering::Relaxed);
    }

    /// Whether a seek is under way.
    pub fn seeking(&self) -> bool {
        self.controls.seeking.load(Ordering::Relaxed)
    }

    pub fn last_tick_micros(&self) -> u32 {
        self.tick_micros.load(Ordering::Relaxed)
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stops the simulation and returns its final state.
    pub fn finish(mut self) -> DriverResult {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().expect("finish is only called once").join().expect("simulation thread did not panic")
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SimDriver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn run(
    scenario: Scenario,
    source: CommandSource,
    paced: bool,
    options: DriverOptions,
    commands: &Receiver<SimCommand>,
    snapshots: &Sender<Arc<SimSnapshot>>,
    tick_micros: &AtomicU32,
    stop: &AtomicBool,
    paused: &AtomicBool,
    controls: &Controls,
    recording: &Mutex<Option<Replay>>,
) -> DriverResult {
    let Scenario { mut world, opening_commands } = scenario;
    let mut brains = brains_for(&world, source);
    let mut director = director_for(&world, source);
    let mut timeline = match source {
        CommandSource::Replay(replay) => Some(Timeline::new(replay, &world, TIMELINE_COPIES)),
        _ => None,
    };
    for _ in 0..options.fast_forward_ticks {
        if world.match_result.is_some() {
            break;
        }
        let given = step(&mut world, source, &opening_commands, commands.try_iter().collect(), &mut brains, &mut director);
        record(&mut recording.lock().expect("only this thread writes it"), &world, &given);
        if let Some(timeline) = &mut timeline {
            timeline.note(&world);
        }
    }
    let mut viewer = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
    let _ = snapshots.send(snapshot_of(&world, viewer, director.as_ref()));
    let mut next_tick = Instant::now();
    // The tick a seek is playing to, and when it last showed where it had got to.
    let mut seek_to: Option<u32> = None;
    let mut seek_shown = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let wanted = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
        if let Some(timeline) = &mut timeline {
            let asked = controls.seek_target.swap(NO_SEEK, Ordering::Relaxed);
            if asked != NO_SEEK {
                seek_to = Some(timeline.begin_seek(&mut world, asked));
            }
            if let Some(target) = seek_to {
                let arrived = timeline.advance_towards(&mut world, target, SEEK_CHUNK);
                if arrived || seek_shown.elapsed() >= SEEK_VIEW_INTERVAL {
                    viewer = wanted;
                    if snapshots.send(snapshot_of(&world, viewer, director.as_ref())).is_err() {
                        break;
                    }
                    seek_shown = Instant::now();
                }
                if arrived {
                    seek_to = None;
                    if controls.seek_target.load(Ordering::Relaxed) == NO_SEEK {
                        controls.seeking.store(false, Ordering::Relaxed);
                    }
                    next_tick = Instant::now();
                }
                continue;
            }
        }
        if paused.load(Ordering::Relaxed) || source_done(&world, source) {
            // Nothing changes, so no snapshot is sent and the last one stays on screen, unless
            // the watcher asks for another side's view of it.
            if wanted != viewer {
                viewer = wanted;
                if snapshots.send(snapshot_of(&world, viewer, director.as_ref())).is_err() {
                    break;
                }
            }
            if source_done(&world, source) && !paused.load(Ordering::Relaxed) && !options.linger {
                break;
            }
            thread::sleep(TICK_DURATION / 10);
            next_tick = Instant::now();
            continue;
        }
        viewer = wanted;
        let started = Instant::now();
        // A finished match stays on screen until the player leaves it.
        if world.match_result.is_none() {
            let given = step(&mut world, source, &opening_commands, commands.try_iter().collect(), &mut brains, &mut director);
            record(&mut recording.lock().expect("only this thread writes it"), &world, &given);
            if let Some(timeline) = &mut timeline {
                timeline.note(&world);
            }
        }
        tick_micros.store(started.elapsed().as_micros() as u32, Ordering::Relaxed);
        if snapshots.send(snapshot_of(&world, viewer, director.as_ref())).is_err() {
            break;
        }
        if paced {
            next_tick += tick_interval(controls.speed.load(Ordering::Relaxed));
            let now = Instant::now();
            if next_tick > now {
                thread::sleep(next_tick - now);
            } else {
                // Fell behind: run slower instead of bursting to catch up.
                next_tick = now;
            }
        }
    }
    DriverResult { tick: world.current_tick, checksum: world.compute_checksum() }
}

/// The most ticks run back to back before a snapshot goes out, when catching up on turns.
const CATCH_UP_TICKS: u32 = 50;

/// How many of the turns waiting to run to run now. One at a time keeps pace with the relay;
/// with more than a couple waiting, this machine has fallen behind (or is catching up from the
/// start), and runs more to close the gap.
fn ticks_to_run(backlog: u32) -> u32 {
    match backlog {
        0 => 0,
        1 | 2 => 1,
        _ => (backlog - 1).min(CATCH_UP_TICKS),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_online(
    scenario: Scenario,
    mut online: OnlineMatch,
    commands: &Receiver<SimCommand>,
    snapshots: &Sender<Arc<SimSnapshot>>,
    tick_micros: &AtomicU32,
    stop: &AtomicBool,
    controls: &Controls,
) -> DriverResult {
    let Scenario { mut world, opening_commands } = scenario;
    let mut viewer = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
    let _ = snapshots.send(Arc::new(world.snapshot_for(viewer)));
    while !stop.load(Ordering::Relaxed) {
        online.send(commands.try_iter().collect());
        online.poll(world.current_tick);
        let wanted = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
        let mut ran = false;
        for _ in 0..ticks_to_run(online.backlog(world.current_tick)) {
            let Some(tick_commands) = online.next_tick(&world, &opening_commands) else { break };
            let started = Instant::now();
            world.advance_tick(&tick_commands);
            tick_micros.store(started.elapsed().as_micros() as u32, Ordering::Relaxed);
            online.ran(&world);
            ran = true;
        }
        if ran || wanted != viewer {
            viewer = wanted;
            if snapshots.send(Arc::new(world.snapshot_for(viewer))).is_err() {
                break;
            }
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
    online.leave();
    online.poll(world.current_tick);
    DriverResult { tick: world.current_tick, checksum: world.compute_checksum() }
}

/// Advances one tick from the command source, with the player's commands since the last tick,
/// and returns the commands applied, each with its player. Everything that reaches the
/// simulation goes through here.
fn step(world: &mut SimWorld, source: CommandSource, opening: &[SimCommand], commands: Vec<SimCommand>, brains: &mut [AiBrain], director: &mut Option<Director>) -> Vec<PlayerCommand> {
    // The one human player is player 0.
    let human = |commands: Vec<SimCommand>| commands.into_iter().map(|command| PlayerCommand { player: PlayerId(0), command });
    let given: Vec<PlayerCommand> = match source {
        CommandSource::Player => {
            let mut pending = if world.current_tick == 0 { opening.to_vec() } else { Vec::new() };
            pending.extend(commands);
            human(pending).collect()
        }
        CommandSource::Script { seed, .. } => {
            advance_scripted(world, opening, seed);
            return Vec::new();
        }
        CommandSource::PlayerVsAi { .. } => {
            // Every other player is an AI, allies and enemies alike.
            let mut pending: Vec<PlayerCommand> = human(commands).collect();
            pending.extend(ai_commands(world, brains.get_mut(1..).unwrap_or_default()));
            pending
        }
        // The same commands, in the same order, as `ai::advance_ai_vs_ai`.
        CommandSource::AiVsAi { .. } => ai_commands(world, brains),
        CommandSource::Replay(replay) => replay.commands_at(world.current_tick).to_vec(),
        // The level's script plays the enemy, its first player.
        CommandSource::Campaign(_) => {
            let mut pending: Vec<PlayerCommand> = human(commands).collect();
            if let Some(director) = director.as_mut() {
                let enemy = world.first_player(crate::sim::components::Team::Red);
                pending.extend(director.think(world).into_iter().map(|command| PlayerCommand { player: enemy, command }));
            }
            pending
        }
    };
    let bare: Vec<SimCommand> = given.iter().map(|given| given.command.clone()).collect();
    world.advance_tick(&bare);
    if let Some(director) = director.as_mut() {
        director.update(world);
    }
    given
}

/// The campaign level's script, for a campaign source. A replay of a level plays back the
/// script's commands from its recording, and shows no objectives: a seek back in time would
/// leave them where they had got to.
fn director_for(world: &SimWorld, source: CommandSource) -> Option<Director> {
    match source {
        CommandSource::Campaign(level) => Some(Director::new(level, world)),
        _ => None,
    }
}

/// What the viewer sees of the world, with how the campaign level stands, if it is one.
fn snapshot_of(world: &SimWorld, viewer: Option<Team>, director: Option<&Director>) -> Arc<SimSnapshot> {
    let mut snapshot = world.snapshot_for(viewer);
    snapshot.campaign = director.map(Director::status);
    Arc::new(snapshot)
}

/// Adds a tick's commands to the recording, if there is one. Call after the tick.
fn record(recording: &mut Option<Replay>, world: &SimWorld, given: &[PlayerCommand]) {
    if let Some(replay) = recording {
        replay.record(world.current_tick - 1, given);
        replay.after_tick(world);
    }
}

/// The two AI opponents, for sources that have them.
fn brains_for(world: &SimWorld, source: CommandSource) -> Vec<AiBrain> {
    let (seed, difficulty, strategy) = match source {
        CommandSource::PlayerVsAi { seed, difficulty, strategy } => (seed, difficulty, strategy),
        CommandSource::AiVsAi { seed, .. } => (seed, Difficulty::Normal, Strategy::balanced()),
        CommandSource::Player | CommandSource::Script { .. } | CommandSource::Replay(_) | CommandSource::Campaign(_) => return Vec::new(),
    };
    (0..world.players.len()).map(|player| AiBrain::for_player(world, crate::sim::components::PlayerId(player as u8), seed, difficulty, strategy)).collect()
}

/// Whether a source with a set length has run its course.
fn source_done(world: &SimWorld, source: CommandSource) -> bool {
    match source {
        CommandSource::Script { ticks, .. } | CommandSource::AiVsAi { ticks, .. } => world.current_tick >= ticks || world.match_result.is_some(),
        CommandSource::Replay(replay) => world.current_tick >= replay.end.tick || world.match_result.is_some(),
        CommandSource::Player | CommandSource::PlayerVsAi { .. } | CommandSource::Campaign(_) => false,
    }
}

/// The browser's driver: the simulation runs in a Web Worker where the page can start one
/// (`sim_worker`), and otherwise on the page's own thread, a tick at a time when one is due,
/// whenever a frame asks for the latest snapshot.
#[cfg(target_arch = "wasm32")]
pub struct SimDriver {
    mode: std::cell::RefCell<Mode>,
}

#[cfg(target_arch = "wasm32")]
enum Mode {
    Inline(Box<Inline>),
    /// In a worker, with what it takes to start the match again on the page should it fail.
    Worker(Box<Remote>),
}

/// A match in a worker, as the page sees it.
#[cfg(target_arch = "wasm32")]
struct Remote {
    worker: crate::sim_worker::Remote,
    recipe: crate::sim_worker::MatchRecipe,
    source: CommandSource,
    paced: bool,
    options: DriverOptions,
    /// The page's copy of the recording, from what each tick in the worker applied.
    recording: Option<Replay>,
    record_header: Option<ReplayHeader>,
}

/// The page's own simulation, or the worker's, which runs the same one.
#[cfg(target_arch = "wasm32")]
pub(crate) struct Inline {
    world: SimWorld,
    source: CommandSource,
    opening: Vec<SimCommand>,
    brains: Vec<AiBrain>,
    director: Option<Director>,
    viewer: Option<Team>,
    pub(crate) speed: u32,
    linger: bool,
    paced: bool,
    pub(crate) paused: bool,
    pub(crate) finished: bool,
    pub(crate) pending: Vec<SimCommand>,
    pub(crate) snapshots: std::collections::VecDeque<Arc<SimSnapshot>>,
    /// In the worker, what each tick behind `snapshots` applied, one for each snapshot.
    pub(crate) ticks: Option<std::collections::VecDeque<Option<crate::sim_worker::Tick>>>,
    next_tick: Instant,
    pub(crate) tick_micros: u32,
    recording: Option<Replay>,
    /// A replay's copies for seeking, and the seek asked for and the one under way.
    timeline: Option<Timeline>,
    seek_asked: Option<u32>,
    seek_to: Option<u32>,
    /// An online match's connection, which then decides when ticks run.
    online: Option<OnlineMatch>,
}

#[cfg(target_arch = "wasm32")]
impl SimDriver {
    /// Starts the simulation on the page. `paced` runs at 10 Hz; otherwise each frame runs a tick.
    pub fn start(scenario: Scenario, source: CommandSource, paced: bool) -> Self {
        Self::start_with(scenario, source, paced, DriverOptions::default())
    }

    pub fn start_with(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions) -> Self {
        Self::start_recorded(scenario, source, paced, options, None)
    }

    /// `start_with`, recording every command applied into a replay with this header, when
    /// there is one (`SimDriver::replay`).
    pub fn start_recorded(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, record_header: Option<ReplayHeader>) -> Self {
        Self { mode: std::cell::RefCell::new(Mode::Inline(Box::new(Inline::new(scenario, source, paced, options, record_header, false)))) }
    }

    /// Starts an online match on the page: ticks run as their turns arrive from the relay, and
    /// commands sent go to the relay. Pausing and speed do nothing online.
    pub fn start_online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>) -> Self {
        let mut state = Inline::new(scenario, CommandSource::Player, true, DriverOptions { viewer, ..DriverOptions::default() }, None, false);
        state.online = Some(online);
        Self { mode: std::cell::RefCell::new(Mode::Inline(Box::new(state))) }
    }

    /// `start_recorded`, with the simulation in a Web Worker, built there again from `recipe`,
    /// which must be what built `scenario`. On the page where no worker can start or run it,
    /// and for a replay, which seeks on the page.
    pub fn start_in_worker(recipe: crate::sim_worker::MatchRecipe, scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, record_header: Option<ReplayHeader>) -> Self {
        match crate::sim_worker::Remote::start(recipe.clone(), &scenario, source, paced, options) {
            Some(worker) => {
                let recording = record_header.clone().map(Replay::new);
                Self { mode: std::cell::RefCell::new(Mode::Worker(Box::new(Remote { worker, recipe, source, paced, options, recording, record_header }))) }
            }
            None => {
                if !matches!(source, CommandSource::Replay(_)) {
                    log::warn!("no worker for the simulation: it runs on the page");
                }
                Self::start_recorded(scenario, source, paced, options, record_header)
            }
        }
    }

    /// Whether the simulation runs in a worker.
    pub fn in_worker(&self) -> bool {
        matches!(*self.mode.borrow(), Mode::Worker(..))
    }

    /// Where the worker has failed, the match starts again on the page.
    fn fall_back(&self) {
        let mode = self.mode.borrow();
        let Mode::Worker(remote) = &*mode else {
            return;
        };
        let Some(why) = remote.worker.failure() else {
            return;
        };
        log::warn!("the simulation's worker failed ({why}): it runs on the page");
        let (source, paced, options, header) = (remote.source, remote.paced, remote.options, remote.record_header.clone());
        let built = remote.recipe.scenario();
        drop(mode);
        match built {
            Ok(scenario) => *self.mode.borrow_mut() = Mode::Inline(Box::new(Inline::new(scenario, source, paced, options, header, false))),
            Err(why) => log::error!("the match cannot be built again: {why}"),
        }
    }

    /// The match so far, as a replay, if it is being recorded.
    pub fn replay(&self) -> Option<Replay> {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.recording.clone(),
            Mode::Worker(remote) => remote.recording.clone(),
        }
    }

    pub fn send(&self, command: SimCommand) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.pending.push(command),
            Mode::Worker(remote) => remote.worker.send(command),
        }
    }

    /// The oldest snapshot not yet taken: on the page, after running a tick if one is due.
    pub fn try_snapshot(&self) -> Option<Arc<SimSnapshot>> {
        self.fall_back();
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => {
                state.advance();
                state.snapshots.pop_front()
            }
            Mode::Worker(remote) => {
                let (snapshot, tick) = remote.worker.try_snapshot()?;
                if let (Some(replay), Some(tick)) = (&mut remote.recording, tick) {
                    replay.record(snapshot.tick - 1, &tick.given);
                    replay.after_tick_at(snapshot.tick, tick.checksum, snapshot.match_result);
                }
                Some(snapshot)
            }
        }
    }

    /// Stops or restarts the clock. While paused no tick runs, and commands wait for the next.
    pub fn set_paused(&self, paused: bool) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.paused = paused,
            Mode::Worker(remote) => remote.worker.set_paused(paused),
        }
    }

    pub fn is_paused(&self) -> bool {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.paused,
            Mode::Worker(remote) => remote.worker.is_paused(),
        }
    }

    /// Changes whose sight the snapshots show, at once, even while paused.
    pub fn set_viewer(&self, viewer: Option<Team>) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.set_viewer(viewer),
            Mode::Worker(remote) => remote.worker.set_viewer(viewer),
        }
    }

    pub fn viewer(&self) -> Option<Team> {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.viewer,
            Mode::Worker(remote) => remote.worker.viewer(),
        }
    }

    /// Sets how many ticks run for each tick of real time, from 1 to `MAX_SPEED`.
    pub fn set_speed(&self, speed: u32) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.speed = speed.clamp(1, MAX_SPEED),
            Mode::Worker(remote) => remote.worker.set_speed(speed),
        }
    }

    pub fn speed(&self) -> u32 {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.speed,
            Mode::Worker(remote) => remote.worker.speed(),
        }
    }

    /// Goes to a tick of a replay, a frame's worth of work at a time. A newer seek replaces
    /// one under way. Only a replay seeks, and a replay plays on the page.
    pub fn seek(&self, tick: u32) {
        if let Mode::Inline(state) = &mut *self.mode.borrow_mut() {
            if state.timeline.is_some() {
                state.seek_asked = Some(tick);
            }
        }
    }

    /// Whether a seek is under way.
    pub fn seeking(&self) -> bool {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.seek_asked.is_some() || state.seek_to.is_some(),
            Mode::Worker(_) => false,
        }
    }

    pub fn last_tick_micros(&self) -> u32 {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.tick_micros,
            Mode::Worker(remote) => remote.worker.last_tick_micros(),
        }
    }

    pub fn is_finished(&self) -> bool {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.finished,
            Mode::Worker(remote) => remote.worker.is_finished(),
        }
    }

    /// Stops the simulation and returns its final state.
    pub fn finish(self) -> DriverResult {
        match self.mode.into_inner() {
            Mode::Inline(state) => state.result(),
            Mode::Worker(remote) => remote.worker.finish(),
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Inline {
    /// `report` keeps what each tick applied beside its snapshot, for the worker to send.
    pub(crate) fn new(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, record_header: Option<ReplayHeader>, report: bool) -> Self {
        let Scenario { mut world, opening_commands } = scenario;
        let mut brains = brains_for(&world, source);
        let mut director = director_for(&world, source);
        let mut recording = record_header.map(Replay::new);
        let mut timeline = match source {
            CommandSource::Replay(replay) => Some(Timeline::new(replay, &world, TIMELINE_COPIES)),
            _ => None,
        };
        for _ in 0..options.fast_forward_ticks {
            if world.match_result.is_some() {
                break;
            }
            let given = step(&mut world, source, &opening_commands, Vec::new(), &mut brains, &mut director);
            record(&mut recording, &world, &given);
            if let Some(timeline) = &mut timeline {
                timeline.note(&world);
            }
        }
        let first = snapshot_of(&world, options.viewer, director.as_ref());
        Self {
            world,
            source,
            opening: opening_commands,
            brains,
            director,
            viewer: options.viewer,
            speed: 1,
            linger: options.linger,
            paced,
            paused: options.start_paused,
            finished: false,
            pending: Vec::new(),
            snapshots: std::collections::VecDeque::from([first]),
            ticks: report.then(|| std::collections::VecDeque::from([None])),
            next_tick: Instant::now(),
            tick_micros: 0,
            recording,
            timeline,
            seek_asked: None,
            seek_to: None,
            online: None,
        }
    }

    /// Queues a snapshot of the world, with what the tick behind it applied, if it ran one.
    fn push_snapshot(&mut self, tick: Option<crate::sim_worker::Tick>) {
        self.snapshots.push_back(snapshot_of(&self.world, self.viewer, self.director.as_ref()));
        if let Some(ticks) = &mut self.ticks {
            ticks.push_back(tick);
        }
    }

    /// Shows another side's sight from the next snapshot, which comes at once.
    pub(crate) fn set_viewer(&mut self, viewer: Option<Team>) {
        if self.viewer != viewer {
            self.viewer = viewer;
            self.push_snapshot(None);
        }
    }

    pub(crate) fn result(&self) -> DriverResult {
        DriverResult { tick: self.world.current_tick, checksum: self.world.compute_checksum() }
    }

    /// Milliseconds until the next tick is due: a short wait while paused or done, to hear
    /// orders and changes of view promptly.
    pub(crate) fn wait_ms(&self) -> i32 {
        if self.paused || self.finished || source_done(&self.world, self.source) {
            return 20;
        }
        if !self.paced {
            return 0;
        }
        self.next_tick.saturating_duration_since(Instant::now()).as_millis().min(1_000) as i32
    }

    /// Runs the ticks that are due, if any: at most one a frame at normal speed, and when sped
    /// up, at most the speed's worth and no more than `FRAME_TICK_BUDGET` of work, so slow
    /// ticks slow the game instead of stalling the page to catch up.
    pub(crate) fn advance(&mut self) {
        const FRAME_TICK_BUDGET: Duration = Duration::from_millis(12);
        let started = Instant::now();
        if let Some(online) = self.online.as_mut() {
            online.send(std::mem::take(&mut self.pending));
            online.poll(self.world.current_tick);
            let mut ran = false;
            // Far behind (back from a drop, or joining a match long under way): spend more of
            // each frame catching up, still drawing now and then to show the progress.
            let budget = if online.backlog(self.world.current_tick) > 100 { FRAME_TICK_BUDGET * 4 } else { FRAME_TICK_BUDGET };
            for _ in 0..ticks_to_run(online.backlog(self.world.current_tick)) {
                let Some(commands) = online.next_tick(&self.world, &self.opening) else { break };
                let tick_started = Instant::now();
                self.world.advance_tick(&commands);
                self.tick_micros = tick_started.elapsed().as_micros() as u32;
                online.ran(&self.world);
                ran = true;
                if started.elapsed() > budget {
                    break;
                }
            }
            if ran {
                self.snapshots.push_back(Arc::new(self.world.snapshot_for(self.viewer)));
            }
            return;
        }
        if let Some(timeline) = &mut self.timeline {
            if let Some(asked) = self.seek_asked.take() {
                self.seek_to = Some(timeline.begin_seek(&mut self.world, asked));
            }
            if let Some(target) = self.seek_to {
                let mut arrived = false;
                while !arrived && started.elapsed() < FRAME_TICK_BUDGET {
                    arrived = timeline.advance_towards(&mut self.world, target, 5);
                }
                self.push_snapshot(None);
                if arrived {
                    self.seek_to = None;
                    self.finished = false;
                    self.next_tick = Instant::now();
                }
                return;
            }
        }
        for _ in 0..self.speed {
            if !self.advance_one() || started.elapsed() > FRAME_TICK_BUDGET {
                break;
            }
        }
    }

    /// Runs one tick if one is due, and returns whether it did.
    fn advance_one(&mut self) -> bool {
        let now = Instant::now();
        if self.paused || self.finished {
            self.next_tick = now;
            return false;
        }
        if self.paced && now < self.next_tick {
            return false;
        }
        if source_done(&self.world, self.source) {
            self.finished = !self.linger;
            return false;
        }
        let started = Instant::now();
        // A finished match stays on screen until the player leaves it.
        let mut ran = None;
        if self.world.match_result.is_none() {
            let commands = std::mem::take(&mut self.pending);
            let given = step(&mut self.world, self.source, &self.opening, commands, &mut self.brains, &mut self.director);
            record(&mut self.recording, &self.world, &given);
            if let Some(timeline) = &mut self.timeline {
                timeline.note(&self.world);
            }
            if self.ticks.is_some() {
                let checksum = self.world.current_tick.is_multiple_of(crate::replay::CHECKSUM_INTERVAL).then(|| self.world.compute_checksum());
                ran = Some(crate::sim_worker::Tick { given, checksum });
            }
        }
        self.tick_micros = started.elapsed().as_micros() as u32;
        self.push_snapshot(ran);
        let interval = tick_interval(self.speed);
        self.next_tick = if self.next_tick + interval > now { self.next_tick + interval } else { now + interval };
        true
    }
}
