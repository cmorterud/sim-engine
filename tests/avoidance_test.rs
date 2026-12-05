//! Look-ahead avoidance: units on the ground steer round friends whose way will cross theirs
//! before they touch, rather than bump into them and be pushed apart after.

use sim_engine::math::fp::{fp_int, Fp, Vec2Fp};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{OrderKind, SimId, Team, Turning};
use sim_engine::sim::config::{SimConfig, TerrainStyle};
use sim_engine::sim::world::SimWorld;

const MAP: i32 = 5_120;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn world() -> SimWorld {
    let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    world.prepare_map();
    world
}

fn spawn(world: &mut SimWorld, key: &str, at: Vec2Fp, facing: Vec2Fp) -> SimId {
    let id = world.spawn_mobile(world.blueprints.id(key), Team::Blue, at);
    world.ecs.get::<&mut Turning>(world.unit_entity(id).unwrap()).unwrap().facing = facing;
    id
}

/// How many pairs of `units` overlap right now.
fn touching(world: &SimWorld, units: &[SimId]) -> usize {
    let at: Vec<(Vec2Fp, f64)> = units
        .iter()
        .filter_map(|&id| {
            let entity = world.unit_entity(id)?;
            let radius = world.ecs.get::<&sim_engine::sim::components::UnitStats>(entity).ok()?.radius.to_num::<f64>();
            Some((world.unit_position(id)?.xy(), radius))
        })
        .collect();
    let mut count = 0;
    for (index, &(here, radius)) in at.iter().enumerate() {
        for &(there, other) in &at[index + 1..] {
            if (here - there).length_squared().to_num::<f64>().sqrt() < radius + other - 0.5 {
                count += 1;
            }
        }
    }
    count
}

fn arrived(world: &SimWorld, units: &[SimId]) -> bool {
    units.iter().all(|&id| world.unit_order(id).is_none_or(|order| order.kind == OrderKind::Idle))
}

/// Two tanks sent at each other's spots, dead on, bear off to their own right and pass without
/// touching, and both still get where they were going.
#[test]
fn two_friends_meeting_dead_on_pass_without_touching() {
    for key in ["t1_medium_tank", "t1_engineer", "t2_heavy_tank"] {
        let mut world = world();
        let east = spawn(&mut world, key, point(1_000, 2_000), Vec2Fp::new(Fp::ONE, Fp::ZERO));
        let west = spawn(&mut world, key, point(1_600, 2_000), Vec2Fp::new(-Fp::ONE, Fp::ZERO));
        world.advance_tick(&[
            SimCommand::Move { units: vec![east], goal: point(1_600, 2_000) },
            SimCommand::Move { units: vec![west], goal: point(1_000, 2_000) },
        ]);
        let mut touched = 0;
        for _ in 0..1_500 {
            world.advance_tick(&[]);
            touched += touching(&world, &[east, west]);
            if arrived(&world, &[east, west]) {
                break;
            }
        }
        assert_eq!(touched, 0, "two {key}s touched for {touched} ticks");
        for (id, goal) in [(east, point(1_600, 2_000)), (west, point(1_000, 2_000))] {
            let here = world.unit_position(id).unwrap().xy();
            assert!((here - goal).length_squared() < fp_int(20) * fp_int(20), "a {key} stopped at {here:?}, short of {goal:?}");
        }
    }
}

/// Two columns of ten tanks sent through each other, each to the other's side, go round each
/// other: before look-ahead, tanks of the two columns overlapped for 38 pair-ticks on the way
/// (8 with it).
#[test]
fn two_columns_crossing_mostly_go_round_each_other() {
    let mut world = world();
    let mut east = Vec::new();
    let mut west = Vec::new();
    for row in 0..10 {
        let y = 1_800 + row * 40;
        east.push(spawn(&mut world, "t1_medium_tank", point(1_000, y), Vec2Fp::new(Fp::ONE, Fp::ZERO)));
        west.push(spawn(&mut world, "t1_medium_tank", point(1_800, y + 20), Vec2Fp::new(-Fp::ONE, Fp::ZERO)));
    }
    world.advance_tick(&[
        SimCommand::Move { units: east.clone(), goal: point(1_800, 1_990) },
        SimCommand::Move { units: west.clone(), goal: point(1_000, 1_990) },
    ]);
    let all: Vec<SimId> = east.iter().chain(&west).copied().collect();
    let (mut touched, mut ticks, mut crossing) = (0, 0, 0);
    for _ in 0..3_000 {
        world.advance_tick(&[]);
        ticks += 1;
        touched += touching(&world, &all);
        crossing += touching(&world, &all) - touching(&world, &east) - touching(&world, &west);
        if arrived(&world, &all) {
            break;
        }
    }
    println!("touching pair-ticks {touched} (across {crossing}), arrived after {ticks} ticks");
    assert!(arrived(&world, &all), "not everyone arrived in {ticks} ticks");
    assert!(crossing <= 20, "the columns overlapped for {crossing} pair-ticks");
}

/// Two groups of twenty tanks sent through the same gap in a wall from either side, each to
/// the other's side, all get through: steering round each other does not jam the gap. Before
/// look-ahead they drove through each other there, overlapping for 177 pair-ticks (49 with it),
/// and all were through about 2 s sooner.
#[test]
fn two_groups_through_one_gap_both_get_through() {
    let mut world = world();
    // A wall across the map at y 2,500..2,560 with a gap 120 wide in the middle.
    world.add_box_obstacle(sim_engine::math::rect::RectFp::new(point(400, 2_500), point(2_500, 2_560)));
    world.add_box_obstacle(sim_engine::math::rect::RectFp::new(point(2_620, 2_500), point(4_700, 2_560)));
    world.prepare_map();
    let mut south = Vec::new();
    let mut north = Vec::new();
    for index in 0..20 {
        let (column, row) = (index % 5, index / 5);
        south.push(spawn(&mut world, "t1_medium_tank", point(2_460 + column * 40, 2_100 + row * 40), Vec2Fp::new(Fp::ZERO, Fp::ONE)));
        north.push(spawn(&mut world, "t1_medium_tank", point(2_480 + column * 40, 2_960 - row * 40), Vec2Fp::new(Fp::ZERO, -Fp::ONE)));
    }
    world.advance_tick(&[
        SimCommand::Move { units: south.clone(), goal: point(2_560, 3_000) },
        SimCommand::Move { units: north.clone(), goal: point(2_560, 2_060) },
    ]);
    let all: Vec<SimId> = south.iter().chain(&north).copied().collect();
    let (mut touched, mut crossing, mut ticks) = (0, 0, 0);
    for _ in 0..4_000 {
        world.advance_tick(&[]);
        ticks += 1;
        touched += touching(&world, &all);
        crossing += touching(&world, &all) - touching(&world, &south) - touching(&world, &north);
        if arrived(&world, &all) {
            break;
        }
    }
    println!("gap: touching pair-ticks {touched} (across {crossing}), arrived after {ticks} ticks");
    assert!(arrived(&world, &all), "not everyone got through in {ticks} ticks");
    assert!(crossing <= 90, "the two groups overlapped for {crossing} pair-ticks in the gap");
    for &id in &south {
        assert!(world.unit_position(id).unwrap().y > fp_int(2_560), "a tank from the south stayed south");
    }
    for &id in &north {
        assert!(world.unit_position(id).unwrap().y < fp_int(2_500), "a tank from the north stayed north");
    }
}

/// Forty tanks sent one way through a gap get through about as fast as before look-ahead: the
/// last was through after 81 ticks then, 85 with it.
#[test]
fn one_group_through_a_gap_is_not_slowed() {
    let mut world = world();
    world.add_box_obstacle(sim_engine::math::rect::RectFp::new(point(400, 2_500), point(2_500, 2_560)));
    world.add_box_obstacle(sim_engine::math::rect::RectFp::new(point(2_620, 2_500), point(4_700, 2_560)));
    world.prepare_map();
    let mut tanks = Vec::new();
    for index in 0..40 {
        let (column, row) = (index % 8, index / 8);
        tanks.push(spawn(&mut world, "t1_medium_tank", point(2_400 + column * 40, 2_100 + row * 40), Vec2Fp::new(Fp::ZERO, Fp::ONE)));
    }
    world.advance_tick(&[SimCommand::Move { units: tanks.clone(), goal: point(2_560, 3_200) }]);
    let mut ticks = 0;
    let mut through_at = None;
    for _ in 0..4_000 {
        world.advance_tick(&[]);
        ticks += 1;
        let through = tanks.iter().filter(|&&id| world.unit_position(id).unwrap().y > fp_int(2_600)).count();
        if through == tanks.len() && through_at.is_none() {
            through_at = Some(ticks);
        }
        if arrived(&world, &tanks) {
            break;
        }
    }
    println!("one way: all through after {through_at:?}, arrived after {ticks} ticks, touching {}", touching(&world, &tanks));
    assert!(arrived(&world, &tanks));
    assert!(through_at.is_some_and(|ticks| ticks <= 95), "the last tank was through only after {through_at:?} ticks");
}
