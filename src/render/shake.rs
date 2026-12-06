//! The view shaking as the heaviest guns go off nearby: the Heavy Artillery Installation, felt
//! only zoomed in and close to it, so that it adds weight up close and never jars the player
//! watching the whole battle. Presentation only: read from the snapshots, never written back.

use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::world::{ProjectileKind, SimSnapshot};

/// The guns that shake the view.
const SHAKERS: [&str; 1] = ["t3_artillery"];
/// Felt in full zoomed in up to the first of these (`Camera::zoom_from_closest`), not at all by
/// the second: about where the fighting stops being heard.
const FULL_ZOOM: f64 = 0.15;
const NO_ZOOM: f64 = 0.3;
/// Felt in full within the first of these distances from the middle of the view, in world
/// units, not at all past the second.
const FULL_REACH: f64 = 400.0;
const NO_REACH: f64 = 1_500.0;

/// How hard the view should shake for the guns fired since `previous`, from 0 to 1: the
/// nearest gun's, by how close it is to `focus`, the middle of the view, and by how far in the
/// camera is, `zoom` from 0, as close as allowed, to 1.
pub fn artillery_jolt(previous: &SimSnapshot, current: &SimSnapshot, blueprints: &BlueprintDb, focus: [f64; 2], zoom: f64) -> f64 {
    let zoomed = ((NO_ZOOM - zoom) / (NO_ZOOM - FULL_ZOOM)).clamp(0.0, 1.0);
    if zoomed <= 0.0 || current.tick == previous.tick {
        return 0.0;
    }
    let shaker = |source| {
        current.units.binary_search_by_key(&source, |unit| unit.id).ok().is_some_and(|index| {
            let blueprint = current.units[index].blueprint;
            blueprint != u16::MAX && SHAKERS.contains(&blueprints.get(BlueprintId(blueprint)).key.as_str())
        })
    };
    current
        .projectiles
        .iter()
        .filter(|projectile| projectile.kind == ProjectileKind::Shell && previous.projectiles.binary_search_by_key(&projectile.id, |seen| seen.id).is_err())
        .filter_map(|projectile| projectile.from.filter(|_| shaker(projectile.source)))
        .map(|[x, y, _]| {
            let distance = (f64::from(x) / 4096.0 - focus[0]).hypot(f64::from(y) / 4096.0 - focus[1]);
            ((NO_REACH - distance) / (NO_REACH - FULL_REACH)).clamp(0.0, 1.0)
        })
        .fold(0.0, f64::max)
        * zoomed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::components::Team;
    use crate::sim::playtest_scenarios;
    use crate::sim::scenario::MapSource;
    use std::sync::Arc;

    /// The Heavy Artillery Installation's first shot shakes the view zoomed in beside it, less
    /// further off, and not at all zoomed out or across the map.
    #[test]
    fn the_heavy_artillery_shakes_the_view_only_up_close() {
        let scenario = playtest_scenarios::find("t3_artillery_installations_against_a_base").expect("the scenario");
        let built = MapSource::Scenario(Arc::new(scenario)).scenario(1).with_fog_of_war(false);
        let mut world = built.world;
        let blueprints = world.blueprints.clone();
        world.advance_tick(&built.opening_commands);
        let mut previous = world.snapshot();
        for _ in 0..400 {
            world.advance_tick(&[]);
            let current = world.snapshot();
            let fired = current.projectiles.iter().find(|projectile| projectile.from.is_some() && projectile.team == Team::Blue);
            if let Some(shot) = fired {
                let [x, y, _] = shot.from.expect("fired");
                let at = [f64::from(x) / 4096.0, f64::from(y) / 4096.0];
                let jolt = |focus: [f64; 2], zoom| artillery_jolt(&previous, &current, &blueprints, focus, zoom);
                assert!((jolt(at, 0.05) - 1.0).abs() < 1e-9, "beside it, zoomed in");
                let off = jolt([at[0] + 900.0, at[1]], 0.05);
                assert!(off > 0.0 && off < 1.0, "a little further off, less: {off}");
                assert_eq!(jolt(at, 0.6), 0.0, "zoomed out");
                assert_eq!(jolt([at[0] + 3_000.0, at[1]], 0.05), 0.0, "across the map");
                assert_eq!(artillery_jolt(&current, &current, &blueprints, at, 0.05), 0.0, "once");
                return;
            }
            previous = current;
        }
        panic!("no shot in 40 seconds");
    }
}
