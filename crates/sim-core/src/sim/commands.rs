use super::blueprints::{BlueprintId, EnhancementId};
use super::components::{BuildTask, PlayerId, SimId};
use crate::math::fp::Vec2Fp;

/// Player input. Every instance must apply the same commands on the same tick, in the same order.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SimCommand {
    Move { units: Vec<SimId>, goal: Vec2Fp },
    AttackMove { units: Vec<SimId>, goal: Vec2Fp },
    /// Move towards a unit, re-routing as it travels.
    Follow { units: Vec<SimId>, target: SimId },
    Stop { units: Vec<SimId> },
    /// Fire the commander's Discharge at one enemy, closing in first if need be.
    Discharge { unit: SimId, target: SimId },
    /// Close on one enemy and fire only at it.
    Attack { units: Vec<SimId>, target: SimId },
    /// Fire at a spot on the ground, walking into range first, until given another order.
    /// Shells that land on debris destroy it, and the mass in it with it.
    AttackGround { units: Vec<SimId>, point: Vec2Fp },
    /// Repeat a route. Combat units attack-move along it; engineers also reclaim and repair.
    /// Queued, it begins once what is already ordered is done, instead of replacing it.
    Patrol { units: Vec<SimId>, points: Vec<Vec2Fp>, queued: bool },
    /// Go there after finishing what is already ordered. A group shares one route, and ends
    /// up in a formation there.
    QueueMove { units: Vec<SimId>, goal: Vec2Fp, attack: bool },
    /// Attack one enemy after finishing what is already ordered, following it wherever it goes
    /// in the meantime. If it is gone by then, the attack is skipped.
    QueueAttack { units: Vec<SimId>, target: SimId },
    /// Attack-move in a spread: the group fans out into lanes on the way, each unit keeping to
    /// its own side so that no way crosses another, and comes at the goal from across an arc in
    /// ragged waves, then attack-moves over it spread across a front (`formation::plan_spread`).
    /// `queued` goes after what is already ordered.
    SpreadAttack { units: Vec<SimId>, goal: Vec2Fp, queued: bool },
    /// Travel together at the pace of the slowest, keeping a formation all the way there.
    /// `attack` stops the whole group to fight, and `queued` goes after what is already ordered.
    FormationMove { units: Vec<SimId>, goal: Vec2Fp, attack: bool, queued: bool },
    /// A move, attack-move, queued move or formation move whose formation at the goal faces
    /// `facing` rather than the way the group travels, and whose units turn on the spot to
    /// face it once there: the way the player dragged while holding the button down. The
    /// length of `facing` does not matter; zero, or any other order, is given as is.
    Faced { facing: Vec2Fp, order: Box<SimCommand> },
    /// Add a task after what is already ordered, for those that are builders.
    QueueTask { units: Vec<SimId>, task: BuildTask },
    /// Send a move that has not finished somewhere else, for everyone sharing it.
    MoveOrder { units: Vec<SimId>, task: BuildTask, goal: Vec2Fp },
    /// Put a build that has not started somewhere else, for everyone sharing it.
    MoveBuild { units: Vec<SimId>, task: BuildTask, cell_x: u32, cell_y: u32 },
    /// Build a structure with its corner at a terrain cell. `queued` keeps existing tasks.
    Build { units: Vec<SimId>, blueprint: BlueprintId, cell_x: u32, cell_y: u32, queued: bool },
    /// Add build power to a factory, a construction site, or another builder's work.
    Assist { units: Vec<SimId>, target: SimId },
    Reclaim { units: Vec<SimId>, target: SimId },
    Repair { units: Vec<SimId>, target: SimId },
    /// Builders take over an enemy unit (GAME_SPECIFICATION.md §5.3).
    Capture { units: Vec<SimId>, target: SimId },
    /// Add to a factory's queue. An item that is a factory is an upgrade. With an upgrade in
    /// its queue, a factory also takes what the upgrade will let it build, which waits behind it.
    QueueUnit { factory: SimId, blueprint: BlueprintId, count: u32 },
    /// Upgrade in place: a factory adds the upgrade to its queue, and a commander or structure
    /// starts upgrading, the commander standing still until it is done. A new order for a
    /// commander cancels its upgrade, losing what was spent on it.
    Upgrade { units: Vec<SimId> },
    /// Clear a factory's queue, keeping nothing in progress.
    ClearQueue { factory: SimId },
    /// Remove one order from builders' queues, wherever it has got to by now. The order is
    /// named rather than numbered, because the queue may have moved on since it was shown.
    /// A site that was already started stays where it is.
    CancelTask { units: Vec<SimId>, task: BuildTask },
    /// Remove one of an item from a factory's queue: the last, so that work under way is
    /// only lost if it is the only one. Removing an upgrade also removes what depended on it.
    RemoveQueued { factory: SimId, blueprint: BlueprintId },
    SetRepeat { factory: SimId, repeat: bool },
    /// Switch cloaks on or off, for the units that have one.
    SetCloak { units: Vec<SimId>, on: bool },
    /// Bring submarines up onto the water, where they can fire their deck guns and be fired on
    /// like ships, or take them back down, where only torpedoes reach them.
    SetSurfaced { units: Vec<SimId>, surfaced: bool },
    /// Start a field enhancement on each of these that can take it (GAME_SPECIFICATION.md §2.1).
    /// One in the same slot that it does not build on is removed first.
    Enhance { units: Vec<SimId>, enhancement: EnhancementId },
    /// Board a transport: the land units walk to it as it comes to them, and get in as they
    /// reach it, while there is room.
    Load { units: Vec<SimId>, transport: SimId },
    /// Fly to a spot and set down everything on board around it.
    Unload { transports: Vec<SimId>, point: Vec2Fp },
    /// Charge a teleport to a spot the team can sense, for each of these with a teleporter.
    Teleport { units: Vec<SimId>, point: Vec2Fp },
    /// Start counting down to blowing up, or stop counting for those that already are.
    SelfDestruct { units: Vec<SimId> },
    /// Pause or resume factories and construction sites. Anything else is left alone.
    SetPaused { units: Vec<SimId>, paused: bool },
    SetRally { factory: SimId, point: Vec2Fp },
    /// Send aircraft to land on one of their team's airfields, to refuel and be
    /// repaired (GAME_SPECIFICATION.md §10).
    Refit { units: Vec<SimId>, staging: SimId },
    /// The player's Repair order: builders help finish the one thing a unit, structure or
    /// factory is making or mending, then stop (`BuildTask::Finish`). `Repair` only mends.
    /// Last, so that replays saved before it still read.
    Finish { units: Vec<SimId>, target: SimId },
    /// Tell silos (the missile launchers, the strategic missile defense and the Strategic
    /// Missile Submarine) to build this many more missiles, on their missile queues: apart from
    /// any factory's queue (2026-12-07, the design owner's). A full silo waits until it fires.
    BuildMissiles { silos: Vec<SimId>, count: u32 },
    /// Take back this many of the missiles silos were told to build. With none left, the one
    /// under way is given up.
    RemoveMissiles { silos: Vec<SimId>, count: u32 },
    /// Keep silos building missiles whenever they have room, without being told each time.
    SetMissileRepeat { silos: Vec<SimId>, repeat: bool },
    /// Stop structures' upgrades in place (an extractor's, a radar's, a sonar's), from their
    /// upgrade queue. What was spent on one is lost, as a commander's is.
    CancelUpgrade { units: Vec<SimId> },
    /// The Refuel and repair order: send aircraft to `staging`, an airfield of their team, or
    /// with none named, to the nearest, to land on a pad once one is free for them, waiting
    /// their turn over it, and stay until they are refuelled and repaired. `queued` goes after
    /// what is already ordered, and what is queued after it waits until they are done. Last,
    /// so that replays saved before it still read.
    Dock { units: Vec<SimId>, staging: Option<SimId>, queued: bool },
}

/// A command and the player who gave it: what a replay records and what goes between players
/// online. The simulation applies `command` as it is; `player` says whose it was.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerCommand {
    pub player: PlayerId,
    pub command: SimCommand,
}
