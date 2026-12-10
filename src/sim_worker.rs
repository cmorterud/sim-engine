//! The browser's simulation in a Web Worker, so that ticks never take time from the page's
//! frames. A page's threads need cross-origin isolation headers that a static host such as
//! GitHub Pages cannot send, but a worker needs none: it runs the game's own WebAssembly a
//! second time, with nothing shared, and the two talk only in messages.
//!
//! The worker builds the match again from a `MatchRecipe`, the same settings that built the
//! page's copy, which the simulation's determinism makes the same world; the page sends the
//! world's checksum along, and the worker refuses to run a world that differs. Commands go in,
//! and each tick's snapshot comes out, as bytes (`postcard`). Everything about pacing, pausing,
//! whose sight and how fast is `driver::Inline`'s, run inside the worker instead of on the page.
//!
//! This is presentation code: nothing here reaches the simulation but ticks and their commands.

use serde::{Deserialize, Serialize};

use crate::ai::Difficulty;
use crate::ai_strategy::Strategy;
use crate::driver::{CommandSource, DriverOptions, DriverResult};
use crate::sim::blueprints::FactionId;
use crate::replay::MapRef;
use crate::sim::commands::PlayerCommand;
use crate::sim::commands::SimCommand;
use crate::sim::components::Team;
use crate::sim::scenario::{default_battle, Scenario};
use crate::sim::world::SimSnapshot;

/// The settings a match is built from, which build the same world anywhere.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchRecipe {
    pub map: MapRef,
    pub seed: u64,
    /// Players a side.
    pub per_team: usize,
    pub fog: bool,
    /// The scripted 5,000-unit battle instead of a match on `map`.
    pub battle: bool,
    /// Blue's and Red's factions (`data/factions.toml`).
    #[serde(default)]
    pub factions: [FactionId; 2],
}

impl MatchRecipe {
    /// The match's world at its start.
    pub fn scenario(&self) -> Result<Scenario, String> {
        if self.battle {
            return Ok(default_battle(self.seed));
        }
        Ok(self.map.resolve(self.per_team)?.scenario(self.seed).with_fog_of_war(self.fog).with_team_factions(self.factions))
    }
}

/// A `CommandSource` as data: its strategy by id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceRecipe {
    Player,
    Script { seed: u64, ticks: u32 },
    PlayerVsAi { seed: u64, normal: bool, strategy: String },
    AiVsAi { seed: u64, ticks: u32 },
}

impl SourceRecipe {
    /// The source as data; nothing for a replay's, which plays on the page, where it seeks.
    pub fn of(source: CommandSource) -> Option<Self> {
        Some(match source {
            CommandSource::Player => Self::Player,
            CommandSource::Script { seed, ticks } => Self::Script { seed, ticks },
            CommandSource::PlayerVsAi { seed, difficulty, strategy } => Self::PlayerVsAi { seed, normal: difficulty == Difficulty::Normal, strategy: strategy.id.clone() },
            CommandSource::AiVsAi { seed, ticks } => Self::AiVsAi { seed, ticks },
            CommandSource::Replay(_) | CommandSource::Campaign(_) => return None,
        })
    }

    /// The source again, if this game has its strategy.
    pub fn source(&self) -> Option<CommandSource> {
        Some(match self {
            Self::Player => CommandSource::Player,
            &Self::Script { seed, ticks } => CommandSource::Script { seed, ticks },
            Self::PlayerVsAi { seed, normal, strategy } => CommandSource::PlayerVsAi {
                seed: *seed,
                difficulty: if *normal { Difficulty::Normal } else { Difficulty::Easy },
                strategy: Strategy::named(strategy)?,
            },
            &Self::AiVsAi { seed, ticks } => CommandSource::AiVsAi { seed, ticks },
        })
    }
}

/// From the page to the worker.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ToWorker {
    /// Build the match and start it. `checksum` is the page's world's, to check against.
    Start { recipe: MatchRecipe, source: SourceRecipe, paced: bool, options: DriverOptions, checksum: u64 },
    Command(SimCommand),
    Paused(bool),
    Viewer(Option<Team>),
    Speed(u32),
}

/// What a tick in the worker applied, for the page to record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tick {
    pub given: Vec<PlayerCommand>,
    pub checksum: Option<u64>,
}

/// From the worker to the page.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum FromWorker {
    /// A tick's snapshot, and how long the tick took. With it, for the page's recording of the
    /// match, the commands the tick applied and, every `replay::CHECKSUM_INTERVAL` ticks, the
    /// world's checksum after it (`Tick`); nothing for a snapshot that ran no tick.
    Snapshot { tick_micros: u32, tick: Option<Tick>, snapshot: Box<SimSnapshot> },
    /// The command source ran its course.
    Finished(DriverResult),
    /// The worker cannot run the match: the page runs it itself.
    Failed(String),
}

pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    postcard::to_allocvec(message).expect("messages always encode")
}

pub fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, String> {
    postcard::from_bytes(bytes).map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
pub use web::{worker_main, Remote};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::Arc;

    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    use super::{decode, encode, FromWorker, MatchRecipe, SourceRecipe, Tick, ToWorker};
    use crate::driver::{CommandSource, DriverOptions, DriverResult, Inline, MAX_SPEED};
    use crate::sim::commands::SimCommand;
    use crate::sim::components::Team;
    use crate::sim::scenario::Scenario;
    use crate::sim::world::SimSnapshot;

    /// What the page has heard from the worker.
    #[derive(Default)]
    struct Inbox {
        snapshots: VecDeque<Vec<u8>>,
        tick_micros: u32,
        finished: Option<DriverResult>,
        failed: Option<String>,
        last_tick: u32,
    }

    /// The page's end of a simulation in a worker.
    pub struct Remote {
        worker: web_sys::Worker,
        inbox: Rc<RefCell<Inbox>>,
        _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
        _on_error: Closure<dyn FnMut(web_sys::Event)>,
        paused: Cell<bool>,
        viewer: Cell<Option<Team>>,
        speed: Cell<u32>,
    }

    /// The game's JavaScript and WebAssembly, as the page loaded them: the links trunk puts in
    /// the page to fetch them early.
    fn module_urls() -> Option<(String, String)> {
        let document = web_sys::window()?.document()?;
        let href = |selector: &str| -> Option<String> {
            let link = document.query_selector(selector).ok()??;
            js_sys::Reflect::get(&link, &"href".into()).ok()?.as_string().filter(|href| !href.is_empty())
        };
        Some((href("link[rel=modulepreload][href$='.js']")?, href("link[rel=preload][href$='.wasm']")?))
    }

    impl Remote {
        /// Starts the match in a worker, or nothing where the page cannot have one.
        pub fn start(recipe: MatchRecipe, scenario: &Scenario, source: CommandSource, paced: bool, options: DriverOptions) -> Option<Self> {
            let sent_source = SourceRecipe::of(source)?;
            let (glue, wasm) = module_urls()?;
            // Messages that come before the game's WebAssembly is running in the worker wait.
            let script = format!(
                "const queued = []; self.onmessage = (event) => queued.push(event.data);\n\
                 import({glue:?}).then(async (game) => {{ await game.default({{ module_or_path: {wasm:?} }}); game.sim_worker_main(queued); }})\n\
                 .catch((error) => self.postMessage(String(error && error.stack || error)));\n"
            );
            let parts = js_sys::Array::of1(&script.into());
            let bag = web_sys::BlobPropertyBag::new();
            bag.set_type("text/javascript");
            let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag).ok()?;
            let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
            let worker_options = web_sys::WorkerOptions::new();
            worker_options.set_type(web_sys::WorkerType::Module);
            worker_options.set_name("simulation");
            let worker = web_sys::Worker::new_with_options(&url, &worker_options);
            let _ = web_sys::Url::revoke_object_url(&url);
            let worker = worker.ok()?;
            let inbox = Rc::new(RefCell::new(Inbox::default()));
            let heard = Rc::clone(&inbox);
            let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                let data = event.data();
                let mut inbox = heard.borrow_mut();
                let Some(bytes) = data.dyn_ref::<js_sys::Uint8Array>().map(js_sys::Uint8Array::to_vec) else {
                    inbox.failed = Some(data.as_string().unwrap_or_else(|| "the worker did not start".into()));
                    return;
                };
                // Only the tag and the tick time are read now; the snapshot when a frame asks.
                match bytes.first() {
                    Some(0) => inbox.snapshots.push_back(bytes),
                    _ => match decode::<FromWorker>(&bytes) {
                        Ok(FromWorker::Finished(result)) => inbox.finished = Some(result),
                        Ok(FromWorker::Failed(why)) => inbox.failed = Some(why),
                        Ok(FromWorker::Snapshot { .. }) => unreachable!("tag 0"),
                        Err(why) => inbox.failed = Some(why),
                    },
                }
            });
            worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
            let erred = Rc::clone(&inbox);
            let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                event.prevent_default();
                let message = js_sys::Reflect::get(&event, &"message".into()).ok().and_then(|message| message.as_string()).unwrap_or_else(|| "the worker failed".into());
                erred.borrow_mut().failed = Some(message);
            });
            worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            let remote = Self {
                worker,
                inbox,
                _on_message: on_message,
                _on_error: on_error,
                paused: Cell::new(options.start_paused),
                viewer: Cell::new(options.viewer),
                speed: Cell::new(1),
            };
            remote.post(&ToWorker::Start { recipe, source: sent_source, paced, options, checksum: scenario.world.compute_checksum() });
            Some(remote)
        }

        fn post(&self, message: &ToWorker) {
            let bytes = js_sys::Uint8Array::from(encode(message).as_slice());
            let _ = self.worker.post_message_with_transfer(&bytes, &js_sys::Array::of1(&bytes.buffer()));
        }

        /// Why the worker cannot run the match, once it has said so.
        pub fn failure(&self) -> Option<String> {
            self.inbox.borrow().failed.clone()
        }

        pub fn send(&self, command: SimCommand) {
            self.post(&ToWorker::Command(command));
        }

        /// The oldest snapshot not yet taken, with what the tick behind it applied.
        pub fn try_snapshot(&self) -> Option<(Arc<SimSnapshot>, Option<Tick>)> {
            let bytes = self.inbox.borrow_mut().snapshots.pop_front()?;
            match decode::<FromWorker>(&bytes) {
                Ok(FromWorker::Snapshot { tick_micros, tick, snapshot }) => {
                    let mut inbox = self.inbox.borrow_mut();
                    inbox.tick_micros = tick_micros;
                    inbox.last_tick = snapshot.tick;
                    Some((Arc::new(*snapshot), tick))
                }
                Ok(_) => None,
                Err(why) => {
                    self.inbox.borrow_mut().failed = Some(why);
                    None
                }
            }
        }

        pub fn set_paused(&self, paused: bool) {
            self.paused.set(paused);
            self.post(&ToWorker::Paused(paused));
        }

        pub fn is_paused(&self) -> bool {
            self.paused.get()
        }

        pub fn set_viewer(&self, viewer: Option<Team>) {
            self.viewer.set(viewer);
            self.post(&ToWorker::Viewer(viewer));
        }

        pub fn viewer(&self) -> Option<Team> {
            self.viewer.get()
        }

        pub fn set_speed(&self, speed: u32) {
            self.speed.set(speed.clamp(1, MAX_SPEED));
            self.post(&ToWorker::Speed(speed));
        }

        pub fn speed(&self) -> u32 {
            self.speed.get()
        }

        pub fn last_tick_micros(&self) -> u32 {
            self.inbox.borrow().tick_micros
        }

        pub fn is_finished(&self) -> bool {
            let inbox = self.inbox.borrow();
            inbox.finished.is_some() && inbox.snapshots.is_empty()
        }

        /// The worker's last word on the match: its final state once finished, else the last
        /// tick seen, with no checksum, which only the worker's world has.
        pub fn finish(self) -> DriverResult {
            let inbox = self.inbox.borrow();
            inbox.finished.unwrap_or(DriverResult { tick: inbox.last_tick, checksum: 0 })
        }
    }

    impl Drop for Remote {
        fn drop(&mut self) {
            self.worker.set_onmessage(None);
            self.worker.set_onerror(None);
            self.worker.terminate();
        }
    }

    /// The worker's timer callback, which schedules itself again.
    type Pump = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

    /// The worker's simulation: the page's `Inline` driver, run here.
    struct Running {
        inline: Inline,
        reported_finish: bool,
    }

    fn scope() -> web_sys::DedicatedWorkerGlobalScope {
        js_sys::global().unchecked_into()
    }

    fn reply(message: &FromWorker) {
        let bytes = js_sys::Uint8Array::from(encode(message).as_slice());
        let _ = scope().post_message_with_transfer(&bytes, &js_sys::Array::of1(&bytes.buffer()));
    }

    /// Runs in the worker: takes the messages that came while the game was loading, then each
    /// as it comes, and ticks the match as `Inline` paces it, sending each tick's snapshot.
    pub fn worker_main(queued: js_sys::Array) {
        let running: Rc<RefCell<Option<Running>>> = Rc::new(RefCell::new(None));
        let pump: Pump = Rc::new(RefCell::new(None));
        let handle = {
            let running = Rc::clone(&running);
            let pump = Rc::clone(&pump);
            move |data: JsValue| {
                let Some(bytes) = data.dyn_ref::<js_sys::Uint8Array>().map(js_sys::Uint8Array::to_vec) else {
                    return;
                };
                let message = match decode::<ToWorker>(&bytes) {
                    Ok(message) => message,
                    Err(why) => return reply(&FromWorker::Failed(why)),
                };
                let mut slot = running.borrow_mut();
                match message {
                    ToWorker::Start { recipe, source, paced, options, checksum } => {
                        let scenario = match recipe.scenario() {
                            Ok(scenario) => scenario,
                            Err(why) => return reply(&FromWorker::Failed(why)),
                        };
                        if scenario.world.compute_checksum() != checksum {
                            return reply(&FromWorker::Failed("the worker's world differs from the page's".into()));
                        }
                        let Some(source) = source.source() else {
                            return reply(&FromWorker::Failed("unknown strategy".into()));
                        };
                        *slot = Some(Running { inline: Inline::new(scenario, source, paced, options, None, true), reported_finish: false });
                        drop(slot);
                        schedule(&pump, 0);
                    }
                    ToWorker::Command(command) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.pending.push(command);
                        }
                    }
                    ToWorker::Paused(paused) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.paused = paused;
                        }
                    }
                    ToWorker::Viewer(viewer) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.set_viewer(viewer);
                            send_snapshots(running);
                        }
                    }
                    ToWorker::Speed(speed) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.speed = speed.clamp(1, MAX_SPEED);
                        }
                    }
                }
            }
        };
        let handle = Rc::new(handle);
        // The pump: ticks what is due, sends the snapshots, and comes back when the next is.
        {
            let running = Rc::clone(&running);
            let again = Rc::clone(&pump);
            *pump.borrow_mut() = Some(Closure::<dyn FnMut()>::new(move || {
                let delay = {
                    let mut slot = running.borrow_mut();
                    let Some(state) = slot.as_mut() else { return };
                    state.inline.advance();
                    send_snapshots(state);
                    if state.inline.finished && !state.reported_finish {
                        state.reported_finish = true;
                        reply(&FromWorker::Finished(state.inline.result()));
                    }
                    state.inline.wait_ms()
                };
                schedule(&again, delay);
            }));
        }
        for data in queued.iter() {
            handle(data);
        }
        let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| handle(event.data()));
        scope().set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        // The worker lives as long as the page keeps it; so does its handler.
        on_message.forget();
    }

    fn send_snapshots(state: &mut Running) {
        let tick_micros = state.inline.tick_micros;
        while let Some(snapshot) = state.inline.snapshots.pop_front() {
            let tick = state.inline.ticks.as_mut().and_then(std::collections::VecDeque::pop_front).flatten();
            let snapshot = Box::new(Arc::try_unwrap(snapshot).unwrap_or_else(|shared| (*shared).clone()));
            reply(&FromWorker::Snapshot { tick_micros, tick, snapshot });
        }
    }

    fn schedule(pump: &Pump, delay_ms: i32) {
        if let Some(callback) = pump.borrow().as_ref() {
            let _ = scope().set_timeout_with_callback_and_timeout_and_arguments_0(callback.as_ref().unchecked_ref(), delay_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::AiBrain;
    use crate::sim::components::PlayerId;

    /// A recipe builds the world the page built, checksum for checksum, for each kind of map.
    #[test]
    fn recipes_build_the_same_world() {
        let recipes = [
            MatchRecipe { map: MapRef::Skirmish, seed: 7, per_team: 1, fog: true, battle: false, factions: Default::default() },
            MatchRecipe { map: MapRef::Bundled { name: "stillwater".into() }, seed: 3, per_team: 2, fog: false, battle: false, factions: Default::default() },
            MatchRecipe { map: MapRef::Playtest, seed: 1, per_team: 1, fog: true, battle: false, factions: Default::default() },
            MatchRecipe { map: MapRef::Skirmish, seed: 2, per_team: 1, fog: true, battle: true, factions: Default::default() },
        ];
        for recipe in recipes {
            let sent: MatchRecipe = decode(&encode(&recipe)).expect("decodes");
            assert_eq!(sent, recipe);
            let (page, worker) = (recipe.scenario().expect("builds"), sent.scenario().expect("builds"));
            assert_eq!(page.world.compute_checksum(), worker.world.compute_checksum(), "{recipe:?}");
        }
        let missing = MatchRecipe { map: MapRef::Bundled { name: "no_such_map".into() }, seed: 1, per_team: 1, fog: true, battle: false, factions: Default::default() };
        assert!(missing.scenario().is_err());
    }

    /// The factions cross with the recipe, so the worker's players are the page's, and a recipe
    /// from before factions reads as the Garrison Corps for both.
    #[test]
    fn a_recipe_carries_each_teams_faction() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        let directorate = db.find_faction("directorate").expect("the Directorate");
        let recipe = MatchRecipe { map: MapRef::Skirmish, seed: 5, per_team: 1, fog: true, battle: false, factions: [directorate, FactionId::GARRISON] };
        let back: MatchRecipe = serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe);
        let world = back.scenario().expect("builds").world;
        assert_eq!(world.factions, vec![directorate, FactionId::GARRISON]);
        let mut old = serde_json::to_value(&recipe).unwrap();
        old.as_object_mut().unwrap().remove("factions");
        let old: MatchRecipe = serde_json::from_value(old).unwrap();
        assert_eq!(old.factions, [FactionId::GARRISON; 2]);
    }

    /// Snapshots and commands cross as bytes and come back the same.
    #[test]
    fn messages_cross_unchanged() {
        let scenario = MatchRecipe { map: MapRef::Skirmish, seed: 5, per_team: 1, fog: true, battle: false, factions: Default::default() }.scenario().expect("builds");
        let mut world = scenario.world;
        let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), 5, Difficulty::Normal, Strategy::balanced())).collect();
        let mut commands = Vec::new();
        for _ in 0..600 {
            let mut pending = Vec::new();
            for brain in &mut brains {
                pending.extend(brain.think(&world));
            }
            commands.extend(pending.iter().cloned());
            world.advance_tick(&pending);
        }
        assert!(!commands.is_empty());
        for command in commands {
            let ToWorker::Command(back) = decode(&encode(&ToWorker::Command(command.clone()))).expect("decodes") else { panic!("a command") };
            assert_eq!(back, command);
        }
        for viewer in [None, Some(Team::Blue)] {
            let snapshot = world.snapshot_for(viewer);
            let bytes = encode(&FromWorker::Snapshot { tick_micros: 42, tick: Some(Tick { given: Vec::new(), checksum: Some(7) }), snapshot: Box::new(snapshot.clone()) });
            assert_eq!(bytes[0], 0, "the page reads a snapshot by its first byte");
            let FromWorker::Snapshot { tick_micros, tick, snapshot: back } = decode(&bytes).expect("decodes") else { panic!("a snapshot") };
            assert_eq!((tick_micros, tick.and_then(|tick| tick.checksum)), (42, Some(7)));
            assert_eq!(format!("{back:?}"), format!("{snapshot:?}"));
        }
    }

    /// The page's copy of a recording, kept from what the worker's ticks applied, is the
    /// recording the page would have made running the match itself.
    #[test]
    fn a_recording_from_the_worker_matches_one_made_on_the_page() {
        use crate::replay::{Replay, CHECKSUM_INTERVAL};
        use crate::sim::commands::PlayerCommand;
        let recipe = MatchRecipe { map: MapRef::Skirmish, seed: 4, per_team: 1, fog: true, battle: false, factions: Default::default() };
        let mut world = recipe.scenario().expect("builds").world;
        let header = Replay::header_for(&world, 4, MapRef::Skirmish, 1, |slot| format!("AI {}", slot + 1));
        let (mut on_page, mut from_worker) = (Replay::new(header.clone()), Replay::new(header));
        let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), 4, Difficulty::Normal, Strategy::balanced())).collect();
        for _ in 0..(CHECKSUM_INTERVAL * 3 + 7) {
            let mut given = Vec::new();
            for (player, brain) in brains.iter_mut().enumerate() {
                given.extend(brain.think(&world).into_iter().map(|command| PlayerCommand { player: PlayerId(player as u8), command }));
            }
            let bare: Vec<SimCommand> = given.iter().map(|given| given.command.clone()).collect();
            world.advance_tick(&bare);
            on_page.record(world.current_tick - 1, &given);
            on_page.after_tick(&world);
            // As the worker sends it, and the page reads it back.
            let checksum = world.current_tick.is_multiple_of(CHECKSUM_INTERVAL).then(|| world.compute_checksum());
            let sent: Tick = decode(&encode(&Tick { given, checksum })).expect("decodes");
            from_worker.record(world.current_tick - 1, &sent.given);
            from_worker.after_tick_at(world.current_tick, sent.checksum, world.match_result);
        }
        assert_eq!(on_page.to_bytes(), from_worker.to_bytes());
    }

    #[test]
    fn sources_cross_with_their_strategy() {
        let strategy = Strategy::named("turtle").expect("turtle");
        let source = CommandSource::PlayerVsAi { seed: 9, difficulty: Difficulty::Easy, strategy };
        let back = SourceRecipe::of(source).expect("not a replay").source().expect("known strategy");
        let CommandSource::PlayerVsAi { seed, difficulty, strategy: back_strategy } = back else { panic!("player vs AI") };
        assert_eq!((seed, difficulty, back_strategy.id.as_str()), (9, Difficulty::Easy, "turtle"));
        assert!(SourceRecipe::PlayerVsAi { seed: 1, normal: true, strategy: "nonsense".into() }.source().is_none());
    }
}
