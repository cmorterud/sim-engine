//! A move given with a facing (`SimCommand::Faced`): the way the player drags while holding the
//! button down. The group's formation at the goal faces that way, the preview the player sees
//! (`formation::arrival_spots`) shows the spots the units are really given, and each unit turns
//! to face that way once there.

use sim_engine::math::fp::{fp_int, Fp, Vec2Fp};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{OrderKind, SimId, Team, Turning, UnitStats};
use sim_engine::sim::config::{SimConfig, TerrainStyle};
use sim_engine::sim::formation::{arrival_spots, Mover};
use sim_engine::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn world() -> SimWorld {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    world.prepare_map();
    world
}

/// Light and heavy tanks, artillery and aircraft, standing in a loose block in the south west.
fn group(world: &mut SimWorld) -> Vec<SimId> {
    let mut units = Vec::new();
    for (index, key) in ["t1_medium_tank", "t1_medium_tank", "t1_medium_tank", "t1_medium_tank", "t1_light_artillery", "t1_light_artillery", "t1_engineer", "t1_interceptor", "t1_interceptor"].iter().enumerate() {
        let at = point(2_000 + (index as i32 % 3) * 60, 2_000 + (index as i32 / 3) * 60);
        units.push(world.spawn_mobile(world.blueprints.id(key), Team::Blue, at));
    }
    units
}

fn movers(world: &SimWorld, units: &[SimId]) -> Vec<Mover> {
    units
        .iter()
        .map(|&id| {
            let stats = world.ecs.get::<&UnitStats>(world.unit_entity(id).unwrap()).unwrap();
            Mover { id, position: world.unit_position(id).unwrap().xy(), radius: stats.radius, move_class: stats.move_class, is_structure: stats.is_structure }
        })
        .collect()
}

/// The spots the sim gave each unit, by id, for those given one.
fn given_spots(world: &SimWorld, units: &[SimId]) -> Vec<(SimId, Vec2Fp)> {
    let mut spots: Vec<(SimId, Vec2Fp)> = units.iter().filter_map(|&id| world.unit_order(id).and_then(|order| order.slot).map(|slot| (id, slot))).collect();
    spots.sort_unstable_by_key(|spot| spot.0);
    spots
}

fn previewed(world: &SimWorld, units: &[SimId], goal: Vec2Fp, attack: bool, facing: Option<Vec2Fp>) -> Vec<(SimId, Vec2Fp)> {
    let mut spots: Vec<(SimId, Vec2Fp)> = arrival_spots(&movers(world, units), goal, attack, false, facing, world.terrain.has_water()).into_iter().filter(|&(_, spot)| spot != goal).collect();
    spots.sort_unstable_by_key(|spot| spot.0);
    spots
}

/// Aircraft land on their spots by their own rules, and keep no order slot after the first tick
/// in every case; the ground units' are what the sim holds on to.
fn ground_only(world: &SimWorld, spots: Vec<(SimId, Vec2Fp)>) -> Vec<(SimId, Vec2Fp)> {
    spots.into_iter().filter(|&(id, _)| world.ecs.get::<&UnitStats>(world.unit_entity(id).unwrap()).unwrap().move_class != sim_engine::sim::components::MoveClass::Air).collect()
}

#[test]
fn the_preview_shows_the_spots_the_sim_gives_with_and_without_a_facing() {
    let goal = point(6_000, 7_000);
    for facing in [None, Some(Vec2Fp::new(Fp::ONE, Fp::ZERO)), Some((point(-3, 1)).normalized())] {
        for attack in [false, true] {
            let mut world = world();
            let units = group(&mut world);
            let preview = ground_only(&world, previewed(&world, &units, goal, attack, facing));
            let order = if attack { SimCommand::AttackMove { units: units.clone(), goal } } else { SimCommand::Move { units: units.clone(), goal } };
            let command = match facing {
                Some(facing) => SimCommand::Faced { facing, order: Box::new(order) },
                None => order,
            };
            world.advance_tick(&[command]);
            let given = ground_only(&world, given_spots(&world, &units));
            assert!(given.len() >= 6, "the ground units should each have a spot: {given:?}");
            assert_eq!(preview, given, "facing {facing:?}, attack {attack}");
            for &id in &units {
                assert_eq!(world.unit_order(id).unwrap().face, facing.map(|facing| facing.normalized()));
            }
        }
    }
}

/// The front row faces the way dragged: every spot lies across that way from the goal, the
/// first row ahead of the rest, rather than across the way the group came from.
#[test]
fn a_faced_formation_lines_up_across_the_way_dragged() {
    let mut world = world();
    let units = group(&mut world);
    let goal = point(6_000, 7_000);
    let east = Vec2Fp::new(Fp::ONE, Fp::ZERO);
    let spots = ground_only(&world, previewed(&world, &units, goal, false, Some(east)));
    // Going north east, the default grid's front is across north east; faced east, its rows run
    // north to south, so the spots spread further north to south than east to west.
    let spread = |axis: fn(Vec2Fp) -> Fp| {
        let values: Vec<Fp> = spots.iter().map(|&(_, spot)| axis(spot)).collect();
        *values.iter().max().unwrap() - *values.iter().min().unwrap()
    };
    assert!(spread(|spot| spot.y) > spread(|spot| spot.x), "faced east, the front runs north to south: {spots:?}");
}

/// Once there, each ground unit turns on the spot to face the way dragged, and stays so.
#[test]
fn units_turn_to_face_the_way_dragged_once_there() {
    let mut world = world();
    let units = group(&mut world);
    let goal = point(3_000, 3_400);
    let west = Vec2Fp::new(-Fp::ONE, Fp::ZERO);
    world.advance_tick(&[SimCommand::Faced { facing: west.scaled(fp_int(7)), order: Box::new(SimCommand::Move { units: units.clone(), goal }) }]);
    for _ in 0..1_500 {
        world.advance_tick(&[]);
    }
    for &id in &units {
        let entity = world.unit_entity(id).unwrap();
        if world.ecs.get::<&UnitStats>(entity).unwrap().move_class == sim_engine::sim::components::MoveClass::Air {
            continue;
        }
        let order = world.unit_order(id).unwrap();
        assert_eq!(order.kind, OrderKind::Idle, "{id:?} should have arrived");
        let facing = world.ecs.get::<&Turning>(entity).unwrap().facing;
        assert!(facing.x < Fp::from_num(-0.99), "{id:?} should face west, faces {facing:?}");
        assert_eq!(order.face, None, "done turning, it forgets the facing");
    }
}

/// A facing on anything but a move is ignored, and a zero facing gives the move as is.
#[test]
fn a_facing_on_another_order_or_of_no_length_changes_nothing() {
    let goal = point(6_000, 7_000);
    let mut plain = world();
    let units = group(&mut plain);
    let mut faced = world();
    assert_eq!(group(&mut faced), units);
    plain.advance_tick(&[SimCommand::Move { units: units.clone(), goal }]);
    faced.advance_tick(&[SimCommand::Faced { facing: Vec2Fp::ZERO, order: Box::new(SimCommand::Move { units: units.clone(), goal }) }]);
    assert_eq!(given_spots(&plain, &units), given_spots(&faced, &units));
    assert!(units.iter().all(|&id| faced.unit_order(id).unwrap().face.is_none()));
    faced.advance_tick(&[SimCommand::Faced { facing: Vec2Fp::new(Fp::ONE, Fp::ZERO), order: Box::new(SimCommand::Stop { units: units.clone() }) }]);
    assert!(units.iter().all(|&id| faced.unit_order(id).unwrap().kind == OrderKind::Idle && faced.unit_order(id).unwrap().face.is_none()));
}

/// What the player's client does: plans the preview from what it is shown, and gives the move
/// with the way dragged. The spots shown are the spots given.
#[test]
fn the_client_preview_matches_the_move_it_gives() {
    use sim_engine::input::orders::{drag_facing, faced_commands, move_preview};
    let mut world = world();
    let units = group(&mut world);
    let goal = [6_000.0, 7_000.0];
    // Pressed at the goal and dragged up and to the left on the screen, which here lands on the
    // ground south east of it.
    let facing = drag_facing(goal, Some([6_300.0, 6_600.0]), [400.0, 300.0], [450.0, 340.0]).unwrap();
    assert!((facing[0] - 0.6).abs() < 1e-9 && (facing[1] + 0.8).abs() < 1e-9);
    assert_eq!(drag_facing(goal, Some([6_300.0, 6_600.0]), [400.0, 300.0], [405.0, 303.0]), None, "a click held still has no facing");
    let orders = vec![SimCommand::Move { units: units.clone(), goal: point(6_000, 7_000) }];
    let snapshot = world.snapshot();
    let preview = move_preview(&orders, Some(facing), &snapshot.units, &world.blueprints, world.terrain.has_water());
    assert_eq!(preview.len(), units.len());
    world.advance_tick(&faced_commands(orders, facing));
    for (id, slot) in ground_only(&world, given_spots(&world, &units)) {
        let shown = preview.iter().find(|spot| spot.id == id).unwrap();
        assert!((shown.point[0] - slot.x.to_num::<f64>()).abs() < 1e-6 && (shown.point[1] - slot.y.to_num::<f64>()).abs() < 1e-6, "{id:?}: shown {shown:?}, given {slot:?}");
        assert_eq!(shown.facing, facing);
    }
}

/// A lake in the middle of open ground, so that hovercraft route apart from land units.
fn world_with_lake() -> SimWorld {
    use sim_engine::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};
    const MAP: i32 = 10_240;
    let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let cells = (MAP / 20) as usize;
    let samples = cells + 1;
    let height = |x: usize, y: usize| {
        let (wx, wy) = (x as i32 * 20, y as i32 * 20);
        if (4_000..=6_000).contains(&wx) && (4_000..=6_000).contains(&wy) { -40 } else { 20 }
    };
    let heights: Vec<i16> = (0..samples * samples).map(|index| (height(index % samples, index / samples) << HEIGHT_FRAC_BITS) as i16).collect();
    let blocked: Vec<bool> = (0..cells * cells)
        .map(|cell| {
            let (x, y) = (cell % cells, cell / cells);
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().any(|&(cx, cy)| height(cx, cy) < 0)
        })
        .collect();
    let terrain = Terrain::from_heights(MAP, heights, &blocked, Fp::ZERO);
    let mut world = SimWorld::with_terrain(config, 1, terrain);
    world.prepare_map();
    world
}

/// Hovercraft and land units take a route each, and without a facing, each part stands in a
/// grid of its own centered on the goal, over the other. Given a facing, the whole group stands
/// in one grid, and the preview shows the same spots.
#[test]
fn a_faced_group_of_several_kinds_stands_in_one_grid() {
    let mut world = world_with_lake();
    assert!(world.terrain.has_water());
    let mut units = Vec::new();
    for (index, key) in ["t1_medium_tank", "t1_medium_tank", "t1_medium_tank", "t1_medium_tank", "t2_assault_hovercraft", "t2_assault_hovercraft", "t2_assault_hovercraft"].iter().enumerate() {
        units.push(world.spawn_mobile(world.blueprints.id(key), Team::Blue, point(2_000 + index as i32 * 80, 2_000)));
    }
    let goal = point(2_500, 8_000);
    let north = Vec2Fp::new(Fp::ZERO, Fp::ONE);
    let spacing = |spots: &[(SimId, Vec2Fp)]| spots.iter().enumerate().flat_map(|(index, a)| spots[index + 1..].iter().map(move |b| (a.1 - b.1).length_squared())).min().unwrap();
    let largest = movers(&world, &units).iter().map(|mover| mover.radius).max().unwrap();
    let gap = largest * 2;
    // Without one, as before: two grids over each other, units' spots overlapping.
    let plain = previewed(&world, &units, goal, false, None);
    assert!(spacing(&plain) < gap * gap, "two grids on one goal overlap: {plain:?}");
    let preview = previewed(&world, &units, goal, false, Some(north));
    world.advance_tick(&[SimCommand::Faced { facing: north, order: Box::new(SimCommand::Move { units: units.clone(), goal }) }]);
    let given = given_spots(&world, &units);
    assert_eq!(given.len(), units.len());
    assert_eq!(preview, given);
    assert!(spacing(&given) >= gap * gap, "no two spots overlap: {given:?}");
}

/// Aircraft alone on a formation attack-move keep a grid to the goal, and the preview shows it.
#[test]
fn the_preview_shows_aircraft_formation_attack_moves() {
    let mut world = world();
    let units: Vec<SimId> = (0..4).map(|index| world.spawn_mobile(world.blueprints.id("t1_interceptor"), Team::Blue, point(2_000 + index * 60, 2_000))).collect();
    let goal = point(6_000, 7_000);
    let north = Vec2Fp::new(Fp::ZERO, Fp::ONE);
    let mut preview: Vec<(SimId, Vec2Fp)> = arrival_spots(&movers(&world, &units), goal, true, true, Some(north), false);
    preview.sort_unstable_by_key(|spot| spot.0);
    world.advance_tick(&[SimCommand::Faced { facing: north, order: Box::new(SimCommand::FormationMove { units: units.clone(), goal, attack: true, queued: false }) }]);
    let given = given_spots(&world, &units);
    assert_eq!(given.len(), units.len());
    assert_eq!(preview, given);
}
