//! Aircraft momentum (the design owner, 2026-12-01): a plane turns less sharply the faster it
//! flies, and given somewhere new to go it brakes for a tighter turn only when that gets it there
//! sooner than swinging wide at full speed.

use sim_engine::math::fp::{fp_int, Fp, Vec2Fp};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{Flight, SimId, Team, Turning};
use sim_engine::sim::config::{SimConfig, TerrainStyle};
use sim_engine::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn world() -> SimWorld {
    SimWorld::new(SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() }, 1)
}

fn flight(world: &SimWorld, id: SimId) -> Flight {
    *world.ecs.get::<&Flight>(world.unit_entity(id).unwrap()).unwrap()
}

fn facing(world: &SimWorld, id: SimId) -> Vec2Fp {
    world.ecs.get::<&Turning>(world.unit_entity(id).unwrap()).unwrap().facing
}

fn distance(world: &SimWorld, id: SimId, to: Vec2Fp) -> i64 {
    let at = world.unit_position(id).unwrap().xy();
    let (dx, dy) = (i64::from((at.x - to.x).to_num::<i32>()), i64::from((at.y - to.y).to_num::<i32>()));
    (dx * dx + dy * dy).isqrt()
}

/// The circle a plane of `key` flies at top speed, in whole units.
fn top_speed_circle(world: &SimWorld, key: &str) -> i32 {
    let blueprint = world.blueprints.get(world.blueprints.id(key));
    let degrees_a_tick = f64::from(blueprint.flight.expect("it flies").turn_rate) / 10.0;
    (blueprint.speed.to_num::<f64>() / degrees_a_tick.to_radians()).round() as i32
}

/// A plane of `key` at top speed, its new goal `goal` given to it in tenths of its top-speed
/// circle from where it is then (ahead, to its left), and the ticks it takes to come within half
/// that circle of it.
/// With `full_speed_only`, the plane can neither slow for a turn nor turn faster for having
/// slowed: the old way, for comparison.
fn ticks_to(key: &str, goal: (i32, i32), full_speed_only: bool) -> u32 {
    let mut world = world();
    let circle = top_speed_circle(&world, key);
    let near = i64::from(circle / 2);
    if full_speed_only {
        let id = world.blueprints.id(key);
        world.blueprints = std::sync::Arc::new(world.blueprints.with_unit(id, |unit| {
            let top = unit.speed;
            if let Some(flight) = unit.flight.as_mut() {
                flight.min_speed = top;
            }
        }));
    }
    let plane = world.spawn_mobile(world.blueprints.id(key), Team::Blue, point(2_000, 5_120));
    world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: point(10_000, 5_120) }]);
    let top = world.blueprints.get(world.blueprints.id(key)).speed;
    let up = (0..400).find(|_| {
        world.advance_tick(&[]);
        let flying = flight(&world, plane);
        flying.airborne() && flying.speed == top
    });
    assert!(up.is_some(), "{key} gets up to speed");
    let here = world.unit_position(plane).unwrap().xy();
    let ahead = facing(&world, plane);
    let (along, across) = (fp_int(goal.0 * circle / 10), fp_int(goal.1 * circle / 10));
    let target = Vec2Fp::new(here.x + ahead.x * along - ahead.y * across, here.y + ahead.y * along + ahead.x * across);
    world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: target }]);
    (1..600).find(|_| {
        world.advance_tick(&[]);
        distance(&world, plane, target) <= near
    })
    .unwrap_or(u32::MAX)
}

/// The turn rate rule itself: at top speed exactly the blueprint's, faster as it slows, and never
/// faster than at its slowest.
#[test]
fn planes_turn_faster_and_tighter_the_slower_they_fly() {
    let mut world = world();
    let plane = world.spawn_mobile(world.blueprints.id("t1_interceptor"), Team::Blue, point(2_000, 5_120));
    world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: point(9_000, 5_120) }]);
    // Once at top speed and heading east, a goal straight behind: it turns, and how much it turns
    // in a tick grows as it brakes.
    let top = world.blueprints.get(world.blueprints.id("t1_interceptor")).speed;
    assert!((0..400).any(|_| {
        world.advance_tick(&[]);
        flight(&world, plane).speed == top
    }));
    let here = world.unit_position(plane).unwrap().xy();
    world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: Vec2Fp::new(here.x - fp_int(400), here.y + fp_int(60)) }]);
    let mut turns: Vec<(Fp, i64)> = Vec::new();
    for _ in 0..12 {
        let before = facing(&world, plane);
        world.advance_tick(&[]);
        let now = facing(&world, plane);
        // The sine of the turn this tick, in raw bits: small angles compare as angles do.
        let sine = (i64::from(before.x.to_bits()) * i64::from(now.y.to_bits()) - i64::from(before.y.to_bits()) * i64::from(now.x.to_bits())).abs() >> 12;
        turns.push((flight(&world, plane).speed, sine));
    }
    let (slow_speed, slow_turn) = *turns.iter().filter(|turn| turn.1 > 0).min_by_key(|turn| turn.0).expect("it turned");
    let (fast_speed, fast_turn) = *turns.iter().filter(|turn| turn.1 > 0).max_by_key(|turn| turn.0).expect("it turned");
    assert!(slow_speed < fast_speed, "it braked for the turn: {turns:?}");
    assert!(slow_turn > fast_turn, "it turned faster once slower: {turns:?}");
}

/// A goal behind it is reached sooner by braking into a tight turn than by looping round at full
/// speed, and a goal well ahead just as soon as at full speed: slowing is a choice, made only
/// when it pays.
#[test]
fn planes_brake_for_a_turn_only_when_it_gets_them_there_sooner() {
    for key in ["t1_interceptor", "t1_air_scout", "t2_fighter_bomber", "t2_torpedo_bomber", "t3_air_superiority", "t3_strategic_bomber"] {
        // Close beside it, inside its circle at top speed.
        let beside = (2, 8);
        let (braking, looping) = (ticks_to(key, beside, false), ticks_to(key, beside, true));
        assert!(braking < looping, "{key} reaches a goal beside it in {braking} ticks braking, {looping} at full speed only");
        // Far ahead and a little aside: nothing to gain by slowing.
        let ahead = (300, 40);
        let (now, before) = (ticks_to(key, ahead, false), ticks_to(key, ahead, true));
        assert!(now <= before, "{key} reaches a goal ahead in {now} ticks, {before} at full speed only");
    }
}

/// How long each plane takes to reach goals around it, braking or not: a report, not a check.
#[test]
#[ignore = "report: cargo test --release --test air_turning_test -- --ignored --nocapture"]
fn report_turn_times() {
    for key in ["t1_interceptor", "t1_bomber", "t1_air_scout", "t2_fighter_bomber", "t2_torpedo_bomber", "t3_air_superiority", "t3_strategic_bomber", "t3_spy_plane"] {
        for goal in [(2, 8), (-10, 5), (-30, 10), (0, 20), (-100, 20), (100, 100), (300, 40)] {
            let shown = |ticks: u32| if ticks == u32::MAX { "never".to_string() } else { ticks.to_string() };
            let (now, before) = (shown(ticks_to(key, goal, false)), shown(ticks_to(key, goal, true)));
            println!("{key:22} goal {goal:?} tenths of its circle: {now} ticks braking, {before} at full speed only");
        }
    }
}
