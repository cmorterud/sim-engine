//! Aircraft and anti-air (GAME_SPECIFICATION.md §10): aircraft fly over anything, land when
//! they have nothing to do, and only anti-air weapons can hit them in flight.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Combat, OrderKind, SimId, Team, Turning};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::math::rect::RectFp;
use sim_core::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.base_energy_capacity, &mut economy.energy_capacity] {
            *value = Res::from_num(1_000_000);
        }
        economy.mass = Res::from_num(500_000);
        economy.energy = Res::from_num(500_000);
    }
    world
}

fn spawn(world: &mut SimWorld, key: &str, team: Team, at: Vec2Fp) -> SimId {
    world.spawn_mobile(world.blueprints.id(key), team, at)
}

fn run(world: &mut SimWorld, ticks: u32) {
    for _ in 0..ticks {
        world.advance_tick(&[]);
    }
}

/// The air scout's flying height, as the unit data has it.
fn scout_height(world: &SimWorld) -> Fp {
    world.blueprints.get(world.blueprints.id("t1_air_scout")).flight.expect("the scout flies").elevation
}

fn distance(world: &SimWorld, id: SimId, to: Vec2Fp) -> i64 {
    let at = world.unit_position(id).unwrap().xy();
    let (dx, dy) = (i64::from((at.x - to.x).to_num::<i32>()), i64::from((at.y - to.y).to_num::<i32>()));
    (dx * dx + dy * dy).isqrt()
}

#[test]
fn aircraft_fly_over_walls_at_their_height_and_land_where_they_were_sent() {
    let mut world = world();
    // A wall across the map that no land unit can cross.
    world.add_box_obstacle(RectFp::new(point(2_000, 0), point(2_200, 5_120)));
    world.prepare_map();
    let scout = spawn(&mut world, "t1_air_scout", Team::Blue, point(1_000, 2_500));
    let goal = point(3_500, 2_500);
    world.advance_tick(&[SimCommand::Move { units: vec![scout], goal }]);
    let approach = (0..400).find(|_| {
        world.advance_tick(&[]);
        let at = world.unit_position(scout).unwrap();
        let reserved = flight(&world, scout).spot.is_some();
        assert!(reserved || at.z == world.terrain.height_at(at.xy()) + scout_height(&world), "it flies at its own height");
        reserved
    });
    assert!(approach.is_some(), "it should start landing");
    assert_eq!(world.unit_order(scout).unwrap().kind, OrderKind::Move);
    assert!(distance(&world, scout, goal) < 800, "close enough to slow down onto it");
    // It slows, comes down, and rests on the goal itself.
    run(&mut world, 60);
    let landed = world.unit_position(scout).unwrap();
    assert_eq!(world.unit_order(scout).unwrap().kind, OrderKind::Idle);
    let radius = world.blueprints.get(world.blueprints.id("t1_air_scout")).radius;
    assert_eq!(landed.z, world.terrain.height_at(landed.xy()) + radius, "it rests on the ground, its body's radius up");
    assert!(distance(&world, scout, goal) < 2, "on the goal: {landed:?}");
    run(&mut world, 50);
    assert_eq!(world.unit_position(scout), Some(landed), "landed, it stays put");
    // Given an order, it takes off again.
    world.advance_tick(&[SimCommand::Move { units: vec![scout], goal: point(1_000, 2_500) }]);
    run(&mut world, 40);
    let at = world.unit_position(scout).unwrap();
    assert_eq!(at.z, world.terrain.height_at(at.xy()) + scout_height(&world), "back at its height");
}

#[test]
fn aircraft_with_nowhere_to_land_circle() {
    let mut world = world();
    // A wall too wide to land on, under a scout with nothing to do, wider than the circle it
    // flies and the furthest it looks for somewhere to land.
    world.add_box_obstacle(RectFp::new(point(600, 600), point(4_400, 4_400)));
    world.prepare_map();
    let scout = spawn(&mut world, "t1_air_scout", Team::Blue, point(2_500, 2_500));
    let mut moved = 0;
    for _ in 0..200 {
        let before = world.unit_position(scout).unwrap().xy();
        world.advance_tick(&[]);
        moved += distance(&world, scout, before);
        assert!(distance(&world, scout, point(2_500, 2_500)) < 800, "it circles close by");
    }
    assert!(moved > 200 * 30, "it never stops: {moved}");
    let at = world.unit_position(scout).unwrap();
    assert_eq!(at.z, world.terrain.height_at(at.xy()) + scout_height(&world));
}

#[test]
fn a_landed_aircraft_is_hit_by_ground_fire_and_not_by_anti_air() {
    let mut world = world();
    let scout = spawn(&mut world, "t1_air_scout", Team::Red, point(2_500, 2_500));
    run(&mut world, 60);
    let landed = world.unit_position(scout).unwrap().xy();
    // Anti-air beside it does nothing to it.
    let mobile = spawn(&mut world, "t1_mobile_aa", Team::Blue, landed + point(150, 0));
    run(&mut world, 50);
    let full = world.blueprints.get(world.blueprints.id("t1_air_scout")).health;
    assert_eq!(world.unit_health(scout), Some(full), "anti-air cannot hit a landed aircraft");
    assert!(world.unit_health(mobile).is_some());
    // A tank can.
    spawn(&mut world, "t2_heavy_tank", Team::Blue, landed + point(0, 150));
    run(&mut world, 50);
    assert!(world.unit_health(scout).is_none(), "a tank should destroy the landed scout");
}

#[test]
fn only_anti_air_weapons_hit_aircraft_and_most_hit_nothing_else() {
    let mut world = world();
    // An unarmed scout and an interceptor making passes over a tank.
    let scout = spawn(&mut world, "t1_air_scout", Team::Red, point(2_500, 2_500));
    let tank = spawn(&mut world, "t2_heavy_tank", Team::Blue, point(2_500, 2_520));
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Red, point(2_400, 2_500));
    world.advance_tick(&[SimCommand::Follow { units: vec![scout, interceptor], target: tank }]);
    // Ordered to, the tank still cannot attack an aircraft.
    world.advance_tick(&[SimCommand::Attack { units: vec![tank], target: scout }]);
    run(&mut world, 200);
    assert_eq!(world.unit_order(tank).unwrap().kind, OrderKind::Idle, "a tank cannot be told to attack an aircraft");
    assert_eq!(world.unit_health(scout), Some(world.blueprints.get(world.blueprints.id("t1_air_scout")).health), "ground guns cannot hit aircraft");
    let tank_health = world.unit_health(tank).unwrap();
    let full = fp_int(world.blueprints.get(world.blueprints.id("t2_heavy_tank")).health.to_num::<i32>());
    assert_eq!(tank_health, full, "the interceptor does not shoot at the tank");
    assert!(world.unit_health(interceptor).is_some());
}

#[test]
fn interceptors_shoot_down_aircraft() {
    let mut world = world();
    let bomber = spawn(&mut world, "t1_bomber", Team::Red, point(2_500, 2_500));
    // Aircraft only fight what comes within range of their weapons.
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Blue, point(2_200, 2_300));
    // Kept in the air by an order. A landed aircraft is safe from interceptors.
    world.advance_tick(&[SimCommand::Follow { units: vec![bomber], target: interceptor }]);
    // 215 health at 50 a second is about five seconds of fire, once its nose is round on the
    // bomber, which circles after it: its guns are fixed to face forward.
    run(&mut world, 250);
    assert!(world.unit_health(bomber).is_none(), "the bomber should be shot down");
    assert!(world.unit_health(interceptor).is_some());
}

#[test]
fn anti_air_on_the_ground_shoots_down_aircraft() {
    let mut world = world();
    let turret = world.spawn_finished_structure(world.blueprints.id("t1_aa_turret"), Team::Blue, 100, 125).unwrap();
    let scout = spawn(&mut world, "t1_air_scout", Team::Red, point(2_300, 2_500));
    world.advance_tick(&[SimCommand::Follow { units: vec![scout], target: turret }]);
    run(&mut world, 100);
    assert!(world.unit_health(scout).is_none(), "the turret should shoot the scout down");
    assert!(world.unit_health(turret).is_some());

    let mut world = self::world();
    let mobile = spawn(&mut world, "t1_mobile_aa", Team::Blue, point(2_000, 2_500));
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Red, point(2_300, 2_500));
    world.advance_tick(&[SimCommand::Follow { units: vec![interceptor], target: mobile }]);
    // Its shells miss an interceptor about as often as not, so twice its steady fire's time, and
    // a few seconds to get it in range.
    let gun = world.blueprints.get(world.blueprints.id("t1_mobile_aa")).weapon.expect("anti-air has a gun");
    let health = world.unit_health(interceptor).expect("alive").to_num::<f64>();
    let seconds = health / (gun.damage.to_num::<f64>() * 10.0 / f64::from(gun.reload_ticks));
    run(&mut world, ((seconds * 2.0 + 5.0) * 10.0) as u32);
    assert!(world.unit_health(interceptor).is_none(), "mobile anti-air should shoot the interceptor down");
    assert!(world.unit_health(mobile).is_some());
}

/// Out of fuel, a bomber flies low and slow, and still bombs from there.
#[test]
fn a_bomber_out_of_fuel_still_bombs() {
    let mut world = world();
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 150, 125).unwrap();
    let bomber = spawn(&mut world, "t1_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: generator }]);
    set_fuel(&mut world, bomber, 1);
    let health = world.blueprints.get(world.blueprints.id("power_generator")).health;
    let hit = (0..600).find(|_| {
        world.advance_tick(&[]);
        world.unit_health(generator).is_none_or(|now| now < health)
    });
    assert!(flight(&world, bomber).out_of_fuel());
    assert!(hit.is_some(), "a bomb should land within a minute");
}

#[test]
fn bombers_make_passes_over_a_structure_until_it_is_destroyed() {
    let mut world = world();
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 150, 125).unwrap();
    let bomber = spawn(&mut world, "t1_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: generator }]);
    let health = world.blueprints.get(world.blueprints.id("power_generator")).health;
    let mut first_hit = None;
    for tick in 0..1_500 {
        world.advance_tick(&[]);
        match world.unit_health(generator) {
            Some(now) if now < health && first_hit.is_none() => first_hit = Some(tick),
            None => break,
            _ => {}
        }
    }
    assert!(first_hit.is_some_and(|tick| tick < 300), "the first bomb should land soon: {first_hit:?}");
    assert!(world.unit_health(generator).is_none(), "repeated passes should destroy it");
    // With its target gone, it has nothing to do, and lands.
    run(&mut world, 60);
    assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Idle);
    let at = world.unit_position(bomber).unwrap();
    assert_eq!(at.z, world.terrain.height_at(at.xy()) + fp_int(10));
}

#[test]
fn an_air_factory_builds_aircraft_that_fly_to_its_rally_point() {
    let mut world = world();
    let factory = world.spawn_finished_structure(world.blueprints.id("air_factory"), Team::Blue, 50, 50).unwrap();
    let interceptor = world.blueprints.id("t1_interceptor");
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: interceptor, count: 1 }]);
    world.advance_tick(&[SimCommand::SetRally { factory, point: point(3_000, 3_000) }]);
    // 500 build time at the factory's 20 build power is 25 seconds.
    run(&mut world, 400);
    let built: Vec<SimId> = world
        .units
        .iter()
        .map(|unit| unit.0)
        .filter(|&id| world.ecs.get::<&sim_core::sim::components::Blueprinted>(world.unit_entity(id).unwrap()).is_ok_and(|unit| unit.0 == interceptor))
        .collect();
    assert_eq!(built.len(), 1);
    assert!(distance(&world, built[0], point(3_000, 3_000)) < 800, "it flew to the rally point");
}

#[test]
fn air_battles_are_deterministic() {
    let play = || {
        let mut world = world();
        let mut ids = Vec::new();
        for index in 0..4 {
            ids.push(spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000 + index * 40, 1_000)));
            ids.push(spawn(&mut world, "t1_bomber", Team::Red, point(3_000 + index * 40, 3_000)));
        }
        world.spawn_finished_structure(world.blueprints.id("t1_aa_turret"), Team::Red, 150, 150).unwrap();
        world.advance_tick(&[SimCommand::Move { units: ids.iter().copied().step_by(2).collect(), goal: point(3_000, 3_000) }]);
        let mut checksums = Vec::new();
        for _ in 0..400 {
            world.advance_tick(&[]);
            checksums.push(world.compute_checksum());
        }
        (checksums, world.units.len())
    };
    let first = play();
    assert!(first.1 < 9, "some should have been shot down");
    assert_eq!(first, play());
}


#[test]
fn an_aircraft_told_to_follow_a_unit_keeps_with_it() {
    let mut world = world();
    let tank = spawn(&mut world, "t2_heavy_tank", Team::Blue, point(1_000, 2_500));
    let scout = spawn(&mut world, "t1_air_scout", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Follow { units: vec![scout], target: tank }]);
    world.advance_tick(&[SimCommand::Move { units: vec![tank], goal: point(4_000, 2_500) }]);
    for _ in 0..600 {
        world.advance_tick(&[]);
    }
    let at = world.unit_position(tank).unwrap().xy();
    assert!(distance(&world, scout, at) < 800, "the scout stays over the tank");
    assert_ne!(world.unit_order(scout).unwrap().kind, OrderKind::Idle, "and is still following it");
}

fn flight(world: &SimWorld, id: SimId) -> sim_core::sim::components::Flight {
    *world.ecs.get::<&sim_core::sim::components::Flight>(world.unit_entity(id).unwrap()).unwrap()
}

fn landed_bomber(world: &mut SimWorld) -> (SimId, Vec2Fp) {
    let bomber = spawn(world, "t3_strategic_bomber", Team::Blue, point(2_000, 2_500));
    run(world, 80);
    assert!(!flight(world, bomber).airborne());
    world.ecs.get::<&mut Turning>(world.unit_entity(bomber).unwrap()).unwrap().facing = point(1, 0);
    (bomber, world.unit_position(bomber).unwrap().xy())
}

#[test]
fn a_grounded_bomber_lifts_turns_and_lands_at_short_destinations() {
    for (dx, dy) in [(8, 0), (300, 0), (0, 300), (0, -300), (-300, 0), (360, 480), (720, 0)] {
        let mut world = world();
        let (bomber, start) = landed_bomber(&mut world);
        let goal = start + point(dx, dy);
        world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal }]);
        let first = flight(&world, bomber);
        assert!(first.altitude > Fp::ZERO);
        assert_eq!(world.unit_position(bomber).unwrap().xy(), start, "first it lifts in place");
        let mut peak = first.altitude;
        let mut farthest = 0;
        let arrived = (0..180).any(|_| {
            assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Move);
            world.advance_tick(&[]);
            let f = flight(&world, bomber);
            peak = peak.max(f.altitude);
            farthest = farthest.max(distance(&world, bomber, start));
            !f.airborne()
        });
        assert!(arrived, "failed to land at offset ({dx}, {dy})");
        assert!(peak > first.altitude && peak < first.elevation, "a gradual climb stays low");
        let direct_distance = (i64::from(dx).pow(2) + i64::from(dy).pow(2)).isqrt();
        assert!(farthest <= direct_distance + 2, "the bomber should travel directly to its spot");
        let landed = world.unit_position(bomber).unwrap();
        assert_eq!(landed.xy(), goal);
        assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Idle);
        assert_eq!(flight(&world, bomber).speed, Fp::ZERO);
        run(&mut world, 20);
        assert_eq!(world.unit_position(bomber), Some(landed));
    }
}

#[test]
fn nearby_queued_bomber_waypoints_are_visited_in_order() {
    let mut world = world();
    let (bomber, start) = landed_bomber(&mut world);
    let goals = [start + point(-80, 0), start + point(30, 70), start + point(50, -60)];
    let commands: Vec<_> = goals.iter().map(|&goal| SimCommand::FormationMove {
        units: vec![bomber], goal, attack: false, queued: true,
    }).collect();
    world.advance_tick(&commands);
    let mut visited = Vec::new();
    for _ in 0..400 {
        world.advance_tick(&[]);
        if !flight(&world, bomber).airborne() {
            let point = world.unit_position(bomber).unwrap().xy();
            if visited.last() != Some(&point) {
                visited.push(point);
            }
        }
    }
    assert_eq!(visited, goals);
    assert!(world.order_queues.is_empty());
    assert_eq!(world.flow_field.route_count(), 0);
}

#[test]
fn a_patrol_queued_during_a_short_bomber_move_starts_after_touchdown() {
    let mut world = world();
    let (bomber, start) = landed_bomber(&mut world);
    let goal = start + point(100, 0);
    world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal }]);
    world.advance_tick(&[SimCommand::Patrol { units: vec![bomber], points: vec![goal, goal + point(0, 1_000)], queued: true }]);
    let landed = (0..180).any(|_| {
        world.advance_tick(&[]);
        !flight(&world, bomber).airborne() && world.unit_position(bomber).unwrap().xy() == goal
    });
    assert!(landed, "the queued patrol waits for the active move");
    run(&mut world, 100);
    assert!(flight(&world, bomber).airborne(), "then the patrol starts");
    assert!(distance(&world, bomber, goal) > 100);
}

#[test]
fn a_new_bomber_move_replaces_the_reserved_short_landing() {
    for stop_first in [false, true] {
        let mut world = world();
        let (bomber, start) = landed_bomber(&mut world);
        let first = start + point(-200, 0);
        world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal: first }]);
        assert_eq!(flight(&world, bomber).spot, Some(first));
        run(&mut world, 6);
        assert!(flight(&world, bomber).airborne());
        if stop_first {
            world.advance_tick(&[SimCommand::Stop { units: vec![bomber] }]);
            assert_eq!(world.flow_field.route_count(), 0);
            assert_ne!(flight(&world, bomber).spot, Some(first));
        }
        let goal = world.unit_position(bomber).unwrap().xy() + point(0, -160);
        world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal }]);
        assert_eq!(flight(&world, bomber).spot, Some(goal));
        run(&mut world, 150);
        assert_eq!(world.unit_position(bomber).unwrap().xy(), goal);
        assert!(!flight(&world, bomber).airborne());
        assert_eq!(world.flow_field.route_count(), 0);
    }
}

#[test]
fn a_short_bomber_move_uses_open_ground_beside_a_blocked_destination() {
    let mut world = world();
    let (bomber, start) = landed_bomber(&mut world);
    let goal = start + point(0, 200);
    world.add_box_obstacle(RectFp::new(goal - point(24, 24), goal + point(24, 24)));
    world.prepare_map();
    world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal }]);
    run(&mut world, 180);
    let landed = world.unit_position(bomber).unwrap().xy();
    assert!(world.terrain.is_passable(landed));
    assert!(distance(&world, bomber, goal) < 70, "lands near the requested spot");
    assert_ne!(landed, start);
    assert!(!flight(&world, bomber).airborne());
}

#[test]
fn a_bomber_lands_at_the_end_of_a_move_despite_acquiring_a_target() {
    for enemy_at in [point(2_100, 900), point(4_100, 1_300)] {
        let mut world = world();
        let bomber = spawn(&mut world, "t3_strategic_bomber", Team::Blue, point(1_100, 1_100));
        let enemy = spawn(&mut world, "t1_medium_tank", Team::Red, enemy_at);
        let goal = point(4_100, 1_100);
        world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal }]);
        let entity = world.unit_entity(bomber).unwrap();
        let mut acquired = false;
        let did_land = (0..300).any(|_| {
            assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Move);
            acquired |= world.ecs.get::<&Combat>(entity).unwrap().target == Some(enemy);
            world.advance_tick(&[]);
            !flight(&world, bomber).airborne() && world.unit_position(bomber).unwrap().xy() == goal
        });
        assert!(acquired, "the bomber still acquires targets during a move");
        assert!(did_land, "the acquired target must not interrupt touchdown");
        // A nearby enemy may receive a fresh automatic Attack order on the touchdown tick.
        // A distant enemy cannot: the completed move must remain idle.
        let order = world.unit_order(bomber).unwrap();
        if enemy_at.x >= goal.x && order.kind == OrderKind::Attack {
            assert_eq!(world.ecs.get::<&Combat>(entity).unwrap().forced_target, Some(enemy));
        } else {
            assert_eq!(order.kind, OrderKind::Idle);
        }
        if enemy_at.x < goal.x {
            run(&mut world, 100);
            assert!(!flight(&world, bomber).airborne(), "it should not resume pursuing the distant target");
            assert_eq!(world.unit_position(bomber).unwrap().xy(), goal);
        }
    }
}

fn staging_center() -> Vec2Fp {
    point(2_030, 2_030)
}

fn set_fuel(world: &mut SimWorld, id: SimId, fuel: u32) {
    world.ecs.get::<&mut sim_core::sim::components::Flight>(world.unit_entity(id).unwrap()).unwrap().fuel = fuel;
}

#[test]
fn aircraft_burn_fuel_in_the_air_and_fly_low_and_slow_without_it() {
    let mut world = world();
    let scout = spawn(&mut world, "t1_air_scout", Team::Blue, point(500, 2_500));
    assert_eq!(flight(&world, scout).fuel, 5_000, "500 seconds of fuel");
    world.advance_tick(&[SimCommand::Move { units: vec![scout], goal: point(4_500, 2_500) }]);
    run(&mut world, 10);
    assert_eq!(flight(&world, scout).fuel, 4_989);
    set_fuel(&mut world, scout, 1);
    run(&mut world, 40);
    let at = world.unit_position(scout).unwrap();
    assert!(flight(&world, scout).out_of_fuel());
    assert_eq!(at.z, world.terrain.height_at(at.xy()) + scout_height(&world) / 2, "half its height");
    let db = sim_core::sim::blueprints::BlueprintDb::standard();
    let top = db.get(db.id("t1_air_scout")).speed;
    assert_eq!(flight(&world, scout).speed, top / 2, "half its speed");
    // Landed, the tank slowly fills again.
    world.advance_tick(&[SimCommand::Stop { units: vec![scout] }]);
    run(&mut world, 60);
    assert!(flight(&world, scout).fuel > 100, "it refuels on the ground: {}", flight(&world, scout).fuel);
}

#[test]
fn an_airfield_facility_refuels_and_repairs_aircraft_for_energy() {
    let mut world = world();
    let staging = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000, 1_000));
    set_fuel(&mut world, interceptor, 100);
    world.ecs.get::<&mut sim_core::sim::components::Health>(world.unit_entity(interceptor).unwrap()).unwrap().current = fp_int(95);
    world.advance_tick(&[SimCommand::Refit { units: vec![interceptor], staging }]);
    let docked = (0..300).any(|_| {
        world.advance_tick(&[]);
        flight(&world, interceptor).docked
    });
    assert!(docked, "it should land on the pad");
    let pad = world.unit_position(interceptor).unwrap().xy();
    assert!(distance(&world, interceptor, staging_center()) < 40, "on the facility, at {pad:?}");
    let energy = world.economies[0].energy;
    // 3,000 ticks of fuel at 250 a tick, and its missing health at 50 a tick, read from its data.
    let left = (0..20).find(|_| {
        world.advance_tick(&[]);
        flight(&world, interceptor).refit.is_none()
    });
    assert!(left.is_some_and(|ticks| ticks <= 13), "done in about 12 ticks: {left:?}");
    let full = world.blueprints.get(world.blueprints.id("t1_interceptor")).health;
    assert_eq!(world.unit_health(interceptor), Some(full));
    assert!(energy - world.economies[0].energy >= Res::from_num(12), "repairs cost energy");
    // With nothing to do, it lifts off the pad, flies clear of the facility, and lands beside it.
    run(&mut world, 80);
    let after = flight(&world, interceptor);
    assert!(!after.airborne(), "it lands");
    assert!(after.fuel >= after.max_fuel - 10, "full, less the hop: {}", after.fuel);
    let at = world.unit_position(interceptor).unwrap().xy();
    assert!(world.terrain.is_passable(at), "off the facility");
    assert!(distance(&world, interceptor, staging_center()) < 800, "and close by");
}

#[test]
fn a_facility_holds_four_aircraft_at_once_and_the_rest_wait_overhead() {
    let mut world = world();
    let staging = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    // All five arrive at once.
    let scouts: Vec<SimId> = (0..5).map(|index| spawn(&mut world, "t1_air_scout", Team::Blue, point(2_020 + index * 5, 2_030))).collect();
    for &scout in &scouts {
        set_fuel(&mut world, scout, 0);
    }
    world.advance_tick(&[SimCommand::Refit { units: scouts.clone(), staging }]);
    let mut most = 0;
    let mut all_served = [false; 5];
    for _ in 0..600 {
        world.advance_tick(&[]);
        let docked: Vec<bool> = scouts.iter().map(|&scout| flight(&world, scout).docked).collect();
        most = most.max(docked.iter().filter(|&&docked| docked).count());
        for (served, docked) in all_served.iter_mut().zip(&docked) {
            *served |= *docked;
        }
    }
    assert_eq!(most, 4, "four pads");
    assert!(all_served.iter().all(|&served| served), "the fifth gets its turn");
    assert!(scouts.iter().all(|&scout| flight(&world, scout).fuel == flight(&world, scout).max_fuel));
}

#[test]
fn patrolling_aircraft_stay_up_refuel_when_low_and_go_back_to_their_patrol() {
    let mut world = world();
    world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Patrol { units: vec![interceptor], points: vec![point(1_000, 1_000), point(4_000, 1_000)], queued: false }]);
    for _ in 0..300 {
        world.advance_tick(&[]);
        assert!(flight(&world, interceptor).airborne(), "a patrol never lands");
    }
    // Below a fifth of a tank, it goes to refuel.
    set_fuel(&mut world, interceptor, 500);
    let docked = (0..300).any(|_| {
        world.advance_tick(&[]);
        flight(&world, interceptor).docked
    });
    assert!(docked, "it should divert to the facility");
    run(&mut world, 60);
    let after = flight(&world, interceptor);
    assert!(after.refit.is_none() && after.airborne(), "refuelled, it is back in the air");
    assert_ne!(world.unit_order(interceptor).unwrap().kind, OrderKind::Idle, "on its patrol");
    assert!(after.fuel > after.max_fuel * 9 / 10);
}

#[test]
fn a_patrolling_fighter_bomber_goes_after_an_interceptor_its_gun_can_reach() {
    // Its bomb is its main weapon and cannot hit aircraft; its nose gun can. An interceptor
    // within the gun's reach, off to its side, is chased down as if it had been told to attack it,
    // and then it goes back to its patrol (the design owner, 2026-11-28).
    let mut world = world();
    let bomber = spawn(&mut world, "t2_fighter_bomber", Team::Blue, point(1_000, 1_500));
    world.advance_tick(&[SimCommand::Patrol { units: vec![bomber], points: vec![point(1_000, 1_500), point(4_000, 1_500)], queued: false }]);
    run(&mut world, 30);
    let here = world.unit_position(bomber).unwrap().xy();
    let side = Vec2Fp::new(here.x + fp_int(300), here.y + fp_int(300));
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Red, side);
    {
        let entity = world.unit_entity(interceptor).unwrap();
        world.ecs.get::<&mut sim_core::sim::components::Combat>(entity).unwrap().range = Fp::ZERO;
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
        health.max = fp_int(3_000);
        health.current = health.max;
    }
    world.advance_tick(&[SimCommand::Move { units: vec![interceptor], goal: Vec2Fp::new(side.x, fp_int(4_800)) }]);
    let mut north = fp_int(0);
    for _ in 0..600 {
        world.advance_tick(&[]);
        north = north.max(world.unit_position(bomber).unwrap().y);
        if world.unit_health(interceptor).is_none() {
            break;
        }
    }
    assert!(world.unit_health(interceptor).is_none(), "it shot the interceptor down");
    assert!(north > fp_int(2_500), "after chasing it north, as far as {north:?}");
    let mut back = false;
    for _ in 0..600 {
        world.advance_tick(&[]);
        back |= world.unit_position(bomber).unwrap().y < fp_int(1_700);
    }
    let entity = world.unit_entity(bomber).unwrap();
    assert!(world.ecs.get::<&sim_core::sim::components::Patrol>(entity).is_ok(), "still on patrol");
    assert!(back, "and back on its patrol line");
}

#[test]
fn gunships_hover_over_what_they_attack() {
    let mut world = world();
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 150, 125).unwrap();
    let gunship = spawn(&mut world, "t2_gunship", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![gunship], target: generator }]);
    let target = world.unit_position(generator).unwrap().xy();
    let mut hovered = false;
    for _ in 0..600 {
        world.advance_tick(&[]);
        if world.unit_health(generator).is_none() {
            break;
        }
        let near = distance(&world, gunship, target) < 440;
        hovered |= near && flight(&world, gunship).speed == Fp::ZERO;
    }
    assert!(hovered, "it should stop in the air within range");
    assert!(world.unit_health(generator).is_none(), "and shoot the generator to pieces");
    assert!(flight(&world, gunship).airborne());
}

/// Hovering over its work, a gunship drifts back and forth about where it stopped, never far, and
/// its turret keeps on the target: it lands every shot its reload allows (the design owner,
/// 2026-11-27).
#[test]
fn hovering_gunships_bob_and_keep_firing() {
    for key in ["t2_gunship", "t3_heavy_gunship"] {
        let mut world = world();
        let at = point(2_560, 2_560);
        let target = spawn(&mut world, "t1_engineer", Team::Red, at);
        let entity = world.unit_entity(target).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
        (health.max, health.current) = (fp_int(1_000_000), fp_int(1_000_000));
        drop(health);
        world.ecs.get::<&mut sim_core::sim::components::Combat>(entity).unwrap().enabled = false;
        let gunship = spawn(&mut world, key, Team::Blue, point(1_200, 2_560));
        world.advance_tick(&[SimCommand::Attack { units: vec![gunship], target }]);
        let weapon = world.blueprints.get(world.blueprints.id(key)).weapon.expect("a gunship has a gun");
        let stopped = (0..600).find(|_| {
            world.advance_tick(&[]);
            flight(&world, gunship).hovering_since != u32::MAX
        });
        assert!(stopped.is_some(), "{key} should come to hover over its target");
        run(&mut world, 60);
        let before = world.unit_health(target).unwrap();
        let start = world.unit_position(gunship).unwrap().xy();
        let (mut farthest, ticks) = (0, 300);
        for _ in 0..ticks {
            world.advance_tick(&[]);
            farthest = farthest.max(distance(&world, gunship, start));
        }
        assert!(farthest > 20 && farthest < 200, "{key} should drift a little about where it hovers, not {farthest}");
        let dealt = (before - world.unit_health(target).unwrap()).to_num::<f64>();
        let most = f64::from(ticks) / f64::from(weapon.reload_ticks) * weapon.damage.to_num::<f64>();
        assert!(dealt >= most * 0.95, "{key} should land every shot as it drifts: {dealt:.0} of {most:.0}");
    }
}

#[test]
fn flak_bursts_hit_every_enemy_aircraft_around_it() {
    let mut world = world();
    let flak = world.spawn_finished_structure(world.blueprints.id("t2_flak"), Team::Blue, 125, 125).unwrap();
    // Without its scatter, so that the burst is where it was aimed.
    let entity = world.unit_entity(flak).unwrap();
    world.ecs.get::<&mut sim_core::sim::components::Scatter>(entity).unwrap().0 = Fp::ZERO;
    // Three gunships hovering together over what they attack, beside the cannon: hovering, they
    // are where flak expects them.
    let target = spawn(&mut world, "t1_engineer", Team::Blue, point(2_700, 2_500));
    // Too sturdy to die while they hover over it, so that they stay where the flak expects them.
    let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(world.unit_entity(target).unwrap()).unwrap();
    (health.max, health.current) = (fp_int(1_000_000), fp_int(1_000_000));
    drop(health);
    let gunships: Vec<SimId> = (0..3).map(|index| spawn(&mut world, "t2_gunship", Team::Red, point(2_000 + index * 20, 2_000))).collect();
    world.advance_tick(&[SimCommand::Attack { units: gunships.clone(), target }]);
    // The cannon holds its fire until they hover over the target.
    world.ecs.get::<&mut sim_core::sim::components::Combat>(entity).unwrap().enabled = false;
    run(&mut world, 150);
    world.ecs.get::<&mut sim_core::sim::components::Combat>(entity).unwrap().enabled = true;
    let full = |world: &SimWorld, id: SimId| world.unit_health(id) == Some(world.blueprints.get(world.blueprints.id("t2_gunship")).health);
    let first = (0..600).find(|_| {
        world.advance_tick(&[]);
        gunships.iter().any(|&gunship| !full(&world, gunship))
    });
    assert!(first.is_some(), "the cannon should hit them");
    // Hovering, they spread out a little, so the burst takes those it reaches, more than one.
    let hit = gunships.iter().filter(|&&gunship| !full(&world, gunship)).count();
    assert!(hit >= 2, "one burst should hit more than one, not {hit}");
}

#[test]
fn an_air_factory_upgrades_to_t2_and_builds_gunships() {
    let mut world = world();
    let factory = world.spawn_finished_structure(world.blueprints.id("air_factory"), Team::Blue, 50, 50).unwrap();
    let (upgrade, gunship) = (world.blueprints.id("air_factory_t2"), world.blueprints.id("t2_gunship"));
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: upgrade, count: 1 }]);
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: gunship, count: 1 }]);
    let built = (0..2_000).any(|_| {
        world.advance_tick(&[]);
        world.units.iter().any(|unit| world.ecs.get::<&sim_core::sim::components::Blueprinted>(unit.1).is_ok_and(|bp| bp.0 == gunship))
    });
    assert!(built, "the upgraded factory should build a gunship");
}

#[test]
fn a_strategic_bomber_flattens_a_whole_cluster_with_one_bomb() {
    let mut world = world();
    let key = world.blueprints.id("power_generator");
    let generators: Vec<SimId> = [(150, 125), (152, 125), (150, 127)].iter().map(|&(x, y)| world.spawn_finished_structure(key, Team::Red, x, y).unwrap()).collect();
    let bomber = spawn(&mut world, "t3_strategic_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: generators[0] }]);
    let first = (0..600).find(|_| {
        world.advance_tick(&[]);
        generators.iter().any(|&id| world.unit_health(id).is_none())
    });
    assert!(first.is_some(), "the bomb should land");
    assert!(generators.iter().all(|&id| world.unit_health(id).is_none()), "and take all three");
}

#[test]
fn sam_launchers_and_air_superiority_fighters_down_heavy_aircraft() {
    let mut world = world();
    let sam = world.spawn_finished_structure(world.blueprints.id("t3_sam"), Team::Blue, 125, 125).unwrap();
    let fighter = spawn(&mut world, "t3_air_superiority", Team::Red, point(3_000, 2_500));
    world.advance_tick(&[SimCommand::Follow { units: vec![fighter], target: sam }]);
    run(&mut world, 200);
    assert!(world.unit_health(fighter).is_none(), "2,300 health, two volleys of 1,200");

    let mut world = self::world();
    let bomber = spawn(&mut world, "t1_bomber", Team::Red, point(2_500, 2_500));
    let fighter = spawn(&mut world, "t3_air_superiority", Team::Blue, point(2_200, 2_400));
    world.advance_tick(&[SimCommand::Follow { units: vec![bomber], target: fighter }]);
    run(&mut world, 40);
    assert!(world.unit_health(bomber).is_none(), "one shot of 500 against 215");
}

/// The Strategic Bomber has no anti-air (2026-11-26, the design owner's rule): a scout on its tail
/// is left alone while its bomb takes the generator.
#[test]
fn a_strategic_bomber_bombs_with_its_main_weapon_and_has_no_guns() {
    let mut world = world();
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 150, 125).unwrap();
    let bomber = spawn(&mut world, "t3_strategic_bomber", Team::Blue, point(1_000, 1_000));
    let scout = spawn(&mut world, "t1_air_scout", Team::Red, point(1_300, 1_000));
    world.advance_tick(&[SimCommand::Follow { units: vec![scout], target: bomber }]);
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: generator }]);
    run(&mut world, 600);
    assert!(world.unit_health(scout).is_some(), "it has no guns to down the scout on its tail");
    assert!(world.unit_health(generator).is_none(), "while its bomb takes the generator");
}

#[test]
fn a_unit_can_be_told_to_attack_what_only_its_extra_weapons_can_hit() {
    let mut world = world();
    let gunship = spawn(&mut world, "t3_heavy_gunship", Team::Blue, point(1_000, 1_000));
    let scout = spawn(&mut world, "t1_air_scout", Team::Red, point(1_500, 1_000));
    world.advance_tick(&[SimCommand::Follow { units: vec![scout], target: gunship }]);
    world.advance_tick(&[SimCommand::Attack { units: vec![gunship], target: scout }]);
    assert_eq!(world.unit_order(gunship).unwrap().kind, OrderKind::Attack, "its anti-air gun can hit the scout");
    run(&mut world, 200);
    assert!(world.unit_health(scout).is_none());
}

#[test]
fn a_fighter_bomber_carpets_the_ground_and_fights_aircraft() {
    let mut world = world();
    let key = world.blueprints.id("power_generator");
    let generators: Vec<SimId> = [(150, 125), (152, 125)].iter().map(|&(x, y)| world.spawn_finished_structure(key, Team::Red, x, y).unwrap()).collect();
    let fighter_bomber = spawn(&mut world, "t2_fighter_bomber", Team::Blue, point(1_000, 1_000));
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Red, point(1_200, 1_000));
    world.advance_tick(&[SimCommand::Follow { units: vec![interceptor], target: fighter_bomber }]);
    world.advance_tick(&[SimCommand::Attack { units: vec![fighter_bomber], target: generators[0] }]);
    run(&mut world, 700);
    assert!(world.unit_health(interceptor).is_none(), "150 a second against 295");
    assert!(generators.iter().all(|&id| world.unit_health(id).is_none()), "1,600 within 60 takes both");
}

/// A fighter-bomber after an aircraft flies as a fighter, on its tail within its gun's reach,
/// rather than out on bombing passes: its bomb is for the ground, and its gun reaches 600.
#[test]
fn a_fighter_bomber_fights_an_aircraft_from_its_tail() {
    use sim_core::sim::components::Health;
    let mut world = world();
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Blue, 150, 125).unwrap();
    let bomber = spawn(&mut world, "t1_bomber", Team::Red, point(4_000, 2_500));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: generator }]);
    run(&mut world, 60);
    let fighter_bomber = spawn(&mut world, "t2_fighter_bomber", Team::Blue, point(1_500, 2_500));
    world.advance_tick(&[SimCommand::Attack { units: vec![fighter_bomber], target: bomber }]);
    let full = Fp::from_num(30_000);
    let (mut dealt, mut ticks, mut farthest) = (0.0f64, 0u32, 0i64);
    for _ in 0..600 {
        for id in [generator, bomber] {
            world.ecs.get::<&mut Health>(world.unit_entity(id).unwrap()).unwrap().current = full;
        }
        world.advance_tick(&[]);
        let lost = (full - world.ecs.get::<&Health>(world.unit_entity(bomber).unwrap()).unwrap().current).to_num::<f64>();
        if lost > 0.0 || ticks > 0 {
            dealt += lost;
            ticks += 1;
            farthest = farthest.max(distance(&world, fighter_bomber, world.unit_position(bomber).unwrap().xy()));
        }
    }
    let per_second = dealt / (f64::from(ticks) / 10.0);
    // Its guns are fixed to its nose (2026-11-27), so it lands less than all: about 0.87.
    assert!(per_second > 0.8 * 174.0, "it lands most of its 174 a second: {per_second:.0}");
    assert!(farthest <= 600, "and keeps within its gun's reach once firing: {farthest}");
}

/// On an attack-move, a bomber keeps to the target it picks, pass after pass, as if told to
/// attack it, instead of bombing whatever is nearest after each pass, and moves on only once it
/// is destroyed. Moving targets, under fog, slip out of range and sight between passes.
#[test]
fn an_attack_moving_bomber_sticks_to_each_target_until_it_is_destroyed() {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: true, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    let enemies: Vec<SimId> =
        [(3_000, 2_500), (3_200, 2_600), (2_900, 2_700), (3_300, 2_400), (3_100, 2_900)].into_iter().map(|(x, y)| spawn(&mut world, "t2_heavy_tank", Team::Red, point(x, y))).collect();
    let bomber = spawn(&mut world, "t1_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::AttackMove { units: vec![bomber], goal: point(4_200, 3_400) }, SimCommand::Move { units: enemies, goal: point(2_000, 4_500) }]);
    let entity = world.units.iter().find(|unit| unit.0 == bomber).expect("the bomber is alive").1;
    let mut current: Option<SimId> = None;
    let mut targets = 0;
    for tick in 0..1_500 {
        world.advance_tick(&[]);
        let target = world.ecs.get::<&sim_core::sim::components::Combat>(entity).expect("bombers fight").target;
        if target != current {
            if let Some(old) = current {
                assert!(world.unit_health(old).is_none(), "tick {tick}: it left {old:?} for {target:?} with the first still alive");
            }
            if target.is_some() {
                targets += 1;
            }
            current = target;
        }
    }
    assert!(targets >= 2, "it moved on to another target once the first was destroyed: {targets}");
}

/// A fighter-bomber lets its bombs go far short of its target, from high and fast, beyond its
/// own sight, so under fog of war it bombs what its team has on radar. Bombing only what it
/// saw, it never let go, on an attack or an attack-move.
#[test]
fn a_fighter_bomber_bombs_under_fog_of_war_on_attack_and_attack_move() {
    for attack_move in [false, true] {
        let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: true, ..SimConfig::default() };
        let mut world = SimWorld::new(config, 1);
        let tanks: Vec<SimId> = (0..3).map(|index| spawn(&mut world, "t2_heavy_tank", Team::Red, point(3_000 + index * 40, 3_000))).collect();
        let fighter_bomber = spawn(&mut world, "t2_fighter_bomber", Team::Blue, point(1_000, 1_000));
        let order = if attack_move { SimCommand::AttackMove { units: vec![fighter_bomber], goal: point(3_500, 3_500) } } else { SimCommand::Attack { units: vec![fighter_bomber], target: tanks[0] } };
        world.advance_tick(&[order]);
        run(&mut world, 900);
        let alive = tanks.iter().filter(|&&tank| world.unit_health(tank).is_some()).count();
        assert!(alive < 3, "attack-move {attack_move}: it bombed nothing");
    }
}

/// In the air, aircraft do nothing to keep apart: two sent the same way from the same spot fly
/// as one, overlapping as their routes happen to make them (the design owner, 2026-11-27).
#[test]
fn aircraft_in_flight_fly_through_one_another() {
    let mut world = world();
    let first = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000, 1_000));
    let second = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_002, 1_000));
    // Two orders of their own, so that each flies for the goal itself.
    let goal = point(4_000, 3_000);
    world.advance_tick(&[SimCommand::Move { units: vec![first], goal }, SimCommand::Move { units: vec![second], goal }]);
    for _ in 0..200 {
        world.advance_tick(&[]);
        if distance(&world, first, goal) < 1_000 {
            // Coming down, each takes a spot of its own.
            break;
        }
        let (a, b) = (world.unit_position(first).unwrap().xy(), world.unit_position(second).unwrap().xy());
        assert!(a.distance_squared(&b) < fp_int(3) * fp_int(3), "they are not pushed apart: {a:?} and {b:?}");
    }
}

/// Every aircraft resting on the ground, and of those that are, whether any two overlap.
fn landed_overlaps(world: &SimWorld, ids: &[SimId]) -> (bool, Vec<(SimId, SimId)>) {
    let all_down = ids.iter().all(|&id| !flight(world, id).airborne() && flight(world, id).speed == Fp::ZERO);
    let mut overlaps = Vec::new();
    for (index, &a) in ids.iter().enumerate() {
        for &b in &ids[index + 1..] {
            let (at_a, at_b) = (world.unit_position(a).unwrap().xy(), world.unit_position(b).unwrap().xy());
            let radius = |id: SimId| *world.ecs.get::<&sim_core::sim::components::UnitStats>(world.unit_entity(id).unwrap()).unwrap();
            let radius = |id: SimId| radius(id).radius;
            let contact = radius(a) + radius(b);
            if at_a.distance_squared(&at_b) < sim_core::math::fp::wide_mul(contact, contact) {
                overlaps.push((a, b));
            }
        }
    }
    (all_down, overlaps)
}

/// A group ordered to a place lands in a grid there, each aircraft on its own spot, three
/// radii from the next, all within a few spots of the goal.
#[test]
fn aircraft_ordered_somewhere_together_land_in_a_grid() {
    let mut world = world();
    let group: Vec<SimId> = (0..9).map(|index| spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000 + index % 3 * 6, 1_000 + index / 3 * 6))).collect();
    let goal = point(3_000, 2_600);
    world.advance_tick(&[SimCommand::Move { units: group.clone(), goal }]);
    run(&mut world, 900);
    let (all_down, overlaps) = landed_overlaps(&world, &group);
    assert!(all_down, "they have all landed");
    assert!(overlaps.is_empty(), "none overlap: {overlaps:?}");
    let spacing = world.blueprints.get(world.blueprints.id("t1_interceptor")).radius.to_num::<i64>() * 3;
    for &id in &group {
        let at = world.unit_position(id).unwrap().xy();
        // Nine take a grid five wide, so the corners are two and a half spots out.
        assert!(distance(&world, id, goal) <= spacing * 3, "{id:?} landed at {at:?}, {} from the goal", distance(&world, id, goal));
        // Its nearest neighbor is one spot away: a grid, not a heap.
        let nearest = group.iter().filter(|&&other| other != id).map(|&other| distance(&world, other, at)).min().unwrap();
        assert!((nearest - spacing).abs() <= 2, "{id:?}'s nearest neighbor is {nearest} away, not {spacing}");
    }
}

/// Aircraft that come down at the same place on orders of their own, or with nothing to do,
/// still never land on one another.
#[test]
fn aircraft_never_overlap_on_the_ground() {
    let mut world = world();
    let kinds = ["t1_interceptor", "t1_bomber", "t2_gunship", "t2_fighter_bomber", "t3_strategic_bomber", "t3_heavy_gunship", "t1_air_scout", "t2_transport"];
    let goal = point(2_500, 2_500);
    let mut ids = Vec::new();
    let mut orders = Vec::new();
    for (index, kind) in kinds.iter().enumerate() {
        let id = spawn(&mut world, kind, Team::Blue, point(800 + index as i32 * 50, 900));
        orders.push(SimCommand::Move { units: vec![id], goal });
        ids.push(id);
    }
    // And three with no orders, made at one spot, which land where they come to a stop.
    for _ in 0..3 {
        ids.push(spawn(&mut world, "t1_bomber", Team::Blue, point(3_600, 3_600)));
    }
    world.advance_tick(&orders);
    run(&mut world, 1_500);
    let (all_down, overlaps) = landed_overlaps(&world, &ids);
    assert!(all_down, "they have all landed");
    assert!(overlaps.is_empty(), "none overlap: {overlaps:?}");
}

/// Aircraft exactly together part side by side, across the way they face, so that a group and
/// its mirror image through the map's center part in mirror image. They parted along x, the
/// lowest id furthest east on both sides (2026-11-25): with fighters repriced, five bombers of
/// a player in a Saddleback 3v3 took off from the one spot they had landed on and spread out in
/// opposite orders on the two sides, and 200 ticks later a bomber and the one at its image
/// looked for targets on different ticks and went for different ones.
#[test]
fn aircraft_exactly_together_part_in_mirror_image() {
    let mut world = world();
    let map = fp_int(world.terrain.map_units());
    let mirror = |at: Vec2Fp| Vec2Fp::new(map - at.x, map - at.y);
    let (start, goal) = (point(1_000, 1_500), point(2_200, 900));
    let blue: Vec<SimId> = (0..5).map(|_| spawn(&mut world, "t1_bomber", Team::Blue, start)).collect();
    let red: Vec<SimId> = (0..5).map(|_| spawn(&mut world, "t1_bomber", Team::Red, mirror(start))).collect();
    world.advance_tick(&[SimCommand::Move { units: blue.clone(), goal }, SimCommand::Move { units: red.clone(), goal: mirror(goal) }]);
    for tick in 0..60 {
        world.advance_tick(&[]);
        for (&blue, &red) in blue.iter().zip(&red) {
            let (at, image) = (world.unit_position(blue).unwrap().xy(), mirror(world.unit_position(red).unwrap().xy()));
            // A few raw bits, as rounding is not symmetric under negation.
            let apart = (at.x - image.x).to_bits().abs().max((at.y - image.y).to_bits().abs());
            assert!(apart <= 16, "tick {tick}: Blue's bomber {} is {apart} raw units from Red's {}'s image", blue.0, red.0);
        }
    }
    let (first, last) = (world.unit_position(blue[0]).unwrap().xy(), world.unit_position(blue[4]).unwrap().xy());
    assert!(first.distance_squared(&last) > fp_int(400), "they part: {first:?} and {last:?}");
}

/// A fighter chasing a slower aircraft eases off to its speed once in range behind it, and stays
/// on its tail, firing, until it is down, rather than flying past it and looping round.
#[test]
fn a_fighter_stays_on_a_slower_aircrafts_tail_until_it_is_down() {
    let mut world = world();
    // Tough enough for a long chase, so that flying past would show, and short enough to end
    // before the bomber reaches the end of its move and lands.
    let id = world.blueprints.id("t1_bomber");
    world.blueprints = std::sync::Arc::new(world.blueprints.with_unit(id, |unit| unit.health = fp_int(800)));
    let bomber = spawn(&mut world, "t1_bomber", Team::Red, point(500, 2_500));
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Blue, point(100, 2_500));
    world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal: point(5_000, 2_500) }]);
    world.advance_tick(&[SimCommand::Attack { units: vec![interceptor], target: bomber }]);
    let reach = world.blueprints.get(world.blueprints.id("t1_interceptor")).weapon.expect("interceptors have a gun").range.to_num::<i64>();
    let gap = |world: &SimWorld| (world.unit_position(bomber).unwrap().x - world.unit_position(interceptor).unwrap().x).to_num::<i64>();
    let down = (0..400).find(|&tick| {
        world.advance_tick(&[]);
        if world.unit_health(bomber).is_none() {
            return true;
        }
        let behind = gap(&world);
        assert!(behind > 0, "the fighter flew past the bomber at tick {tick}");
        assert!(tick < 30 || behind <= reach, "the fighter fell out of range at tick {tick}, {behind} behind");
        false
    });
    assert!(down.is_some(), "the bomber went down");
}

/// Each aircraft flies at its share of the T3 spy plane's height ([air.heights] in
/// data/balance_targets.toml), and the spy plane flies highest of all.
#[test]
fn aircraft_fly_at_their_shares_of_the_spy_planes_height() {
    let targets: toml::Table = include_str!("../../../data/balance_targets.toml").parse().expect("valid targets");
    let db = sim_core::sim::blueprints::BlueprintDb::standard();
    let height = |key: &str| db.get(db.id(key)).flight.unwrap_or_else(|| panic!("{key} flies")).elevation.to_num::<f64>();
    let top = height("t3_spy_plane");
    let shares = targets["air"]["heights"].as_table().expect("[air.heights]");
    assert!(shares.len() >= 10, "only {} heights", shares.len());
    for (key, share) in shares {
        let share = share.as_float().expect("a share");
        assert!((height(key) - top * share).abs() <= 1.0, "{key} flies at {}, not {share} of {top}", height(key));
    }
    for unit in db.iter().filter(|unit| unit.flight.is_some() && unit.key != "t3_spy_plane") {
        assert!(height(&unit.key) < top, "{} flies as high as the spy plane", unit.key);
    }
}

/// Aircraft go where they are ordered over a sea with no land anywhere, as on the balance
/// harness's open sea (2026-11-24): their orders took a land route, found none, and were dropped,
/// so they circled where they were.
#[test]
fn aircraft_obey_orders_over_open_sea() {
    let map_units = 5_120;
    let cells = (map_units / sim_core::sim::config::TERRAIN_CELL_UNITS) as usize;
    let heights = vec![(50 << sim_core::sim::terrain::HEIGHT_FRAC_BITS) as i16; (cells + 1) * (cells + 1)];
    let terrain = sim_core::sim::terrain::Terrain::from_heights(map_units, heights, &vec![true; cells * cells], fp_int(100));
    let config = SimConfig { map_units, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::with_terrain(config, 1, terrain);
    world.prepare_map();
    let gunship = spawn(&mut world, "t2_gunship", Team::Blue, point(1_000, 2_560));
    let fighter = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000, 2_660));
    world.advance_tick(&[SimCommand::AttackMove { units: vec![gunship, fighter], goal: point(4_000, 2_560) }]);
    run(&mut world, 600);
    for id in [gunship, fighter] {
        let x = world.unit_position(id).expect("still flying").x.to_num::<i32>();
        assert!(x > 3_000, "it should fly out over the sea, not stay at {x}");
    }
}

fn on_map(at: Vec2Fp) -> bool {
    [at.x, at.y].iter().all(|&value| value >= Fp::ZERO && value < fp_int(5_120))
}

/// Aircraft fly on past the map's edge after a pass and turn back of themselves (the design
/// owner, 2026-11-27, after bombers stayed stuck on the edge): bombing ground close to the east
/// edge, a Strategic Bomber goes out past it and keeps coming back over the ground, never far out.
#[test]
fn a_bomber_flies_on_past_the_map_edge_after_a_pass_and_comes_back() {
    for x in [4_700, 4_850, 5_000, 5_100] {
        let target = point(x, 2_560);
        let mut world = world();
        let bomber = spawn(&mut world, "t3_strategic_bomber", Team::Blue, point(2_000, 2_560));
        world.advance_tick(&[SimCommand::AttackGround { units: vec![bomber], point: target }]);
        let (mut off, mut longest, mut ever_off, mut farthest, mut passes, mut was_near) = (0u32, 0u32, false, 0i64, 0u32, false);
        for _ in 0..3_000 {
            world.advance_tick(&[]);
            let at = world.unit_position(bomber).unwrap().xy();
            off = if on_map(at) { 0 } else { off + 1 };
            (longest, ever_off) = (longest.max(off), ever_off || off > 0);
            farthest = farthest.max(i64::from(at.x.to_num::<i32>()) - 5_120);
            let near = distance(&world, bomber, target) < 300;
            passes += u32::from(near && !was_near);
            was_near = near;
        }
        assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Attack, "by {x} it keeps its order");
        assert!(passes >= 3, "by {x} it should keep making passes over the ground, made {passes}");
        assert!(longest < 200, "by {x} it should turn back from past the edge, was out for {longest} ticks");
        assert!(farthest < 2_500, "by {x} it should turn back short of the outer limit, went {farthest} units");
        if x >= 5_000 {
            assert!(ever_off, "by {x} its passes take it past the edge");
        }
    }
}

/// An aircraft past the map's edge with nothing to do comes back and lands just inside it.
#[test]
fn an_aircraft_left_past_the_map_edge_with_no_order_lands_just_inside_it() {
    let mut world = world();
    let bomber = spawn(&mut world, "t3_strategic_bomber", Team::Blue, point(2_000, 2_560));
    world.advance_tick(&[SimCommand::AttackGround { units: vec![bomber], point: point(5_100, 2_560) }]);
    let out = (0..1_000).find(|_| {
        world.advance_tick(&[]);
        !on_map(world.unit_position(bomber).unwrap().xy())
    });
    assert!(out.is_some(), "its pass takes it past the edge");
    world.advance_tick(&[SimCommand::Stop { units: vec![bomber] }]);
    run(&mut world, 1_000);
    let at = world.unit_position(bomber).unwrap().xy();
    assert!(on_map(at), "it comes back onto the map, at {at:?}");
    assert!(!flight(&world, bomber).airborne(), "and lands");
    assert!(at.x > fp_int(4_500), "just inside the edge it flew out over, at {at:?}");
}

/// No order sends a unit off the map: a place past the edge is taken as the nearest on it.
#[test]
fn an_order_past_the_map_edge_goes_to_the_nearest_point_on_it() {
    let mut world = world();
    let scout = spawn(&mut world, "t1_air_scout", Team::Blue, point(4_000, 2_560));
    let tank = spawn(&mut world, "t1_light_walker", Team::Blue, point(4_600, 1_000));
    world.advance_tick(&[SimCommand::Move { units: vec![scout, tank], goal: point(7_000, 2_560) }]);
    for _ in 0..1_500 {
        world.advance_tick(&[]);
        assert!(on_map(world.unit_position(tank).unwrap().xy()), "the tank stays on the map");
    }
    let at = world.unit_position(scout).unwrap().xy();
    assert!(on_map(at) && at.x > fp_int(4_400), "the scout lands within a glide of the east edge, at {at:?}");
}

/// New shots from `source` this tick, among the projectiles now in flight.
fn new_shots(world: &SimWorld, source: SimId, seen: &mut Vec<SimId>) -> usize {
    use sim_core::sim::components::Projectile;
    let now: Vec<SimId> = world.projectiles.iter().filter(|&&(_, entity)| world.ecs.get::<&Projectile>(entity).is_ok_and(|projectile| projectile.source == source)).map(|&(id, _)| id).collect();
    let fresh = now.iter().filter(|id| !seen.contains(id)).count();
    *seen = now;
    fresh
}

/// No aircraft fires any weapon on the ground, with no exceptions (the design owner,
/// 2026-11-27): each armed aircraft, landed beside what it can hit, takes off and climbs to its
/// height before its first shot, and every shot after leaves it at that height.
#[test]
fn no_aircraft_fires_on_the_ground() {
    let armed: Vec<String> = {
        let world = world();
        world.blueprints.iter().filter(|unit| unit.flight.is_some() && (unit.weapon.is_some() || !unit.extra_weapons.is_empty())).map(|unit| unit.key.clone()).collect()
    };
    assert!(armed.len() >= 8, "every armed aircraft: {armed:?}");
    for key in &armed {
        let mut world = world();
        let plane = spawn(&mut world, key, Team::Blue, point(2_500, 2_500));
        run(&mut world, 80);
        assert_eq!(flight(&world, plane).altitude, Fp::ZERO, "{key} lands with nothing to do");
        // Beside it, something of each kind it could hit: a tank, a ship, and an aircraft flying by.
        let landed = world.unit_position(plane).unwrap().xy();
        let tank = spawn(&mut world, "t1_medium_tank", Team::Red, landed + point(250, 0));
        let scout = spawn(&mut world, "t1_air_scout", Team::Red, landed + point(-200, 0));
        world.advance_tick(&[SimCommand::Move { units: vec![scout], goal: landed + point(-200, 2_000) }]);
        world.advance_tick(&[SimCommand::Move { units: vec![tank], goal: landed + point(250, 2_000) }]);
        let mut seen = Vec::new();
        let mut fired = 0;
        for _ in 0..300 {
            world.advance_tick(&[]);
            let Some(entity) = world.unit_entity(plane) else { break };
            let shots = new_shots(&world, plane, &mut seen);
            let flight = *world.ecs.get::<&sim_core::sim::components::Flight>(entity).unwrap();
            assert!(shots == 0 || flight.altitude >= flight.cruising_height(), "{key} fired {shots} at altitude {} of {}", flight.altitude, flight.cruising_height());
            fired += shots;
        }
        let _ = fired;
    }
}

/// An idle fighter, landed, takes off after an enemy aircraft that passes within its gun's reach,
/// as if told to attack it, keeps after it beyond that reach, and shoots it down (the design
/// owner, 2026-11-27). Each of the three fighters.
#[test]
fn idle_fighters_take_off_after_aircraft_that_pass_by() {
    for key in ["t1_interceptor", "t2_fighter_bomber", "t3_air_superiority"] {
        let mut world = world();
        let fighter = spawn(&mut world, key, Team::Blue, point(2_000, 1_000));
        run(&mut world, 80);
        assert_eq!(flight(&world, fighter).altitude, Fp::ZERO, "{key} lands with nothing to do");
        let landed = world.unit_position(fighter).unwrap().xy();
        // A bomber flying by, a little to one side, on its way across the map.
        let bomber = spawn(&mut world, "t1_bomber", Team::Red, landed + point(-1_400, 300));
        world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal: landed + point(2_800, 300) }]);
        let scrambled = (0..300).find(|_| {
            world.advance_tick(&[]);
            world.unit_order(fighter).unwrap().kind == OrderKind::Attack
        });
        assert!(scrambled.is_some(), "{key} goes after the bomber");
        let down = (0..900).find(|_| {
            world.advance_tick(&[]);
            world.unit_health(bomber).is_none()
        });
        assert!(down.is_some(), "{key} shoots the bomber down");
        // And with nothing more to do, it lands again.
        run(&mut world, 300);
        assert_eq!(world.unit_order(fighter).unwrap().kind, OrderKind::Idle, "{key} is idle again");
    }
}

/// A fighter gives up an aircraft it went after by itself once its team loses sight of it.
#[test]
fn a_fighter_gives_up_an_aircraft_its_team_cannot_see() {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: true, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    let fighter = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000, 1_000));
    run(&mut world, 80);
    let landed = world.unit_position(fighter).unwrap().xy();
    // A spy plane is far faster than an interceptor, and soon out of its sight.
    let spy = spawn(&mut world, "t3_spy_plane", Team::Red, landed + point(-300, 200));
    world.advance_tick(&[SimCommand::Move { units: vec![spy], goal: point(5_000, 5_000) }]);
    let scrambled = (0..100).any(|_| {
        world.advance_tick(&[]);
        world.unit_order(fighter).unwrap().kind == OrderKind::Attack
    });
    assert!(scrambled, "it goes after the spy plane");
    let gave_up = (0..400).any(|_| {
        world.advance_tick(&[]);
        world.unit_order(fighter).unwrap().kind == OrderKind::Idle
    });
    assert!(gave_up, "and gives up once it cannot see it");
}

/// Fighters' guns are fixed to their noses: every shot leaves at an aircraft within the gun's
/// arc of straight ahead, never to the side or behind (the design owner, 2026-11-27). Each
/// fighter chases a bomber with an interceptor on its own tail.
#[test]
fn fighters_fire_only_within_their_nose_arc() {
    use sim_core::sim::components::{Health, Turning};
    let generator_at = (40, 40);
    for (key, arc_degrees) in [("t1_interceptor", 30.0f64), ("t2_fighter_bomber", 35.0), ("t3_air_superiority", 40.0)] {
        let mut world = world();
        // Slow shots, so that each is seen in flight: right on a bomber's tail, nothing pushing
        // it about, a fighter's shots land the tick they are fired.
        let id = world.blueprints.id(key);
        world.blueprints = std::sync::Arc::new(world.blueprints.with_unit(id, |unit| {
            for weapon in unit.weapon.iter_mut().chain(unit.extra_weapons.iter_mut()).filter(|weapon| weapon.projectile_speed == fp_int(180)) {
                weapon.projectile_speed = fp_int(20);
            }
        }));
        let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Blue, generator_at.0, generator_at.1).unwrap();
        let bomber = spawn(&mut world, "t1_bomber", Team::Red, point(2_500, 2_500));
        let fighter = spawn(&mut world, key, Team::Blue, point(1_800, 2_300));
        let tail = spawn(&mut world, "t1_interceptor", Team::Red, point(1_500, 2_300));
        world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: generator }, SimCommand::Attack { units: vec![fighter], target: bomber }, SimCommand::Follow { units: vec![tail], target: fighter }]);
        let mut seen = Vec::new();
        let mut fired = 0;
        for _ in 0..600 {
            // All kept alive, so that the fight goes on.
            for id in [bomber, fighter, tail, generator] {
                world.ecs.get::<&mut Health>(world.unit_entity(id).unwrap()).unwrap().current = fp_int(30_000);
            }
            world.advance_tick(&[]);
            // A shot fired from close behind can land the tick it is fired, and is gone before
            // it is seen, so a hit on either enemy counts too: nothing else here hits them.
            let hit = [bomber, tail].iter().any(|&id| world.ecs.get::<&Health>(world.unit_entity(id).unwrap()).unwrap().current < fp_int(30_000));
            if new_shots(&world, fighter, &mut seen) == 0 && !hit {
                continue;
            }
            fired += 1;
            let facing = world.ecs.get::<&Turning>(world.unit_entity(fighter).unwrap()).unwrap().facing;
            let at = world.unit_position(fighter).unwrap();
            let off = |enemy: SimId| {
                let target = world.unit_position(enemy).unwrap();
                let (dx, dy) = ((target.x - at.x).to_num::<f64>(), (target.y - at.y).to_num::<f64>());
                let cos = (facing.x.to_num::<f64>() * dx + facing.y.to_num::<f64>() * dy) / (dx * dx + dy * dy).sqrt();
                cos.clamp(-1.0, 1.0).acos().to_degrees()
            };
            let nearest = off(bomber).min(off(tail));
            assert!(nearest <= arc_degrees + 1.0, "{key} fired {nearest:.0} degrees off its nose");
        }
        assert!(fired >= 3, "{key} fired {fired} shots");
    }
}

/// An automatically acquired ground target is a real attack order. A replacement move
/// must not resume that attack when it arrives, even with fog disabled.
#[test]
fn a_move_cancels_an_automatic_bomber_attack_past_arrival() {
    for key in ["t1_bomber", "t3_strategic_bomber", "t2_gunship"] {
        let mut world = world();
        let plane = spawn(&mut world, key, Team::Blue, point(1_000, 1_000));
        let target = spawn(&mut world, "t1_medium_tank", Team::Red, point(1_250, 1_000));
        let entity = world.unit_entity(plane).unwrap();
        let enemy = world.unit_entity(target).unwrap();
        world.ecs.get::<&mut sim_core::sim::components::Combat>(enemy).unwrap().range = Fp::ZERO;
        let acquired = (0..100).any(|_| {
            world.advance_tick(&[]);
            world.unit_order(plane).unwrap().kind == OrderKind::Attack
        });
        assert!(acquired, "{key} should receive a real attack order");
        assert_eq!(world.ecs.get::<&sim_core::sim::components::Combat>(entity).unwrap().forced_target, Some(target));

        let goal = point(4_500, 4_500);
        world.advance_tick(&[SimCommand::Move { units: vec![plane], goal }]);
        assert_eq!(world.unit_order(plane).unwrap().kind, OrderKind::Move);
        assert_eq!(world.ecs.get::<&sim_core::sim::components::Combat>(entity).unwrap().forced_target, None);
        let arrived = (0..1_500).any(|_| {
            world.advance_tick(&[]);
            world.unit_order(plane).unwrap().kind == OrderKind::Idle
        });
        assert!(arrived, "{key} should finish the retreat");
        for _ in 0..500 {
            world.advance_tick(&[]);
            assert_eq!(world.unit_order(plane).unwrap().kind, OrderKind::Idle, "{key} must not resume the cancelled attack");
            let combat = world.ecs.get::<&sim_core::sim::components::Combat>(entity).unwrap();
            assert_eq!(combat.forced_target, None);
            assert_eq!(combat.target, None);
        }
        assert!(world.unit_health(target).is_some(), "the original enemy still exists");
        assert!(distance(&world, plane, goal) < 250, "{key} stays near the ordered destination");
    }
}

/// Shift-move lets the current automatic attack finish; plain move replaces both the
/// attack and its queued destination. Exercise both paths through player commands.
#[test]
fn a_bomber_obeys_the_queue_when_an_automatic_attack_ends_or_is_replaced() {
    for replace in [false, true] {
        let mut world = world();
        let bomber = spawn(&mut world, "t1_bomber", Team::Blue, point(1_000, 1_000));
        let target = spawn(&mut world, "t1_medium_tank", Team::Red, point(1_250, 1_000));
        let enemy = world.unit_entity(target).unwrap();
        world.ecs.get::<&mut Combat>(enemy).unwrap().range = Fp::ZERO;
        world.ecs.get::<&mut sim_core::sim::components::Health>(enemy).unwrap().current = Fp::ONE;
        assert!((0..100).any(|_| {
            world.advance_tick(&[]);
            world.unit_order(bomber).unwrap().kind == OrderKind::Attack
        }));
        let queued = point(4_000, 1_000);
        world.advance_tick(&[SimCommand::QueueMove { units: vec![bomber], goal: queued, attack: false }]);
        assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Attack);
        let destination = if replace {
            let goal = point(1_000, 4_000);
            world.advance_tick(&[SimCommand::Move { units: vec![bomber], goal }]);
            assert!(world.order_queues.is_empty());
            goal
        } else {
            queued
        };
        run(&mut world, 1_500);
        assert_eq!(world.unit_position(bomber).unwrap().xy(), destination);
        assert!(!flight(&world, bomber).airborne());
        assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Idle);
        assert!(world.order_queues.is_empty());
        assert_eq!(world.unit_health(target).is_some(), replace);
    }
}

/// The three bomb-dropping aircraft turn back on a compact leg and still land repeated hits.
/// Use a durable, stationary target well away from map edges so neither a kill nor the outer
/// flight limit can make a long pass appear short.
#[test]
fn bombers_make_compact_repeated_damage_dealing_passes() {
    use sim_core::sim::components::Health;
    for (key, max_outbound) in [("t1_bomber", 750), ("t2_fighter_bomber", 1_250), ("t3_strategic_bomber", 1_800)] {
        let mut world = world();
        let target = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 128, 128).unwrap();
        let target_entity = world.unit_entity(target).unwrap();
        let center = world.unit_position(target).unwrap().xy();
        let bomber = spawn(&mut world, key, Team::Blue, point(500, 2_560));
        let full = fp_int(30_000);
        {
            let mut health = world.ecs.get::<&mut Health>(target_entity).unwrap();
            health.max = full;
            health.current = full;
        }
        world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target }]);
        let (mut hits, mut legs, mut peak) = (0, 0, 0);
        let mut was_breaking_off = false;
        for _ in 0..1_600 {
            world.ecs.get::<&mut Health>(target_entity).unwrap().current = full;
            world.advance_tick(&[]);
            if world.unit_health(target).unwrap() < full {
                hits += 1;
            }
            let breaking_off = flight(&world, bomber).breaking_off;
            if breaking_off || was_breaking_off {
                peak = peak.max(distance(&world, bomber, center));
            }
            if was_breaking_off && !breaking_off {
                legs += 1;
            }
            was_breaking_off = breaking_off;
        }
        assert!(hits >= 3, "{key} must hit on repeated runs, got {hits}");
        assert!(legs >= 3, "{key} must finish repeated outbound legs, got {legs}");
        assert!(peak <= max_outbound, "{key} outbound distance {peak} exceeds {max_outbound}");
        assert_eq!(world.unit_order(bomber).unwrap().kind, OrderKind::Attack);
    }
}

#[test]
fn bomber_weapon_reload_times_match_the_requested_cadence() {
    let db = sim_core::sim::blueprints::BlueprintDb::standard();
    for (key, ticks) in [("t1_bomber", 50), ("t2_fighter_bomber", 100), ("t2_torpedo_bomber", 100), ("t3_strategic_bomber", 80)] {
        assert_eq!(db.get(db.id(key)).weapon.expect("bomber has a weapon").reload_ticks, ticks, "{key}");
    }
}

/// Four targets in a straight line, spaced one flight tick beyond the weapon's reload
/// distance. Time from the first release to the last (three reload intervals), excluding
/// the approach to the first target and the last projectile's flight. Queue the real
/// attack orders rather than retargeting from the test after a shot.
#[test]
fn bombers_clear_a_line_of_targets_at_reload_cadence() {
    use sim_core::sim::components::Health;
    use sim_core::sim::config::TERRAIN_CELL_UNITS;
    use sim_core::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};

    const TARGETS: usize = 4;
    const MAP: i32 = 15_360;
    for key in ["t1_bomber", "t2_fighter_bomber", "t2_torpedo_bomber", "t3_strategic_bomber"] {
        let torpedo = key == "t2_torpedo_bomber";
        let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
        let mut world = if torpedo {
            let cells = (MAP / TERRAIN_CELL_UNITS) as usize;
            let heights = vec![(50 << HEIGHT_FRAC_BITS) as i16; (cells + 1) * (cells + 1)];
            let terrain = Terrain::from_heights(MAP, heights, &vec![true; cells * cells], fp_int(100));
            SimWorld::with_terrain(config, 1, terrain)
        } else {
            SimWorld::new(config, 1)
        };
        world.prepare_map();
        let blueprint = world.blueprints.get(world.blueprints.id(key));
        let speed = blueprint.speed.to_num::<i32>();
        let weapon = blueprint.weapon.expect("bomber has a weapon");
        let reload = weapon.reload_ticks;
        let shots_per_target = if torpedo { 5 } else { 1 };
        // Round up to whole terrain cells so structure centers stay evenly spaced.
        let spacing = (speed * (reload as i32 + 1) + TERRAIN_CELL_UNITS - 1) / TERRAIN_CELL_UNITS * TERRAIN_CELL_UNITS;
        assert!(spacing > speed * reload as i32);
        // A single torpedo salvo (all five shots), or a single bomb, destroys its target.
        let target_health = if torpedo { weapon.damage * 4 + Fp::ONE } else { Fp::ONE };
        let mut targets = Vec::new();
        for i in 0..TARGETS {
            let x = 4_000 + i as i32 * spacing;
            let target = if torpedo {
                let ship = spawn(&mut world, "t1_frigate", Team::Red, point(x, 2_560));
                let entity = world.unit_entity(ship).unwrap();
                world.ecs.get::<&mut Combat>(entity).unwrap().range = Fp::ZERO;
                world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(entity).unwrap().0.clear();
                ship
            } else {
                world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, u32::try_from(x / TERRAIN_CELL_UNITS).expect("positive target cell"), 128).unwrap()
            };
            {
                let mut health = world.ecs.get::<&mut Health>(world.unit_entity(target).unwrap()).unwrap();
                health.max = target_health;
                health.current = target_health;
            }
            targets.push(target);
        }
        let y = world.unit_position(targets[0]).unwrap().y;
        let bomber = spawn(&mut world, key, Team::Blue, Vec2Fp::new(fp_int(500), y));
        let entity = world.unit_entity(bomber).unwrap();
        world.ecs.get::<&mut Turning>(entity).unwrap().facing = Vec2Fp::new(Fp::ONE, Fp::ZERO);
        let mut orders = vec![SimCommand::Attack { units: vec![bomber], target: targets[0] }];
        orders.extend(targets[1..].iter().map(|&target| SimCommand::QueueAttack { units: vec![bomber], target }));
        let mut seen = Vec::new();
        let mut release_ticks = Vec::new();
        let mut shot_count = 0;
        let mut last_shot = None;
        // A bounded run also catches a bomber that circles or never acquires a target.
        for tick in 0..(400 + TARGETS as u32 * reload) {
            world.advance_tick(if tick == 0 { &orders } else { &[] });
            let fresh = new_shots(&world, bomber, &mut seen);
            if fresh > 0 {
                if last_shot.is_none_or(|last| tick - last > 10) {
                    release_ticks.push(tick);
                }
                last_shot = Some(tick);
                shot_count += fresh;
            }
            if targets.iter().all(|&id| world.unit_health(id).is_none()) {
                break;
            }
        }
        assert!(targets.iter().all(|&id| world.unit_health(id).is_none()), "{key} must destroy every queued target: releases {release_ticks:?}");
        assert_eq!(shot_count, TARGETS * shots_per_target, "{key} must use exactly one bomb or full salvo per target");
        assert_eq!(release_ticks.len(), TARGETS, "{key} must make one release per target: {release_ticks:?}");
        let elapsed = release_ticks[TARGETS - 1] - release_ticks[0];
        let ideal = (TARGETS as u32 - 1) * reload;
        let budget = (ideal * 105).div_ceil(100);
        assert!(elapsed >= ideal && elapsed <= budget, "{key}: {elapsed} ticks, expected {ideal}..={budget}; releases {release_ticks:?}");
    }
}

/// Run with `cargo test --test air_test report_strategic_bomber_passes -- --ignored --nocapture`.
/// Fixed geometry and player attack orders; re-run this probe on both revisions for a balance review.
#[test]
#[ignore = "prints comparative playtest measurements"]
fn report_strategic_bomber_passes() {
    use sim_core::sim::components::Health;
    const BOMBER: &str = "t3_strategic_bomber";
    const FLAK: &str = "t2_mobile_flak";
    const MINUTE: u32 = 600;

    let mut world = world();
    world.prepare_map();
    let generator = world.blueprints.id("power_generator");
    let target = world.spawn_finished_structure(generator, Team::Red, 128, 128).unwrap();
    let entity = world.unit_entity(target).unwrap();
    let full = fp_int(30_000);
    world.ecs.get::<&mut Health>(entity).unwrap().max = full;
    let bomber = spawn(&mut world, BOMBER, Team::Blue, point(500, 2_560));
    let mut release_ticks = Vec::new();
    let mut seen = Vec::new();
    let mut dropped = false;
    let mut dry = 0;
    let mut passes = 0;
    for tick in 0..MINUTE {
        world.ecs.get::<&mut Health>(entity).unwrap().current = full;
        let outbound = flight(&world, bomber).breaking_off;
        let orders = [SimCommand::Attack { units: vec![bomber], target }];
        world.advance_tick(if tick == 0 { &orders } else { &[] });
        if new_shots(&world, bomber, &mut seen) > 0 {
            release_ticks.push(tick);
            dropped = true;
        }
        if !outbound && flight(&world, bomber).breaking_off {
            passes += 1;
            dry += u32::from(!dropped);
            dropped = false;
        }
    }
    let intervals: Vec<_> = release_ticks.windows(2).map(|pair| pair[1] - pair[0]).collect();
    println!("durable target: release ticks {release_ticks:?}, intervals {intervals:?}, dry passes {dry}/{passes}");

    for guarded in [false, true] {
        let mut arena = self::world();
        arena.prepare_map();
        let bomber_mass = arena.blueprints.get(arena.blueprints.id(BOMBER)).mass.to_num::<i32>();
        let flak_mass = arena.blueprints.get(arena.blueprints.id(FLAK)).mass.to_num::<i32>();
        let guards = if guarded { (bomber_mass + flak_mass / 2) / flak_mass } else { 0 };
        for i in 0..guards {
            spawn(&mut arena, FLAK, Team::Red, point(2_000 + i * 50, 2_700));
        }
        let plane = spawn(&mut arena, BOMBER, Team::Blue, point(500, 2_560));
        let targets: Vec<_> = (0..8).map(|i| {
            arena.spawn_finished_structure(generator, Team::Red, 75 + i * 19, 128).unwrap()
        }).collect();
        let mut orders = vec![SimCommand::Attack { units: vec![plane], target: targets[0] }];
        orders.extend(targets[1..].iter().map(|&target| SimCommand::QueueAttack { units: vec![plane], target }));
        arena.advance_tick(&orders);
        run(&mut arena, MINUTE - 1);
        let destroyed = targets.iter().filter(|&&id| arena.unit_health(id).is_none()).count();
        println!("flak {guards} ({} mass vs {bomber_mass}), generators destroyed {destroyed}/8, bomber lost {}",
            guards * flak_mass, arena.unit_health(plane).is_none());
    }
}

/// The y extent of some units, in world units.
fn y_span(world: &SimWorld, ids: &[SimId]) -> i32 {
    let ys: Vec<i32> = ids.iter().filter_map(|&id| world.unit_position(id)).map(|at| at.y.to_num::<i32>()).collect();
    ys.iter().max().unwrap() - ys.iter().min().unwrap()
}

#[test]
fn a_spread_attack_fans_aircraft_out_on_the_way_in_and_brings_them_over_the_target() {
    let play = || {
        let mut world = world();
        let ids: Vec<SimId> = (0..36).map(|index| spawn(&mut world, "t1_interceptor", Team::Blue, point(600 - (index / 6) * 40, 2_460 + (index % 6) * 40))).collect();
        let goal = point(4_200, 2_560);
        world.advance_tick(&[SimCommand::SpreadAttack { units: ids.clone(), goal, queued: false }]);
        let start = y_span(&world, &ids);
        let mut widest = start;
        let mut checksums = Vec::new();
        for _ in 0..600 {
            world.advance_tick(&[]);
            widest = widest.max(y_span(&world, &ids));
            checksums.push(world.compute_checksum());
        }
        let near = ids.iter().filter(|&&id| distance(&world, id, goal) < 900).count();
        (start, widest, near, checksums)
    };
    let (start, widest, near, checksums) = play();
    assert!(widest > start * 4, "the block of {start} across fans out on the way: {widest}");
    assert!(near > 30, "and they all come over the target: {near} of 36");
    assert_eq!(checksums, play().3, "deterministic");
}

#[test]
fn a_spread_attack_widens_a_column_of_tanks_into_a_front_that_reaches_the_target() {
    let mut world = world();
    let ids: Vec<SimId> = (0..16).map(|index| spawn(&mut world, "t1_medium_tank", Team::Blue, point(600 - (index / 4) * 40, 2_500 + (index % 4) * 40))).collect();
    let goal = point(3_600, 2_560);
    world.advance_tick(&[SimCommand::SpreadAttack { units: ids.clone(), goal, queued: false }]);
    let start = y_span(&world, &ids);
    let mut widest = start;
    for _ in 0..1_500 {
        world.advance_tick(&[]);
        widest = widest.max(y_span(&world, &ids));
    }
    assert!(widest > start * 3, "the column of {start} across widens into a front: {widest}");
    let near = ids.iter().filter(|&&id| distance(&world, id, goal) < 500).count();
    assert_eq!(near, ids.len(), "and every tank gets there");
}

/// Four interceptors and four bombers resting in a block, the interceptors the faster.
fn mixed_flight(world: &mut SimWorld) -> Vec<SimId> {
    let mut units = Vec::new();
    for index in 0..8 {
        let key = if index % 2 == 0 { "t1_interceptor" } else { "t1_bomber" };
        units.push(spawn(world, key, Team::Blue, point(800 + (index / 4) * 60, 1_800 + (index % 4) * 60)));
    }
    units
}

/// The widest any plane is from the flight's middle while it is on its way, after it has
/// lifted off and formed up, and the tick everyone has landed.
fn fly(world: &mut SimWorld, units: &[SimId], command: SimCommand) -> (i64, u32) {
    world.advance_tick(&[command]);
    let mut widest = 0;
    for tick in 0..1_500 {
        world.advance_tick(&[]);
        let points: Vec<Vec2Fp> = units.iter().map(|&unit| world.unit_position(unit).unwrap().xy()).collect();
        let count = points.len() as i64;
        let middle = (points.iter().map(|p| i64::from(p.x.to_num::<i32>())).sum::<i64>() / count, points.iter().map(|p| i64::from(p.y.to_num::<i32>())).sum::<i64>() / count);
        let airborne = units.iter().all(|&unit| flight(world, unit).airborne());
        if tick > 60 && airborne && units.iter().all(|&unit| flight(world, unit).spot.is_none()) {
            let far = points.iter().map(|p| ((i64::from(p.x.to_num::<i32>()) - middle.0).pow(2) + (i64::from(p.y.to_num::<i32>()) - middle.1).pow(2)).isqrt()).max().unwrap();
            widest = widest.max(far);
        }
        if units.iter().all(|&unit| world.unit_order(unit).unwrap().kind == OrderKind::Idle && !flight(world, unit).airborne()) {
            return (widest, tick);
        }
    }
    panic!("the flight never landed");
}

#[test]
fn a_formation_move_keeps_a_flight_together_at_the_slowest_pace_and_lands_it_in_its_grid() {
    let goal = point(4_000, 2_600);
    let mut plain = world();
    let units = mixed_flight(&mut plain);
    let (plain_spread, plain_ticks) = fly(&mut plain, &units, SimCommand::Move { units: units.clone(), goal });

    let mut world = world();
    let units = mixed_flight(&mut world);
    let (formation_spread, formation_ticks) = fly(&mut world, &units, SimCommand::FormationMove { units: units.clone(), goal, attack: false, queued: false });
    eprintln!("plain {plain_spread} in {plain_ticks}, formation {formation_spread} in {formation_ticks}");

    // Interceptors at 26 a tick leave bombers at 20 behind on a plain move.
    assert!(plain_spread > 300, "a plain move spread only {plain_spread}");
    assert!(formation_spread < 150, "the flight spread out to {formation_spread}");
    assert!(formation_ticks < plain_ticks * 3 / 2, "{formation_ticks} ticks against {plain_ticks}");
    assert!(world.formations.is_empty(), "a finished formation is forgotten");
    assert_eq!(world.flow_field.route_count(), 0);
    // It lands where a plain move would have, each plane on its own spot of the grid.
    let mut landed: Vec<Vec2Fp> = units.iter().map(|&unit| world.unit_position(unit).unwrap().xy()).collect();
    let mut expected: Vec<Vec2Fp> = units.iter().map(|&unit| plain.unit_position(unit).unwrap().xy()).collect();
    landed.sort_unstable_by_key(|p| (p.x, p.y));
    expected.sort_unstable_by_key(|p| (p.x, p.y));
    assert_eq!(landed, expected);
}

#[test]
fn a_formation_move_of_aircraft_and_tanks_gives_each_its_own_formation() {
    let mut world = world();
    let mut units = mixed_flight(&mut world);
    for index in 0..4 {
        units.push(spawn(&mut world, "t1_light_walker", Team::Blue, point(700, 1_800 + index * 60)));
    }
    world.advance_tick(&[SimCommand::FormationMove { units: units.clone(), goal: point(2_500, 2_000), attack: false, queued: false }]);
    assert_eq!(world.formations.len(), 2);
    assert_eq!(world.formations.values().filter(|travel| travel.aloft).count(), 1);
    assert_eq!(world.formations.values().find(|travel| travel.aloft).unwrap().members.len(), 8);
}

#[test]
fn mirror_image_flights_in_formation_stay_mirror_images() {
    let mut world = world();
    let max = 5_120;
    let mirror = |p: Vec2Fp| Vec2Fp::new(fp_int(max) - p.x, fp_int(max) - p.y);
    let mut pairs = Vec::new();
    for index in 0..8 {
        let key = if index % 2 == 0 { "t1_interceptor" } else { "t2_gunship" };
        let at = point(900 + (index / 4) * 70, 1_700 + (index % 4) * 55);
        let blue = spawn(&mut world, key, Team::Blue, at);
        let red = spawn(&mut world, key, Team::Red, mirror(at));
        pairs.push((blue, red));
    }
    let goal = point(2_300, 2_100);
    let (blues, reds): (Vec<SimId>, Vec<SimId>) = pairs.iter().copied().unzip();
    world.advance_tick(&[
        SimCommand::FormationMove { units: blues, goal, attack: false, queued: false },
        SimCommand::FormationMove { units: reds, goal: mirror(goal), attack: false, queued: false },
    ]);
    assert_eq!(world.formations.values().filter(|travel| travel.aloft).count(), 2);
    for tick in 0..400 {
        world.advance_tick(&[]);
        for &(blue, red) in &pairs {
            let (b, r) = (world.unit_position(blue).unwrap(), world.unit_position(red).unwrap());
            assert_eq!(mirror(b.xy()), r.xy(), "{blue:?} and {red:?} part on tick {tick}");
            assert_eq!(b.z, r.z, "heights part on tick {tick}");
        }
    }
}

#[test]
fn refuel_and_repair_sends_aircraft_to_the_nearest_airfield_of_their_team() {
    let mut world = world();
    let near = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    let far = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 230, 230).unwrap();
    let enemy = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Red, 110, 110).unwrap();
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Blue, point(2_400, 2_400));
    let other = spawn(&mut world, "t1_interceptor", Team::Blue, point(4_400, 4_400));
    world.advance_tick(&[SimCommand::Dock { units: vec![interceptor, other], staging: None, queued: false }]);
    assert_eq!(flight(&world, interceptor).refit, Some(near), "never the enemy's {enemy:?}, though it is nearer");
    assert_eq!(flight(&world, other).refit, Some(far));
    // Named, it is that one, and the enemy's is refused.
    world.advance_tick(&[SimCommand::Dock { units: vec![interceptor], staging: Some(far), queued: false }]);
    assert_eq!(flight(&world, interceptor).refit, Some(far));
    world.advance_tick(&[SimCommand::Dock { units: vec![other], staging: Some(enemy), queued: false }]);
    assert_eq!(flight(&world, other).refit, Some(far), "an order it cannot carry out changes nothing");
    let docked = (0..400).any(|_| {
        world.advance_tick(&[]);
        flight(&world, other).docked
    });
    assert!(docked);
}

#[test]
fn a_queued_refuel_waits_for_the_orders_before_it_and_the_next_order_waits_for_it() {
    let mut world = world();
    let staging = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    let interceptor = spawn(&mut world, "t1_interceptor", Team::Blue, point(1_000, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Health>(world.unit_entity(interceptor).unwrap()).unwrap().current = fp_int(40);
    world.advance_tick(&[SimCommand::Move { units: vec![interceptor], goal: point(4_000, 1_000) }]);
    world.advance_tick(&[SimCommand::Dock { units: vec![interceptor], staging: None, queued: true }]);
    world.advance_tick(&[SimCommand::QueueMove { units: vec![interceptor], goal: point(1_000, 4_000), attack: false }]);
    assert_eq!(flight(&world, interceptor).refit, None, "not until its move is done");
    // It flies its move first, then to the airfield, then on to its last move.
    let mut set_out = None;
    for tick in 0..1_500 {
        world.advance_tick(&[]);
        if flight(&world, interceptor).refit == Some(staging) {
            set_out = Some(tick);
            assert!(distance(&world, interceptor, point(4_000, 1_000)) < 600, "it sets out from the end of its move");
            break;
        }
    }
    let set_out = set_out.expect("it sets out to refuel");
    assert!(set_out > 20, "after its move: tick {set_out}");
    let mut done = false;
    for _ in 0..800 {
        world.advance_tick(&[]);
        if flight(&world, interceptor).refit.is_none() {
            done = true;
            break;
        }
        assert_eq!(world.unit_order(interceptor).unwrap().kind, OrderKind::Idle, "its last move waits while it refuels");
    }
    assert!(done, "it is refuelled and repaired");
    assert_eq!(world.unit_health(interceptor), Some(world.blueprints.get(world.blueprints.id("t1_interceptor")).health));
    run(&mut world, 1_000);
    assert!(distance(&world, interceptor, point(1_000, 4_000)) < 300, "then it flies its last move");
}

#[test]
fn aircraft_waiting_for_a_pad_land_in_the_order_they_came() {
    let mut world = world();
    let staging = world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    // The farthest has the lowest id: id order is not the order they come in.
    let late: Vec<SimId> = [3_400, 3_000, 2_600].iter().map(|&x| spawn(&mut world, "t1_air_scout", Team::Blue, point(x, 2_030))).collect();
    // Four already over the airfield take the pads first.
    let first: Vec<SimId> = (0..4).map(|index| spawn(&mut world, "t1_air_scout", Team::Blue, point(2_020 + index * 5, 2_030))).collect();
    for &scout in late.iter().chain(&first) {
        set_fuel(&mut world, scout, 0);
        world.ecs.get::<&mut sim_core::sim::components::Health>(world.unit_entity(scout).unwrap()).unwrap().current = fp_int(1);
    }
    for &scout in &first {
        // Long on the pad, so that the late ones have to wait: 400 ticks of filling up.
        let mut flight = world.ecs.get::<&mut sim_core::sim::components::Flight>(world.unit_entity(scout).unwrap()).unwrap();
        flight.max_fuel = 100_000;
    }
    world.advance_tick(&[SimCommand::Dock { units: late.iter().chain(&first).copied().collect(), staging: None, queued: false }]);
    let mut landed: Vec<(u32, SimId)> = Vec::new();
    let mut waited = false;
    for tick in 0..2_000 {
        world.advance_tick(&[]);
        let docked = first.iter().chain(&late).filter(|&&scout| flight(&world, scout).docked).count();
        assert!(docked <= 4, "four pads");
        let view = world.snapshot_for(Some(Team::Blue));
        waited |= view.refits.iter().any(|refit| refit.place == 3);
        for &scout in &late {
            if flight(&world, scout).docked && landed.iter().all(|seen| seen.1 != scout) {
                landed.push((tick, scout));
            }
        }
        if landed.len() == 3 {
            break;
        }
    }
    assert!(waited, "all three waited in line");
    let order: Vec<SimId> = landed.iter().map(|seen| seen.1).collect();
    assert_eq!(order, vec![late[2], late[1], late[0]], "first come, first landed: {landed:?}");
    assert!(landed.windows(2).all(|pair| pair[0].0 < pair[1].0), "one at a time, in turn");
    let _ = staging;
}

#[test]
fn a_bigger_aircraft_first_in_line_waits_for_room_and_those_behind_wait_for_it() {
    let mut world = world();
    world.spawn_finished_structure(world.blueprints.id("airfield"), Team::Blue, 100, 100).unwrap();
    // Three T1 aircraft on three of the four pads, a T2 gunship first in line, and a T1 behind.
    let small: Vec<SimId> = (0..3).map(|index| spawn(&mut world, "t1_air_scout", Team::Blue, point(2_020 + index * 5, 2_030))).collect();
    let gunship = spawn(&mut world, "t2_gunship", Team::Blue, point(2_500, 2_030));
    let behind = spawn(&mut world, "t1_air_scout", Team::Blue, point(3_300, 2_030));
    for &unit in small.iter().chain([&gunship, &behind]) {
        set_fuel(&mut world, unit, 0);
        world.ecs.get::<&mut sim_core::sim::components::Health>(world.unit_entity(unit).unwrap()).unwrap().current = fp_int(1);
    }
    world.advance_tick(&[SimCommand::Dock { units: small.clone(), staging: None, queued: false }]);
    run(&mut world, 5);
    world.advance_tick(&[SimCommand::Dock { units: vec![gunship, behind], staging: None, queued: false }]);
    let mut gunship_landed = None;
    for tick in 0..3_000 {
        world.advance_tick(&[]);
        if flight(&world, gunship).docked && gunship_landed.is_none() {
            gunship_landed = Some(tick);
        }
        if flight(&world, behind).docked {
            assert!(gunship_landed.is_some(), "the one behind never lands ahead of the gunship, though a pad was free (tick {tick})");
            return;
        }
    }
    panic!("both should land in time: gunship {gunship_landed:?}");
}
