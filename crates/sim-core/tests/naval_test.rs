//! Ships (GAME_SPECIFICATION.md §10): they sail deep water only, with routes of their own, and
//! are built by naval factories on the water.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Blueprinted, LeavingFactory, MoveClass, OrderKind, SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};
use sim_core::sim::world::SimWorld;

const MAP: i32 = 5_120;
const CELLS: usize = 256;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

/// Land 20 above the water, with a lake from x 1,400 to 3,800 across the whole map, and an
/// island in its middle, from y 2,000 to 3,000 and x 2,400 to 2,800.
fn lake_world() -> SimWorld {
    lake_world_with_fog(false)
}

fn lake_world_with_fog(fog_of_war: bool) -> SimWorld {
    let samples = CELLS + 1;
    let height = |x: usize, y: usize| {
        let (wx, wy) = (x as i32 * 20, y as i32 * 20);
        let lake = (1_400..=3_800).contains(&wx);
        let island = (2_400..=2_800).contains(&wx) && (2_000..=3_000).contains(&wy);
        if lake && !island { -40 } else { 20 }
    };
    let heights: Vec<i16> = (0..samples * samples).map(|index| (height(index % samples, index / samples) << HEIGHT_FRAC_BITS) as i16).collect();
    // Land units cannot go where any corner is under the water.
    let blocked: Vec<bool> = (0..CELLS * CELLS)
        .map(|cell| {
            let (x, y) = (cell % CELLS, cell / CELLS);
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().any(|&(cx, cy)| height(cx, cy) < 0)
        })
        .collect();
    let terrain = Terrain::from_heights(MAP, heights, &blocked, Fp::ZERO);
    let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war, ..SimConfig::default() };
    let mut world = SimWorld::with_terrain(config, 1, terrain);
    world.prepare_map();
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

fn distance(world: &SimWorld, id: SimId, to: Vec2Fp) -> i64 {
    let at = world.unit_position(id).unwrap().xy();
    let (dx, dy) = (i64::from((at.x - to.x).to_num::<i32>()), i64::from((at.y - to.y).to_num::<i32>()));
    (dx * dx + dy * dy).isqrt()
}

/// Whether a ship is on navigable water, by the sim's own rule for the cell a unit is in
/// (`Terrain::unit_cell_of`): a ship that comes to rest a few raw bits over a cell's edge, as a
/// frigate stopped at a shore did at 12.1 a tick (2026-11-28), is in the cell on the map
/// center's side of it.
fn on_water(world: &SimWorld, id: SimId) -> bool {
    let at = world.unit_position(id).unwrap().xy();
    world.terrain.passable_for(MoveClass::Naval, at)
}

#[test]
fn a_ship_sails_around_an_island_and_never_leaves_the_water() {
    let mut world = lake_world();
    let ship = spawn(&mut world, "t1_frigate", Team::Blue, point(2_000, 2_500));
    let goal = point(3_200, 2_500);
    world.advance_tick(&[SimCommand::Move { units: vec![ship], goal }]);
    let arrived = (0..1_000).find(|_| {
        world.advance_tick(&[]);
        assert!(on_water(&world, ship), "the ship left the water");
        world.unit_order(ship).unwrap().kind == OrderKind::Idle
    });
    assert!(arrived.is_some(), "it should get round the island");
    assert!(distance(&world, ship, goal) < 150);
    let at = world.unit_position(ship).unwrap();
    assert_eq!(at.z, fp_int(14), "it floats on the water");
}

#[test]
fn a_ship_sent_onto_land_stops_at_the_shore() {
    let mut world = lake_world();
    let ship = spawn(&mut world, "t1_frigate", Team::Blue, point(2_000, 1_000));
    world.advance_tick(&[SimCommand::Move { units: vec![ship], goal: point(500, 1_000) }]);
    for _ in 0..400 {
        world.advance_tick(&[]);
        assert!(on_water(&world, ship));
    }
    assert!(distance(&world, ship, point(1_450, 1_000)) < 200, "it waits at the near shore");
}

#[test]
fn ships_and_land_units_ordered_together_each_take_their_own_way() {
    let mut world = lake_world();
    let ship = spawn(&mut world, "t1_frigate", Team::Blue, point(1_600, 1_000));
    let tank = spawn(&mut world, "t2_heavy_tank", Team::Blue, point(1_200, 1_000));
    world.advance_tick(&[SimCommand::Move { units: vec![ship, tank], goal: point(1_600, 4_000) }]);
    let (ship_route, tank_route) = (world.unit_order(ship).unwrap().route, world.unit_order(tank).unwrap().route);
    assert_ne!(ship_route, tank_route, "a route each");
    for _ in 0..600 {
        world.advance_tick(&[]);
        assert!(on_water(&world, ship));
        let at = world.unit_position(tank).unwrap().xy();
        assert!(world.terrain.is_passable(at), "the tank stays on land");
    }
    assert!(distance(&world, ship, point(1_600, 4_000)) < 300);
}

#[test]
fn a_naval_factory_goes_on_the_water_and_launches_its_ships_onto_it() {
    let mut world = lake_world();
    let factory_key = world.blueprints.id("naval_factory");
    assert!(world.spawn_finished_structure(factory_key, Team::Blue, 30, 50).is_none(), "not on land");
    let factory = world.spawn_finished_structure(factory_key, Team::Blue, 75, 50).expect("on deep water");
    let frigate = world.blueprints.id("t1_frigate");
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: frigate, count: 1 }]);
    // 1,400 build time at 20 build power is 70 seconds.
    let built = (0..800).find_map(|_| {
        world.advance_tick(&[]);
        world.units.iter().map(|unit| unit.0).find(|&id| world.ecs.get::<&Blueprinted>(world.unit_entity(id).unwrap()).is_ok_and(|unit| unit.0 == frigate))
    });
    let ship = built.expect("it should build a frigate");
    // It is built in the dock, facing along the slip, north or south, and sails out of the
    // open end it faces onto the water.
    let center = world.unit_position(factory).unwrap().xy();
    let exit = world.ecs.get::<&LeavingFactory>(world.unit_entity(ship).unwrap()).unwrap().exit;
    assert_eq!(exit.x, center.x, "out of the north or south end: {exit:?} from {center:?}");
    let facing = world.ecs.get::<&sim_core::sim::components::Turning>(world.unit_entity(ship).unwrap()).unwrap().facing;
    assert_eq!((facing.x, facing.y.signum()), (Fp::ZERO, (exit.y - center.y).signum()), "facing the way out");
    for _ in 0..100 {
        if world.ecs.get::<&LeavingFactory>(world.unit_entity(ship).unwrap()).is_err() {
            break;
        }
        world.advance_tick(&[]);
    }
    assert!(world.ecs.get::<&LeavingFactory>(world.unit_entity(ship).unwrap()).is_err(), "the frigate never left the dock");
    assert!(on_water(&world, ship), "launched onto the water");
    // An engineer cannot place one on land either.
    let engineer = spawn(&mut world, "t1_engineer", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: factory_key, cell_x: 40, cell_y: 40, queued: false }]);
    for _ in 0..50 {
        world.advance_tick(&[]);
    }
    assert!(world.units.iter().filter(|unit| world.ecs.get::<&Blueprinted>(unit.1).is_ok_and(|bp| bp.0 == factory_key)).count() == 1);
}

#[test]
fn a_frigate_shells_the_shore_and_shoots_at_aircraft() {
    let mut world = lake_world();
    let ship = spawn(&mut world, "t1_frigate", Team::Blue, point(1_600, 2_500));
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 62, 125).unwrap();
    let scout = spawn(&mut world, "t1_air_scout", Team::Red, point(1_700, 2_500));
    world.advance_tick(&[SimCommand::Follow { units: vec![scout], target: ship }]);
    for _ in 0..300 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_health(generator).is_none(), "its gun reaches the generator on the shore");
    assert!(world.unit_health(scout).is_none(), "and its railgun the scout");
}

#[test]
fn a_cruiser_fires_its_missiles_on_its_own_beyond_its_guns() {
    let mut world = lake_world();
    let cruiser = spawn(&mut world, "t2_cruiser", Team::Blue, point(3_600, 1_000));
    // A generator on the far shore, 2,400 away: beyond its gun, within its missiles' 3,000.
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 59, 50).unwrap();
    let gone = (0..600).any(|_| {
        world.advance_tick(&[]);
        world.unit_health(generator).is_none()
    });
    assert!(gone, "its missiles should destroy the generator");
    assert!(world.unit_health(cruiser).is_some());
}

#[test]
fn a_cruiser_shoots_down_missiles_fired_at_it() {
    let mut world = lake_world();
    spawn(&mut world, "t2_cruiser", Team::Blue, point(1_600, 1_000));
    let red = spawn(&mut world, "t2_cruiser", Team::Red, point(3_600, 1_000));
    let mut intercepted = 0;
    for _ in 0..400 {
        world.advance_tick(&[]);
        intercepted += world.snapshot_for(Some(Team::Blue)).interceptions.len();
    }
    assert!(intercepted > 0, "the close-in gun should stop some of the missiles");
    let _ = red;
}

#[test]
fn a_battleship_outranges_and_sinks_a_destroyer() {
    let mut world = lake_world();
    let battleship = spawn(&mut world, "t3_battleship", Team::Blue, point(1_600, 1_000));
    let destroyer = spawn(&mut world, "t2_destroyer", Team::Red, point(3_600, 1_000));
    let full = world.unit_health(battleship).unwrap();
    let sunk = (0..1_200).any(|_| {
        world.advance_tick(&[]);
        world.unit_health(destroyer).is_none()
    });
    assert!(sunk, "three turrets of 3,000 every 20 seconds against 7,200");
    assert_eq!(world.unit_health(battleship), Some(full), "2,000 away, beyond the destroyer's 1,200");
}

#[test]
fn naval_support_factories_need_a_naval_headquarters() {
    let mut world = lake_world();
    let engineer = spawn(&mut world, "t2_engineer", Team::Blue, point(1_350, 1_000));
    let support = world.blueprints.id("naval_factory_t2_support");
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: support, cell_x: 71, cell_y: 49, queued: false }]);
    let tasks = |world: &SimWorld| world.ecs.get::<&sim_core::sim::components::Builder>(world.unit_entity(engineer).unwrap()).unwrap().tasks.len();
    assert_eq!(tasks(&world), 0, "no naval headquarters");
    world.spawn_finished_structure(world.blueprints.id("naval_factory_t2"), Team::Blue, 80, 100).unwrap();
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: support, cell_x: 71, cell_y: 49, queued: false }]);
    assert_eq!(tasks(&world), 1, "with one");
}

fn seen_by(world: &SimWorld, viewer: Team, id: SimId) -> bool {
    world.snapshot_for(Some(viewer)).units.iter().any(|unit| unit.id == id)
}

#[test]
fn a_submarine_is_hidden_until_sonar_finds_it() {
    let mut world = lake_world_with_fog(true);
    let sub = spawn(&mut world, "t1_attack_sub", Team::Blue, point(2_000, 1_000));
    world.spawn_mobile(world.blueprints.id("t2_heavy_tank"), Team::Red, point(1_300, 1_000));
    run_ticks(&mut world, 10);
    assert!(!seen_by(&world, Team::Red, sub), "the tank's sight does not reach under the water");
    let blips = |world: &SimWorld| world.snapshot_for(Some(Team::Red)).blips.len();
    assert_eq!(blips(&world), 0, "nor does anything show on radar");
    // A sonar 600 away, beyond its own sight, finds it as a contact.
    world.spawn_finished_structure(world.blueprints.id("t1_sonar"), Team::Red, 130, 50).unwrap();
    run_ticks(&mut world, 10);
    assert_eq!(blips(&world), 1, "a sonar contact");
    assert!(!seen_by(&world, Team::Red, sub), "but not in sight");
    // With the sonar's contact and the sight of a ship nearby, it is in full view.
    spawn(&mut world, "t1_frigate", Team::Red, point(2_200, 1_000));
    run_ticks(&mut world, 10);
    assert!(seen_by(&world, Team::Red, sub));
}

fn run_ticks(world: &mut SimWorld, ticks: u32) {
    for _ in 0..ticks {
        world.advance_tick(&[]);
    }
}

#[test]
fn only_torpedoes_hurt_a_submarine() {
    let mut world = lake_world();
    let sub = spawn(&mut world, "t1_attack_sub", Team::Blue, point(2_000, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(sub).unwrap()).unwrap().range = Fp::ZERO;
    let full = world.unit_health(sub);
    // A frigate close enough for its sonar to find the sub, whose guns cannot reach it.
    spawn(&mut world, "t1_frigate", Team::Red, point(2_200, 1_000));
    run_ticks(&mut world, 200);
    assert_eq!(world.unit_health(sub), full, "shells pass over it");
    // A destroyer's torpedoes do.
    spawn(&mut world, "t2_destroyer", Team::Red, point(2_300, 1_100));
    let sunk = (0..600).any(|_| {
        world.advance_tick(&[]);
        world.unit_health(sub).is_none()
    });
    assert!(sunk, "the destroyer's torpedoes should sink it");
}

#[test]
fn a_submarine_sinks_ships_and_leaves_land_alone() {
    let mut world = lake_world();
    spawn(&mut world, "t1_attack_sub", Team::Blue, point(1_500, 1_000));
    let tank = spawn(&mut world, "t2_heavy_tank", Team::Red, point(1_300, 1_000));
    let frigate = spawn(&mut world, "t1_frigate", Team::Red, point(1_900, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(tank).unwrap()).unwrap().range = Fp::ZERO;
    let full = world.unit_health(tank).unwrap();
    let sunk = (0..800).any(|_| {
        world.advance_tick(&[]);
        world.unit_health(frigate).is_none()
    });
    assert!(sunk, "its torpedoes should sink the frigate");
    assert_eq!(world.unit_health(tank), Some(full), "torpedoes do not reach land");
}

#[test]
fn a_torpedo_bomber_sinks_a_ship() {
    let mut world = lake_world();
    let destroyer = spawn(&mut world, "t2_destroyer", Team::Red, point(2_000, 1_000));
    let combat = |world: &mut SimWorld, id: SimId| world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(world.unit_entity(id).unwrap()).unwrap().0.clear();
    combat(&mut world, destroyer);
    // Its anti-torpedo charge off too: since 2026-11-24 it stops one torpedo a second, every one a
    // lone torpedo bomber drops, and only a wing of them saturates it.
    world.ecs.get::<&mut sim_core::sim::components::TorpedoDefense>(world.unit_entity(destroyer).unwrap()).unwrap().range = Fp::ZERO;
    let bomber = spawn(&mut world, "t2_torpedo_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: destroyer }]);
    // Five torpedoes of 189 every 10 seconds against 10,231: about eleven runs, as in the
    // inspiration, where one torpedo bomber is slow work against a destroyer.
    let sunk = (0..1_800).any(|_| {
        world.advance_tick(&[]);
        world.unit_health(destroyer).is_none()
    });
    assert!(sunk, "a torpedo bomber should sink an undefended destroyer within three minutes");
}

/// A torpedo bomber drops its torpedoes as a bomber drops its bombs (the design owner,
/// 2026-11-27): only with its ship dead ahead, along its heading, five to a run; then it flies on
/// past, turns round, and comes back for another run, rather than launch at any angle.
#[test]
fn a_torpedo_bomber_makes_runs_and_drops_along_its_heading() {
    use sim_core::sim::components::{Projectile, Turning};
    let mut world = lake_world();
    let destroyer = spawn(&mut world, "t2_destroyer", Team::Red, point(2_600, 1_000));
    let entity = world.unit_entity(destroyer).unwrap();
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(entity).unwrap().0.clear();
    world.ecs.get::<&mut sim_core::sim::components::TorpedoDefense>(entity).unwrap().range = Fp::ZERO;
    let bomber = spawn(&mut world, "t2_torpedo_bomber", Team::Blue, point(1_600, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: destroyer }]);
    let ship = world.unit_position(destroyer).unwrap().xy();
    let (mut seen, mut drops, mut farthest) = (Vec::<SimId>::new(), Vec::new(), Vec::new());
    let mut was_breaking_off = false;
    let mut completed_legs = 0;
    for tick in 0..1_200 {
        world.advance_tick(&[]);
        let Some(at) = world.unit_position(bomber) else { break };
        let bomber_entity = world.unit_entity(bomber).unwrap();
        let facing = world.ecs.get::<&Turning>(bomber_entity).unwrap().facing;
        let breaking_off = world.ecs.get::<&sim_core::sim::components::Flight>(bomber_entity).unwrap().breaking_off;
        if was_breaking_off && !breaking_off {
            completed_legs += 1;
        }
        was_breaking_off = breaking_off;
        let fresh: Vec<SimId> = world.projectiles.iter().filter(|&&(id, e)| !seen.contains(&id) && world.ecs.get::<&Projectile>(e).is_ok_and(|shot| shot.source == bomber)).map(|&(id, _)| id).collect();
        if !fresh.is_empty() {
            let to = (ship - at.xy()).normalized();
            let ahead = (facing.x * to.x + facing.y * to.y).to_num::<f64>();
            // A run is the torpedoes let go within a second of one another.
            if drops.last().is_none_or(|&(last, _, _)| tick > last + 10) {
                farthest.push(0f64);
            }
            drops.push((tick, fresh.len(), ahead));
        }
        seen.extend(fresh);
        // How far it flew out from the ship after each run.
        if let Some(out) = farthest.last_mut() {
            *out = out.max(at.xy().distance_squared(&ship).to_num::<f64>().sqrt());
        }
    }
    let mut runs: Vec<usize> = Vec::new();
    for (index, &(tick, count, _)) in drops.iter().enumerate() {
        if index == 0 || tick > drops[index - 1].0 + 10 {
            runs.push(0);
        }
        *runs.last_mut().unwrap() += count;
    }
    let ten_degrees = 10f64.to_radians().cos();
    assert!(drops.iter().all(|&(_, _, ahead)| ahead >= ten_degrees - 1e-3), "it let go off its heading: {drops:?}");
    assert!(runs.len() >= 5, "it made {} runs in two minutes: {drops:?}", runs.len());
    assert!(runs[..runs.len() - 1].iter().all(|&count| count == 5), "not five torpedoes a run: {runs:?}");
    assert!(farthest.iter().rev().skip(1).all(|&out| out > 400.0), "it did not fly on past the ship between runs: {farthest:.0?}");
    assert!(completed_legs >= 3, "it must finish repeated outbound legs");
    // How far it flies out from the ship on each loop, turn and all. Compact runs (#114) measured
    // where it stopped breaking off, 834 at most here, against 1,222 with the original outbound
    // logic. Since aircraft have momentum (2026-12-01) it brakes into the turn back, so the turn
    // takes less room and less time, and it spends the time its torpedoes still need to reload
    // breaking off a little further (856): the whole loop is what got shorter. Its farthest point on
    // any loop was 1,003 before momentum; it must stay inside that.
    const FARTHEST_BEFORE_MOMENTUM: f64 = 1_003.0;
    let farthest_loop = farthest.iter().rev().skip(1).copied().fold(0.0, f64::max);
    assert!(farthest_loop <= FARTHEST_BEFORE_MOMENTUM, "torpedo bomber flew {farthest_loop:.0} out from the ship, past the {FARTHEST_BEFORE_MOMENTUM} it reached before momentum");
}

#[test]
fn sonar_and_torpedo_launchers_go_on_the_water() {
    let mut world = lake_world();
    for (key, cell_y) in [("t1_sonar", 30), ("t1_torpedo_launcher", 40), ("t2_torpedo_launcher", 50)] {
        let blueprint = world.blueprints.id(key);
        assert!(world.spawn_finished_structure(blueprint, Team::Blue, 30, cell_y).is_none(), "{key} on land");
        assert!(world.spawn_finished_structure(blueprint, Team::Blue, 90, cell_y).is_some(), "{key} on water");
    }
}

/// The sonar's upgrade queue climbs to a T3 Sonar and stops there, as the radar's does (the
/// design owner's ask, 2026-12-11): each level drives its own upgrade.
#[test]
fn a_sonar_upgrades_in_place_to_a_t2_sonar_and_then_a_t3_sonar() {
    let mut world = lake_world();
    let sonar = world.spawn_finished_structure(world.blueprints.id("t1_sonar"), Team::Blue, 90, 30).expect("on the water");
    let key = |world: &SimWorld| world.blueprints.get(world.ecs.get::<&Blueprinted>(world.unit_entity(sonar).unwrap()).unwrap().0).key.clone();
    let run = |world: &mut SimWorld, ticks: u32| (0..ticks).for_each(|_| world.advance_tick(&[]));
    world.advance_tick(&[SimCommand::Upgrade { units: vec![sonar] }]);
    // 1,417 build time at its own 13 build power is 109 seconds.
    run(&mut world, 1_100);
    assert_eq!(key(&world), "t2_sonar");
    world.advance_tick(&[SimCommand::Upgrade { units: vec![sonar] }]);
    // 4,604 at the T2 Sonar's 20 is 230 seconds.
    run(&mut world, 2_320);
    assert_eq!(key(&world), "t3_sonar");
    let t3 = world.blueprints.get(world.blueprints.id("t3_sonar"));
    assert!(t3.upgrades_to.is_none(), "T3 is the sonar's last level");
}

#[test]
fn an_engineer_floats_out_on_the_water_and_builds_a_naval_factory_far_from_shore() {
    let mut world = lake_world();
    let engineer = spawn(&mut world, "t1_engineer", Team::Blue, point(1_000, 1_000));
    let factory_key = world.blueprints.id("naval_factory");
    // Cell 100 is x 2,000, 600 out from the shore at 1,400: far beyond an engineer's reach of 100.
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: factory_key, cell_x: 100, cell_y: 50, queued: false }]);
    let mut floated = false;
    let built = (0..3_000).find(|_| {
        world.advance_tick(&[]);
        if on_water(&world, engineer) {
            assert_eq!(world.unit_position(engineer).unwrap().z, world.blueprints.get(world.blueprints.id("t1_engineer")).radius, "it floats on the water, its radius up");
            floated = true;
        }
        world.units.iter().any(|unit| {
            world.ecs.get::<&Blueprinted>(unit.1).is_ok_and(|bp| bp.0 == factory_key)
                && world.ecs.get::<&sim_core::sim::components::Construction>(unit.1).is_err()
        })
    });
    assert!(floated, "it went out on the water");
    assert!(built.is_some(), "and finished the factory there");
}

#[test]
fn a_hovercraft_crosses_land_and_water_alike() {
    let mut world = lake_world();
    let hovercraft = spawn(&mut world, "t2_assault_hovercraft", Team::Blue, point(1_000, 1_000));
    let goal = point(4_200, 1_000);
    world.advance_tick(&[SimCommand::Move { units: vec![hovercraft], goal }]);
    let mut floated = false;
    let arrived = (0..1_200).find(|_| {
        world.advance_tick(&[]);
        let at = world.unit_position(hovercraft).unwrap();
        if on_water(&world, hovercraft) {
            assert_eq!(at.z, fp_int(13), "it floats on the water, its radius above it");
            floated = true;
        }
        world.unit_order(hovercraft).unwrap().kind == OrderKind::Idle
    });
    assert!(arrived.is_some() && floated, "straight across the lake");
    assert!(distance(&world, hovercraft, goal) < 200);
}

#[test]
fn a_commander_walks_the_seabed_hidden_and_silent() {
    let mut world = lake_world_with_fog(true);
    let commander = spawn(&mut world, "command_rig", Team::Blue, point(1_200, 1_000));
    // A hovercraft on the water beside its path, which sees it but has no sonar.
    let tank = spawn(&mut world, "t2_assault_hovercraft", Team::Red, point(2_600, 1_250));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(tank).unwrap()).unwrap().range = Fp::ZERO;
    world.advance_tick(&[SimCommand::Move { units: vec![commander], goal: point(2_600, 1_000) }]);
    let full = world.unit_health(tank).unwrap();
    let mut was_under = false;
    for _ in 0..300 {
        world.advance_tick(&[]);
        let at = world.unit_position(commander).unwrap();
        if at.z < Fp::ZERO {
            was_under = true;
            assert!(!seen_by(&world, Team::Red, commander), "hidden under the water");
            assert_eq!(world.unit_health(tank), Some(full), "and it cannot fire from there");
        }
    }
    assert!(was_under, "it should walk along the bottom");
}

#[test]
fn a_commander_on_an_attack_move_under_the_water_walks_on_past_what_it_cannot_shoot() {
    // On an attack-move, a unit stops for a target. A commander on the seabed cannot fire, so
    // it took the frigate as one anyway, and stood under the water for the rest of the match.
    let mut world = lake_world();
    let commander = spawn(&mut world, "command_rig", Team::Blue, point(1_200, 1_000));
    let frigate = spawn(&mut world, "t1_frigate", Team::Red, point(2_000, 1_250));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(frigate).unwrap()).unwrap().range = Fp::ZERO;
    let goal = point(2_600, 1_000);
    world.advance_tick(&[SimCommand::AttackMove { units: vec![commander], goal }]);
    let mut was_under = false;
    for _ in 0..600 {
        world.advance_tick(&[]);
        was_under |= world.unit_position(commander).unwrap().z < Fp::ZERO;
    }
    assert!(was_under, "it should cross along the bottom");
    assert!(distance(&world, commander, goal) < 200, "it stopped under the water, {} from its goal", distance(&world, commander, goal));
}

#[test]
fn a_submarine_surfaces_to_use_its_deck_gun_and_can_be_shelled_there_until_it_dives() {
    // Near the shore, with a Red light bot on the beach.
    let mut world = lake_world();
    let sub = spawn(&mut world, "t1_attack_sub", Team::Blue, point(1_600, 1_000));
    let bot = spawn(&mut world, "t1_light_walker", Team::Red, point(1_250, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(bot).unwrap()).unwrap().range = Fp::ZERO;
    let bot_health = world.unit_health(bot).unwrap();
    for _ in 0..100 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_position(sub).unwrap().z < Fp::ZERO);
    assert_eq!(world.unit_health(bot), Some(bot_health), "submerged, its deck gun is silent");

    world.advance_tick(&[SimCommand::SetSurfaced { units: vec![sub], surfaced: true }]);
    assert_eq!(world.surfaced, vec![sub]);
    for _ in 0..100 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_position(sub).unwrap().z >= Fp::ZERO, "on the surface it rides on the water");
    assert!(world.unit_health(bot).is_none_or(|health| health < bot_health), "surfaced, its deck gun fires at the shore");

    // A Red frigate comes up. The sub's weapons and the frigate's anti-air are left out, to see
    // the frigate's shells alone.
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(sub).unwrap()).unwrap().range = Fp::ZERO;
    let frigate = spawn(&mut world, "t1_frigate", Team::Red, point(1_900, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(world.unit_entity(frigate).unwrap()).unwrap().0.clear();
    let full = world.unit_health(sub).unwrap();
    for _ in 0..100 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_health(sub).unwrap() < full, "surfaced, the frigate's shells reach it");

    world.advance_tick(&[SimCommand::SetSurfaced { units: vec![sub], surfaced: false }]);
    for _ in 0..20 {
        world.advance_tick(&[]);
    }
    let hurt = world.unit_health(sub).unwrap();
    for _ in 0..100 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_position(sub).unwrap().z < Fp::ZERO, "it went back down");
    assert_eq!(world.unit_health(sub), Some(hurt), "and shells pass over it again");
    assert!(world.surfaced.is_empty());
}

/// The water is 40 deep here, far more than any unit is tall, so a shell skimming the surface
/// is far above the seabed and must still be checked against the ships on it.
#[test]
fn shells_hit_ships_over_deep_water() {
    let mut world = lake_world();
    let blue = spawn(&mut world, "t1_frigate", Team::Blue, point(1_700, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(blue).unwrap()).unwrap().range = Fp::ZERO;
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(world.unit_entity(blue).unwrap()).unwrap().0.clear();
    let red = spawn(&mut world, "t1_frigate", Team::Red, point(1_900, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(world.unit_entity(red).unwrap()).unwrap().0.clear();
    let full = world.unit_health(blue).unwrap();
    for _ in 0..100 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_health(blue).unwrap() < full, "the frigate's shells strike the other frigate");
}

#[test]
fn only_torpedoes_reach_a_commander_under_the_water() {
    let mut world = lake_world();
    let commander = spawn(&mut world, "command_rig", Team::Blue, point(2_000, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(commander).unwrap()).unwrap().range = Fp::ZERO;
    let full = world.unit_health(commander).unwrap();
    spawn(&mut world, "t1_frigate", Team::Red, point(2_250, 1_000));
    run_ticks(&mut world, 200);
    assert_eq!(world.unit_health(commander), Some(full), "shells pass over it");
    spawn(&mut world, "t1_attack_sub", Team::Red, point(2_300, 1_100));
    run_ticks(&mut world, 200);
    assert!(world.unit_health(commander).unwrap() < full, "torpedoes do not");
}

#[test]
fn a_group_of_every_kind_gets_a_route_for_each() {
    let mut world = lake_world();
    let tank = spawn(&mut world, "t2_heavy_tank", Team::Blue, point(1_200, 1_000));
    let hovercraft = spawn(&mut world, "t2_assault_hovercraft", Team::Blue, point(1_250, 1_000));
    let frigate = spawn(&mut world, "t1_frigate", Team::Blue, point(1_600, 1_000));
    world.advance_tick(&[SimCommand::Move { units: vec![tank, hovercraft, frigate], goal: point(1_600, 4_000) }]);
    let routes: Vec<u32> = [tank, hovercraft, frigate].iter().map(|&id| world.unit_order(id).unwrap().route).collect();
    assert!(routes[0] != routes[1] && routes[1] != routes[2] && routes[0] != routes[2], "{routes:?}");
}

#[test]
fn a_escort_corvettes_dome_moves_with_it_and_stops_shells() {
    let mut world = lake_world();
    let boat = spawn(&mut world, "t2_escort_corvette", Team::Blue, point(2_000, 1_000));
    let frigate = spawn(&mut world, "t1_frigate", Team::Blue, point(2_050, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(frigate).unwrap()).unwrap().range = Fp::ZERO;
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(world.unit_entity(frigate).unwrap()).unwrap().0.clear();
    // A destroyer outside the dome, with only its gun.
    let enemy = spawn(&mut world, "t2_destroyer", Team::Red, point(3_000, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(world.unit_entity(enemy).unwrap()).unwrap().0.clear();
    let full = world.unit_health(frigate).unwrap();
    run_ticks(&mut world, 200);
    let shield = |world: &SimWorld| world.snapshot_for(Some(Team::Blue)).shields.iter().find(|view| view.id == boat).map(|view| (view.health_permille, view.center));
    let (health, start) = shield(&world).expect("its dome");
    assert!(health < 1_000, "the dome takes the shells");
    assert_eq!(world.unit_health(frigate), Some(full), "and the frigate under it none");
    // It sails away, and the dome goes with it.
    world.advance_tick(&[SimCommand::Move { units: vec![boat], goal: point(2_000, 1_600) }]);
    run_ticks(&mut world, 150);
    let (_, later) = shield(&world).expect("its dome");
    assert!(later[1] - start[1] > fp_int(300).to_bits(), "the dome moved with the boat");
}

#[test]
fn anti_torpedo_charges_shoot_torpedoes_down() {
    // The destroyer's charge, and the battlecruiser's. The escort corvette's was taken off
    // (2026-11-27).
    for key in ["t2_destroyer", "t3_battlecruiser"] {
        let damage_taken = |charges: bool| {
            let mut world = lake_world();
            let ship = spawn(&mut world, key, Team::Blue, point(2_000, 1_000));
            let entity = world.unit_entity(ship).unwrap();
            if let Ok(mut combat) = world.ecs.get::<&mut sim_core::sim::components::Combat>(entity) {
                combat.range = Fp::ZERO;
            }
            if let Ok(mut extras) = world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(entity) {
                extras.0.clear();
            }
            if !charges {
                world.ecs.remove_one::<sim_core::sim::components::TorpedoDefense>(entity).unwrap();
                world.torpedo_defenses.clear();
            }
            world.spawn_finished_structure(world.blueprints.id("t1_torpedo_launcher"), Team::Red, 120, 50).unwrap();
            let full = world.unit_health(ship).unwrap();
            // Short enough that the destroyer, the lighter of the two, is still afloat with them.
            run_ticks(&mut world, 200);
            full - world.unit_health(ship).unwrap_or(Fp::ZERO)
        };
        let (without, with) = (damage_taken(false), damage_taken(true));
        assert!(without > Fp::ZERO, "{key}");
        assert!(with < without, "{key}'s charges stop some torpedoes: {with} against {without}");
    }
}

fn stock(world: &SimWorld, id: SimId) -> u32 {
    world.ecs.get::<&sim_core::sim::components::Launcher>(world.unit_entity(id).unwrap()).unwrap().stock
}

#[test]
fn a_missile_sub_builds_nuclear_missiles_only_on_order_and_fires_cruise_missiles_on_its_own() {
    let mut world = lake_world();
    let sub = spawn(&mut world, "t3_missile_sub", Team::Blue, point(3_600, 1_000));
    // A generator on the far shore, 2,400 away, in reach of its cruise missiles.
    let generator = world.spawn_finished_structure(world.blueprints.id("power_generator"), Team::Red, 59, 50).unwrap();
    let gone = (0..600).any(|_| {
        world.advance_tick(&[]);
        world.unit_health(generator).is_none()
    });
    assert!(gone, "its cruise missiles fire on their own, and cost nothing");
    assert_eq!(stock(&world, sub), 0, "no nuclear missile without an order to build one");
    // The inspiration's missile, 12,000 mass and 1,500,000 energy over 450,000 build time, takes
    // the sub's 1,080 build power almost seven minutes, so here it builds 20 times as fast, from
    // deep stores.
    {
        let entity = world.unit_entity(sub).unwrap();
        world.ecs.get::<&mut sim_core::sim::components::MissileQueue>(entity).unwrap().power = fp_int(22_500);
        let economy = &mut world.economies[Team::Blue.index()];
        economy.base_mass_capacity = Res::from_num(1_000_000);
        economy.mass_capacity = economy.base_mass_capacity;
        economy.mass = economy.mass_capacity;
        economy.base_energy_capacity = Res::from_num(100_000_000);
        economy.energy_capacity = economy.base_energy_capacity;
        economy.energy = economy.energy_capacity;
    }
    world.advance_tick(&[SimCommand::BuildMissiles { silos: vec![sub], count: 1 }]);
    // 450,000 build time at 22,500 build power is 20 seconds.
    let built = (0..2_100).any(|_| {
        world.advance_tick(&[]);
        stock(&world, sub) == 1
    });
    assert!(built, "it builds one when told to");
    run_ticks(&mut world, 2_100);
    assert_eq!(stock(&world, sub), 1, "and only the one");
    // Building one after another, it stops at three.
    world.advance_tick(&[SimCommand::SetMissileRepeat { silos: vec![sub], repeat: true }]);
    run_ticks(&mut world, 6_500);
    assert_eq!(stock(&world, sub), 3, "up to three");
}

/// Each ship's gun on a turret of its own fires from that turret, not from the ship's middle,
/// and rests facing the bow, or the stern for a turret aft: for every ship with mounted guns.
#[test]
fn every_mounted_gun_fires_from_its_own_turret() {
    let db = sim_core::sim::blueprints::BlueprintDb::standard();
    let ships: Vec<_> = db.iter().filter(|unit| unit.movement == MoveClass::Naval && unit.weapon.iter().chain(&unit.extra_weapons).any(|weapon| weapon.mount != [Fp::ZERO; 2])).collect();
    assert!(!ships.is_empty(), "the battleship's turrets are mounted");
    for ship in ships {
        let mut world = lake_world();
        let id = spawn(&mut world, &ship.key, Team::Blue, point(1_700, 4_000));
        let weapons: Vec<_> = ship.weapon.iter().chain(&ship.extra_weapons).copied().collect();
        let aim_of = |view: &sim_core::sim::world::UnitView, index: usize| if index == 0 { view.aim } else { view.extra_aims.get(index - 1).copied().unwrap_or([0, 0]) };
        let view = world.snapshot().units.into_iter().find(|unit| unit.id == id).unwrap();
        for (index, weapon) in weapons.iter().enumerate().filter(|(index, weapon)| weapon.turn_rate.is_some() && *index <= 3) {
            let rest = if weapon.aft { view.facing.map(|axis| -axis) } else { view.facing };
            assert_eq!(aim_of(&view, index), rest, "{}'s weapon {index} rests facing {}", ship.key, if weapon.aft { "aft" } else { "forward" });
        }
        // Something to shoot at, off to one side, so that every turret has to turn to it, and
        // within reach of every mounted gun.
        let reach = weapons.iter().filter(|weapon| weapon.mount != [Fp::ZERO; 2]).map(|weapon| weapon.range.to_num::<i32>()).min().unwrap();
        spawn(&mut world, "t2_destroyer", Team::Red, point(1_700 + (reach * 4 / 5).min(1_800), 4_000));
        let mut fired = Vec::new();
        for _ in 0..300 {
            world.advance_tick(&[]);
            let snapshot = world.snapshot();
            let me = snapshot.units.iter().find(|unit| unit.id == id).unwrap();
            // A laser's beam is fired and lands within the tick, so it is only among the landed.
            fired.extend(snapshot.projectiles.iter().chain(&snapshot.landed).filter(|shot| shot.source == id).filter_map(|shot| shot.from.map(|from| (from, me.x, me.y, me.facing))));
        }
        for (index, weapon) in weapons.iter().enumerate().filter(|(_, weapon)| weapon.mount != [Fp::ZERO; 2]) {
            let [right, forward] = weapon.mount.map(|axis| axis.to_num::<f64>());
            let from_turret = fired.iter().any(|&(from, x, y, facing)| {
                let [fx, fy] = facing.map(|axis| f64::from(axis) / 4096.0);
                let expected = [f64::from(x) / 4096.0 + right * fy + forward * fx, f64::from(y) / 4096.0 - right * fx + forward * fy];
                (f64::from(from[0]) / 4096.0 - expected[0]).hypot(f64::from(from[1]) / 4096.0 - expected[1]) < 1.0
            });
            assert!(from_turret, "{}'s weapon {index} fires from its turret at {right}, {forward}: shots left from {:?}", ship.key, fired.iter().map(|shot| shot.0).collect::<Vec<_>>());
        }
    }
}

/// A passive, very tough Red hovercraft, which rides over the water where torpedoes cannot
/// reach it: something for a ship's guns alone to shoot at.
fn tough_hovercraft(world: &mut SimWorld, at: Vec2Fp) -> SimId {
    use sim_core::sim::components::{Combat, Health};
    let id = spawn(world, "t2_assault_hovercraft", Team::Red, at);
    let entity = world.unit_entity(id).unwrap();
    world.ecs.get::<&mut Combat>(entity).unwrap().enabled = false;
    let mut health = world.ecs.get::<&mut Health>(entity).unwrap();
    health.max = fp_int(400_000);
    health.current = health.max;
    id
}

fn health_of(world: &SimWorld, id: SimId) -> i64 {
    i64::from(world.unit_health(id).unwrap().to_num::<i32>())
}

/// A laser's beams from `shooter` that landed in the tick just run.
fn beams_landed(world: &SimWorld, shooter: SimId) -> Vec<sim_core::sim::world::ProjectileView> {
    let snapshot = world.snapshot();
    assert!(snapshot.projectiles.iter().all(|shot| shot.kind != sim_core::sim::world::ProjectileKind::Beam), "a beam is never left in flight at the end of a tick");
    snapshot.landed.into_iter().filter(|shot| shot.kind == sim_core::sim::world::ProjectileKind::Beam && shot.source == shooter).collect()
}

/// Every laser in the unit data (the battlecruiser's two): its beam lands in the tick it is
/// fired, on one target, for exactly its damage, with no blast onto what stands beside it, and
/// it fires as often as it reloads.
#[test]
fn every_laser_hits_within_the_tick_it_fires_and_only_what_it_is_aimed_at() {
    use sim_core::sim::blueprints::{BlueprintDb, WeaponKind};
    let db = BlueprintDb::standard();
    let armed: Vec<_> = db.iter().filter(|unit| unit.weapon.iter().chain(&unit.extra_weapons).any(|weapon| weapon.kind == WeaponKind::Laser)).collect();
    assert!(armed.iter().any(|unit| unit.key == "t3_battlecruiser"), "the battlecruiser has lasers");
    for ship in armed {
        let lasers: Vec<_> = ship.weapon.iter().chain(&ship.extra_weapons).filter(|weapon| weapon.kind == WeaponKind::Laser).collect();
        let damage = i64::from(lasers[0].damage.to_num::<i32>());
        assert!(lasers.iter().all(|laser| i64::from(laser.damage.to_num::<i32>()) == damage && laser.splash_radius == Fp::ZERO && laser.spread == Fp::ZERO), "{}'s lasers", ship.key);
        let reach = lasers.iter().map(|laser| laser.range.to_num::<i32>()).min().unwrap();
        let mut world = lake_world();
        let shooter = spawn(&mut world, &ship.key, Team::Blue, point(1_700, 4_000));
        // Two targets side by side, closer together than any shell's blast would need.
        let targets = [tough_hovercraft(&mut world, point(1_700 + reach * 3 / 5, 4_000)), tough_hovercraft(&mut world, point(1_700 + reach * 3 / 5, 4_030))];
        let ticks = 400;
        let mut fired = 0;
        for tick in 0..ticks {
            let before: Vec<i64> = targets.iter().map(|&target| health_of(&world, target)).collect();
            world.advance_tick(&[]);
            let beams = beams_landed(&world, shooter);
            let drops: Vec<i64> = targets.iter().zip(&before).map(|(&target, &before)| before - health_of(&world, target)).collect();
            assert_eq!(drops.iter().sum::<i64>(), beams.len() as i64 * damage, "{}: tick {tick}, {} beams landed and the targets lost {drops:?}", ship.key, beams.len());
            assert!(drops.iter().all(|drop| drop % damage == 0), "{}: each target is hit by whole beams, not by a blast: {drops:?}", ship.key);
            for beam in &beams {
                assert!(beam.from.is_some(), "a beam says where it was fired from, for drawing");
                let on_target = targets.iter().any(|&target| {
                    let at = world.unit_position(target).unwrap();
                    let (dx, dy) = (f64::from(beam.x) / 4096.0 - at.x.to_num::<f64>(), f64::from(beam.y) / 4096.0 - at.y.to_num::<f64>());
                    dx.hypot(dy) <= 20.0
                });
                assert!(on_target, "{}'s beam ends on its target", ship.key);
            }
            fired += beams.len();
        }
        let expected: usize = lasers.iter().map(|laser| (ticks / laser.reload_ticks) as usize).sum();
        assert!(fired >= expected - lasers.len() && fired <= expected + lasers.len(), "{} fired {fired} beams in {ticks} ticks, expected about {expected}", ship.key);
    }
}

/// A laser is a straight beam: an enemy dome stops it short of what is under it, and it is not
/// fired at all across ground that rises into its line, where a shell would arc over.
#[test]
fn a_dome_stops_a_laser_and_rising_ground_blocks_it() {
    // A dome: the escort corvette's, with a hovercraft under it.
    let mut world = lake_world();
    let shooter = spawn(&mut world, "t3_battlecruiser", Team::Blue, point(1_700, 4_000));
    let corvette = spawn(&mut world, "t2_escort_corvette", Team::Red, point(2_700, 4_000));
    let sheltered = tough_hovercraft(&mut world, point(2_650, 4_000));
    let before = health_of(&world, sheltered);
    // For as long as the dome can stand what the lasers do to it: they wear it down, as shells do.
    // The dome is made to stand a few beams, whatever a beam does, so that there are some to see.
    let db = sim_core::sim::blueprints::BlueprintDb::standard();
    let beam_damage = db.get(db.id("t3_battlecruiser")).weapon.expect("the battlecruiser has lasers").damage.to_num::<f64>();
    let dome_health = 8.0 * beam_damage;
    {
        let entity = world.unit_entity(corvette).unwrap();
        let mut dome = world.ecs.get::<&mut sim_core::sim::components::Shield>(entity).expect("the corvette has a dome");
        dome.health = Fp::from_num(dome_health);
        dome.max_health = dome.health;
    }
    let mut beams = Vec::new();
    for _ in 0..200 {
        if (beams.len() + 2) as f64 * beam_damage > dome_health * 0.8 {
            break;
        }
        world.advance_tick(&[]);
        beams.extend(beams_landed(&world, shooter));
    }
    assert!(beams.len() >= 2, "the battlecruiser fires at what it can see: {} beams", beams.len());
    assert_eq!(health_of(&world, sheltered), before, "the dome takes the beams");
    let dome = world.unit_position(corvette).unwrap();
    for beam in &beams {
        let (dx, dy) = (f64::from(beam.x) / 4096.0 - dome.x.to_num::<f64>(), f64::from(beam.y) / 4096.0 - dome.y.to_num::<f64>());
        assert!(dx.hypot(dy) > 300.0, "a beam ends on the dome, {:.0} from its middle, not inside it", dx.hypot(dy));
    }

    // The island, 20 above the water, between the ship and a target close behind it: the line
    // from the ship's guns, high on its hull, down to the target runs into the far shore.
    let mut world = lake_world();
    let shooter = spawn(&mut world, "t3_battlecruiser", Team::Blue, point(1_800, 2_500));
    let hidden = tough_hovercraft(&mut world, point(2_810, 2_500));
    let before = health_of(&world, hidden);
    let mut beams = 0;
    for _ in 0..200 {
        world.advance_tick(&[]);
        beams += beams_landed(&world, shooter).len();
    }
    assert_eq!((beams, health_of(&world, hidden)), (0, before), "no beam is fired into the island");
}

/// The big guns at sea (2026-11-25): the battleship's three turrets are one gun three times over,
/// and fire as one broadside, its main gun and its two broadside guns; the battlecruiser's two
/// lasers have the shorter reach, on less health. Until then a battleship turret was set by
/// damage a second against the artillery, and each laser did twice one; the battleship's
/// broadside is now set by its own targets ([broadsides] and [kill_times]).
#[test]
fn the_battleships_turrets_fire_as_one_broadside_and_outrange_the_battlecruisers_lasers() {
    use sim_core::sim::blueprints::{BlueprintDb, Targets, WeaponDef, WeaponKind};
    let db = BlueprintDb::standard();
    let guns = |key: &str, kind: WeaponKind| -> Vec<WeaponDef> {
        let unit = db.get(db.id(key));
        unit.weapon.iter().chain(&unit.extra_weapons).filter(|weapon| weapon.kind == kind && weapon.targets == Targets::Ground).copied().collect()
    };
    let (lasers, turrets) = (guns("t3_battlecruiser", WeaponKind::Laser), guns("t3_battleship", WeaponKind::Shell));
    assert_eq!((lasers.len(), turrets.len()), (2, 3));
    let same = |a: &WeaponDef, b: &WeaponDef| (a.damage, a.reload_ticks, a.range, a.projectile_speed) == (b.damage, b.reload_ticks, b.range, b.projectile_speed);
    assert!(turrets.iter().all(|turret| same(turret, &turrets[0])), "the battleship's turrets differ: {turrets:?}");
    assert!(!turrets[0].broadside && turrets[1..].iter().all(|turret| turret.broadside), "the main gun leads, and the other two fire in its broadside");
    let (cruiser, ship) = (db.get(db.id("t3_battlecruiser")), db.get(db.id("t3_battleship")));
    assert!(lasers[0].range < turrets[0].range && cruiser.health < ship.health, "the battlecruiser has the shorter reach and the lower health");
}

/// Every ship's dome stays beneath every aircraft that attacks what is under it, hull and all, so
/// that none flies inside a dome and fires from under it: its fire must come down through the dome
/// (2026-11-24). Read from the data, for every such ship and aircraft.
#[test]
fn ships_domes_stay_beneath_the_aircraft_that_attack_them() {
    use sim_core::sim::blueprints::{BlueprintDb, Targets};
    let db = BlueprintDb::standard();
    let attacks_below = |unit: &sim_core::sim::blueprints::Blueprint| unit.weapon.iter().chain(&unit.extra_weapons).any(|weapon| weapon.targets != Targets::Air);
    let mut checked = 0;
    for ship in db.iter().filter(|unit| unit.move_class() == MoveClass::Naval) {
        let Some(dome) = ship.shield else { continue };
        for aircraft in db.iter().filter(|unit| attacks_below(unit)) {
            let Some(flight) = aircraft.flight else { continue };
            assert!(flight.elevation - aircraft.radius > dome.height, "{} flies at {}, inside {}'s dome {} high", aircraft.key, flight.elevation, ship.key, dome.height);
            checked += 1;
        }
    }
    assert!(checked >= 5, "only {checked} pairs checked");
}

/// A gunship that hovers over a destroyer under an escort corvette's dome, as gunships hover over
/// what they attack, fires down into the dome, which takes it all, and not into the destroyer: the
/// dome once rose to its full radius, over the gunship, which fired from inside it.
#[test]
fn a_gunship_over_a_corvettes_dome_fires_into_the_dome() {
    let mut world = lake_world();
    let corvette = spawn(&mut world, "t2_escort_corvette", Team::Blue, point(2_000, 1_000));
    let destroyer = spawn(&mut world, "t2_destroyer", Team::Blue, point(2_080, 1_000));
    // The fleet holds its anti-air, so that the gunship lives to keep firing.
    for id in [corvette, destroyer] {
        let entity = world.unit_entity(id).unwrap();
        if let Ok(mut extra) = world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(entity) {
            extra.0.clear();
        }
        world.ecs.get::<&mut sim_core::sim::components::Combat>(entity).unwrap().enabled = false;
    }
    let gunship = spawn(&mut world, "t2_gunship", Team::Red, point(1_700, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![gunship], target: destroyer }]);
    let full = world.unit_health(destroyer).unwrap();
    let dome = |world: &SimWorld| world.ecs.get::<&sim_core::sim::components::Shield>(world.unit_entity(corvette).unwrap()).unwrap().health;
    let before = dome(&world);
    run_ticks(&mut world, 300);
    assert!(dome(&world) < before, "the gunship's fire should strike the dome");
    assert_eq!(world.unit_health(destroyer), Some(full), "and none of it reach the destroyer");
}

/// A destroyer's torpedoes go into the water at once, as a submarine's do, not from its guns'
/// height: from the deck they flew to the water as shells, and were drawn so (2026-11-25).
#[test]
fn a_destroyers_torpedoes_start_under_the_water() {
    let mut world = lake_world();
    let destroyer = spawn(&mut world, "t2_destroyer", Team::Blue, point(2_000, 1_000));
    let sub = spawn(&mut world, "t1_attack_sub", Team::Red, point(2_700, 1_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(sub).unwrap()).unwrap().enabled = false;
    let water = world.terrain.water_level();
    let mut launched = 0;
    for _ in 0..200 {
        world.advance_tick(&[]);
        for &(_, entity) in &world.projectiles {
            let torpedo = world.ecs.get::<&sim_core::sim::components::Homing>(entity).is_ok_and(|homing| homing.underwater);
            let ours = world.ecs.get::<&sim_core::sim::components::Projectile>(entity).is_ok_and(|projectile| projectile.source == destroyer);
            if torpedo && ours {
                let z = world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.z;
                assert!(z < water, "a torpedo at {} above the water at {}", z.to_num::<f64>(), water.to_num::<f64>());
                launched += 1;
            }
        }
    }
    assert!(launched > 0, "the destroyer fired no torpedoes, so nothing was tested");
}

/// An anti-torpedo charge drops a decoy into the water, which an incoming torpedo turns to and
/// strikes instead of the ship (2026-11-25): a destroyer, whose charge is ready every 10 seconds,
/// takes nothing from a submarine's first torpedo, and a decoy shows in the water; with its charge
/// off, the torpedo hits it.
#[test]
fn an_anti_torpedo_charge_lures_torpedoes_onto_decoys() {
    for charged in [true, false] {
        let mut world = lake_world();
        let destroyer = spawn(&mut world, "t2_destroyer", Team::Blue, point(2_000, 1_000));
        let entity = world.unit_entity(destroyer).unwrap();
        world.ecs.get::<&mut sim_core::sim::components::Combat>(entity).unwrap().enabled = false;
        world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(entity).unwrap().0.clear();
        if !charged {
            world.ecs.get::<&mut sim_core::sim::components::TorpedoDefense>(entity).unwrap().range = Fp::ZERO;
        }
        let sub = spawn(&mut world, "t1_attack_sub", Team::Red, point(2_350, 1_000));
        let full = world.unit_health(destroyer).unwrap();
        let (mut decoys_seen, mut fired, mut landed) = (false, false, false);
        // Until the first torpedo has struck something: the charge is ready for it, not the next.
        for _ in 0..200 {
            world.advance_tick(&[]);
            decoys_seen |= !world.snapshot().decoys.is_empty();
            let in_flight = world.snapshot().projectiles.iter().any(|projectile| projectile.source == sub);
            fired |= in_flight;
            if fired && !in_flight {
                landed = true;
                break;
            }
        }
        assert!(landed, "the submarine's first torpedo never landed");
        let health = world.unit_health(destroyer).unwrap();
        if charged {
            assert!(decoys_seen, "no decoy was dropped");
            assert_eq!(health, full, "a torpedo reached the destroyer past its charge");
        } else {
            assert!(!decoys_seen, "a decoy with the charge off");
            assert!(health < full, "with its charge off, the torpedoes should hit the destroyer");
        }
    }
}

/// A torpedo leaves at about a ship's speed, a third of its top speed, gathers speed to it over two
/// seconds, as the inspiration's do, and steers all the way (2026-11-25): it catches a frigate, the
/// fastest ship, sailing straight away at full speed from the edge of a submarine's range.
#[test]
fn a_torpedo_speeds_up_after_launch_and_runs_down_a_fleeing_frigate() {
    let mut world = lake_world();
    let sub = spawn(&mut world, "t1_attack_sub", Team::Red, point(1_800, 600));
    let frigate = spawn(&mut world, "t1_frigate", Team::Blue, point(1_800, 900));
    for id in [sub, frigate] {
        world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(id).unwrap()).unwrap().enabled = false;
    }
    let def = world.blueprints.get(world.blueprints.id("t1_attack_sub"));
    let (top, range) = (def.weapon.unwrap().projectile_speed.to_num::<f64>(), def.weapon.unwrap().range.to_num::<f64>());
    world.advance_tick(&[SimCommand::Move { units: vec![frigate], goal: point(1_800, 4_900) }]);
    // At full speed, and just inside the submarine's range, before it may fire.
    let gap = |world: &SimWorld| world.unit_position(frigate).unwrap().xy().distance_squared(&world.unit_position(sub).unwrap().xy()).to_num::<f64>().sqrt();
    while gap(&world) < range - 40.0 {
        world.advance_tick(&[]);
    }
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(sub).unwrap()).unwrap().enabled = true;
    let full = world.unit_health(frigate).unwrap();
    let mut first: Option<(SimId, Vec<f64>, (f64, f64))> = None;
    for _ in 0..200 {
        world.advance_tick(&[]);
        if let Some((id, speeds, last)) = &mut first {
            if let Some(&(_, entity)) = world.projectiles.iter().find(|(other, _)| other == id) {
                let at = world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0;
                let (x, y) = (at.x.to_num::<f64>(), at.y.to_num::<f64>());
                speeds.push(((x - last.0).powi(2) + (y - last.1).powi(2)).sqrt());
                *last = (x, y);
            }
        } else if let Some(&(id, entity)) = world.projectiles.iter().find(|&&(_, entity)| world.ecs.get::<&sim_core::sim::components::Homing>(entity).is_ok_and(|homing| homing.underwater)) {
            let at = world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0;
            first = Some((id, Vec::new(), (at.x.to_num::<f64>(), at.y.to_num::<f64>())));
        }
    }
    let (_, speeds, _) = first.expect("the submarine fired no torpedo");
    assert!(speeds.len() > 22, "the torpedo ran only {} ticks", speeds.len());
    assert!(speeds[0] < top * 0.6, "it left at {:.1}, near its top speed {top}", speeds[0]);
    assert!(speeds[10] < top - 1.0, "a second on, it already ran at {:.1}, its top speed: {speeds:.1?}", speeds[10]);
    assert!((speeds[20] - top).abs() < 0.5, "two seconds on, it ran at {:.1}, not {top}: {speeds:.1?}", speeds[20]);
    assert!(world.unit_health(frigate).unwrap() < full, "the torpedoes never caught the frigate");
}

/// A torpedo bomber's torpedo homes from the bomber straight down onto its ship, closing on it every
/// tick, and does not fall into the water to run in from there (the user's call, 2026-11-25: a
/// fall from the bomber's height carried it past the ship).
#[test]
fn a_torpedo_bombers_torpedo_comes_down_on_its_ship() {
    let mut world = lake_world();
    let destroyer = spawn(&mut world, "t2_destroyer", Team::Red, point(2_000, 1_000));
    let entity = world.unit_entity(destroyer).unwrap();
    world.ecs.get::<&mut sim_core::sim::components::ExtraWeapons>(entity).unwrap().0.clear();
    world.ecs.get::<&mut sim_core::sim::components::TorpedoDefense>(entity).unwrap().range = Fp::ZERO;
    let bomber = spawn(&mut world, "t2_torpedo_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: destroyer }]);
    let full = world.unit_health(destroyer).unwrap();
    let mut first: Option<SimId> = None;
    let mut gaps: Vec<f64> = Vec::new();
    for _ in 0..600 {
        world.advance_tick(&[]);
        if first.is_none() {
            first = world.projectiles.iter().find(|&&(_, entity)| world.ecs.get::<&sim_core::sim::components::Homing>(entity).is_ok_and(|homing| homing.underwater)).map(|&(id, _)| id);
        }
        let Some(id) = first else { continue };
        let Some(&(_, entity)) = world.projectiles.iter().find(|(other, _)| *other == id) else { break };
        let at = world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0;
        let ship = world.unit_position(destroyer).unwrap();
        gaps.push(at.distance_squared(&ship).to_num::<f64>().sqrt());
    }
    assert!(gaps.len() > 2, "no torpedo was dropped");
    assert!(gaps.windows(2).all(|pair| pair[1] < pair[0]), "it did not close on the ship every tick: {gaps:.0?}");
    assert!(world.unit_health(destroyer).unwrap() < full, "the torpedo never hit");
}

/// A bomb dropped on a ship bursts on the water's surface, and does not sink through it to the
/// sea floor to burst there (the user's call, 2026-11-27). Torpedoes still run under the water.
#[test]
fn a_bomb_bursts_on_the_waters_surface() {
    let mut world = lake_world();
    let frigate = spawn(&mut world, "t1_frigate", Team::Red, point(2_000, 1_000));
    let bomber = spawn(&mut world, "t1_bomber", Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Attack { units: vec![bomber], target: frigate }]);
    let full = world.unit_health(frigate).unwrap();
    let water = world.terrain.water_level();
    let (mut bombs, mut lowest) = (0usize, Fp::MAX);
    for _ in 0..900 {
        world.advance_tick(&[]);
        for &(_, entity) in &world.projectiles {
            if world.ecs.get::<&sim_core::sim::components::Falling>(entity).is_err() {
                continue;
            }
            bombs += 1;
            lowest = lowest.min(world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.z);
        }
        if world.unit_health(frigate).is_none_or(|health| health < full) && bombs > 0 && world.projectiles.is_empty() {
            break;
        }
    }
    assert!(bombs > 0, "the bomber dropped no bombs");
    assert!(lowest >= water - Fp::ONE, "a bomb sank to {lowest}, below the water at {water}");
    assert!(world.unit_health(frigate).is_none_or(|health| health < full), "the bombs never hurt the frigate");
}

fn assist_targets(world: &SimWorld, id: SimId) -> Vec<SimId> {
    let builder = world.ecs.get::<&sim_core::sim::components::Builder>(world.unit_entity(id).unwrap()).unwrap();
    builder.tasks.iter().filter_map(|task| match task {
        sim_core::sim::components::BuildTask::Assist { target } => Some(*target),
        _ => None,
    }).collect()
}

fn units_of(world: &SimWorld, blueprint: sim_core::sim::blueprints::BlueprintId) -> Vec<SimId> {
    world.units.iter().filter(|unit| world.ecs.get::<&Blueprinted>(unit.1).is_ok_and(|bp| bp.0 == blueprint)).map(|unit| unit.0).collect()
}

/// A naval factory that builds a Strategic Missile Submarine launches it like any other ship,
/// and stays a naval factory. The submarine counts as a factory, as it builds its own missiles,
/// and finishing one was once taken for an upgrade: the dock turned into the submarine, and
/// the engineers helping it went on helping the "submarine" (Cody's playtest, 2026-12-07).
#[test]
fn a_naval_factory_that_builds_a_missile_sub_stays_a_factory_and_keeps_its_helpers() {
    let mut world = lake_world();
    let dock = world.blueprints.id("naval_factory_t3");
    let factory = world.spawn_finished_structure(dock, Team::Blue, 75, 50).expect("on deep water");
    // 26,322 build time would take the dock's own build power minutes; here it builds fast.
    world.ecs.get::<&mut sim_core::sim::components::Factory>(world.unit_entity(factory).unwrap()).unwrap().power = fp_int(1_000);
    let engineers: Vec<SimId> = (0..4).map(|n| spawn(&mut world, "t1_engineer", Team::Blue, point(1_250, 900 + 40 * n))).collect();
    let sub_key = world.blueprints.id("t3_missile_sub");
    let frigate = world.blueprints.id("t1_frigate");
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: sub_key, count: 1 }]);
    world.advance_tick(&[SimCommand::Assist { units: engineers.clone(), target: factory }]);
    let built = (0..3_000).any(|_| {
        world.advance_tick(&[]);
        !units_of(&world, sub_key).is_empty()
    });
    assert!(built, "the dock should build the submarine");
    let entity = world.unit_entity(factory).expect("the factory is still there");
    assert_eq!(world.ecs.get::<&Blueprinted>(entity).unwrap().0, dock, "and still a naval factory");
    let sub = units_of(&world, sub_key);
    assert_eq!(sub.len(), 1, "one submarine, a unit of its own");
    assert_ne!(sub[0], factory);
    // It slips out of the dock under the water.
    let sub_entity = world.unit_entity(sub[0]).unwrap();
    assert!(world.ecs.get::<&LeavingFactory>(sub_entity).is_ok(), "it leaves the dock");
    for _ in 0..200 {
        let (z, radius) = (world.unit_position(sub[0]).unwrap().z, world.blueprints.get(sub_key).radius);
        assert!(z + radius <= world.terrain.water_level() + radius / 2 && world.surfaced.binary_search(&sub[0]).is_err(), "submerged as it leaves");
        if world.ecs.get::<&LeavingFactory>(sub_entity).is_err() {
            break;
        }
        world.advance_tick(&[]);
    }
    assert_eq!(units_of(&world, dock), vec![factory], "the dock is not lost or replaced");
    let max = world.ecs.get::<&sim_core::sim::components::Health>(entity).unwrap().max;
    assert_eq!(max, world.blueprints.get(dock).health, "with the dock's health, not the submarine's");
    for &engineer in &engineers {
        assert_eq!(assist_targets(&world, engineer), vec![factory], "engineers keep helping the factory");
    }
    // It goes on building, and its helpers go on helping: a frigate comes out sooner with them.
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: frigate, count: 1 }]);
    let frigate_built = (0..400).any(|_| {
        world.advance_tick(&[]);
        !units_of(&world, frigate).is_empty()
    });
    assert!(frigate_built, "the dock builds again after the submarine");
    for &engineer in &engineers {
        assert_eq!(assist_targets(&world, engineer), vec![factory]);
    }
    // When the factory is destroyed, its helpers drop the order.
    world.advance_tick(&[SimCommand::SelfDestruct { units: vec![factory] }]);
    run_ticks(&mut world, sim_core::sim::enhancements::SELF_DESTRUCT_TICKS + 10);
    assert!(world.unit_entity(factory).is_none(), "the factory is gone");
    for &engineer in &engineers {
        assert!(assist_targets(&world, engineer).is_empty(), "an engineer still helps a destroyed factory");
    }
}

/// No factory structure builds a unit it would take for an upgrade of itself: everything a
/// factory makes that counts as a factory but is not a structure (the missile submarine) is
/// launched, and every factory structure it makes is its own upgrade.
#[test]
fn only_a_factorys_own_upgrade_is_an_upgrade() {
    let db = sim_core::sim::blueprints::BlueprintDb::standard();
    for maker in db.iter().filter(|def| def.is_factory() && def.is_structure()) {
        for &item in &maker.builds {
            let made = db.get(item);
            if made.is_factory_upgrade() {
                assert_eq!(maker.upgrades_to, Some(item), "{} builds {}, which would replace it", maker.key, made.key);
            }
        }
    }
    assert!(!db.get(db.id("t3_missile_sub")).is_factory_upgrade());
}

/// Every factory makes the engineers of its tier, just as a land factory does (Cody,
/// 2026-12-07): the same cost and build time, finished on the same tick. Engineers hover, so one
/// made in a dock rolls out of the slip onto the water and drives ashore to its rally point.
#[test]
fn naval_and_air_factories_build_engineers_as_land_factories_do() {
    let mut world = lake_world();
    let engineer = world.blueprints.id("t1_engineer");
    let naval = world.spawn_finished_structure(world.blueprints.id("naval_factory"), Team::Blue, 75, 50).expect("on deep water");
    let land = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 30, 150).expect("on land");
    let air = world.spawn_finished_structure(world.blueprints.id("air_factory"), Team::Blue, 30, 200).expect("on land");
    // Ashore, west of the lake.
    let rally = point(1_000, 1_000);
    let mass_before = world.economies[0].mass;
    world.advance_tick(&[
        SimCommand::SetRally { factory: naval, point: rally },
        SimCommand::QueueUnit { factory: naval, blueprint: engineer, count: 1 },
        SimCommand::QueueUnit { factory: land, blueprint: engineer, count: 1 },
        SimCommand::QueueUnit { factory: air, blueprint: engineer, count: 1 },
    ]);
    // A T1 factory cannot make a T2 engineer, whichever kind it is.
    let t2 = world.blueprints.id("t2_engineer");
    world.advance_tick(&[SimCommand::QueueUnit { factory: naval, blueprint: t2, count: 1 }, SimCommand::QueueUnit { factory: air, blueprint: t2, count: 1 }]);
    let engineers = |world: &SimWorld| -> Vec<SimId> {
        world.units.iter().filter(|unit| world.ecs.get::<&Blueprinted>(unit.1).is_ok_and(|bp| bp.0 == engineer)).map(|unit| unit.0).collect()
    };
    let counts: Vec<usize> = (0..400)
        .map(|_| {
            world.advance_tick(&[]);
            engineers(&world).len()
        })
        .collect();
    assert_eq!(counts.last(), Some(&3), "each factory made its engineer");
    assert!(counts.iter().all(|&count| count == 0 || count == 3), "all three on the same tick: {counts:?}");
    let made = engineers(&world);
    let spent = mass_before - world.economies[0].mass;
    let cost = world.blueprints.get(engineer).mass * 3;
    assert!((spent - cost).abs() < Res::from_num(0.01), "each at the same price, and no T2 engineer started: {spent} for {cost}");
    // The one from the dock rolls out over the water and reaches the shore.
    let center = world.unit_position(naval).unwrap().xy();
    let from_dock = *made.iter().min_by_key(|&&id| distance(&world, id, center)).unwrap();
    let ashore = (0..1_200).any(|_| {
        world.advance_tick(&[]);
        distance(&world, from_dock, rally) < 60
    });
    assert!(ashore, "the engineer from the dock never reached its rally point ashore");
    assert!(world.terrain.is_passable(world.unit_position(from_dock).unwrap().xy()), "on dry land");
}
