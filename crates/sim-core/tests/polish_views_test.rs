//! The polish views (data/polish_views.toml, `--polish`): each names a playtest scenario or a
//! bundled map that exists, and looks at a point on that map from a height the camera allows.

use std::collections::BTreeSet;

use sim_core::sim::playtest_scenarios::{self, MAP_UNITS};

#[derive(serde::Deserialize)]
struct View {
    name: String,
    scenario: Option<String>,
    map: Option<String>,
    tick: u32,
    frames: Option<u32>,
    every: Option<u32>,
    look_at: [f64; 3],
}

#[derive(serde::Deserialize)]
struct Views {
    view: Vec<View>,
}

#[test]
fn every_polish_view_looks_at_a_real_fight_or_map() {
    let views: Views = toml::from_str(include_str!("../../../data/polish_views.toml")).expect("data/polish_views.toml is valid");
    assert!(views.view.len() >= 5, "only {} views", views.view.len());
    let names: BTreeSet<&str> = views.view.iter().map(|view| view.name.as_str()).collect();
    assert_eq!(names.len(), views.view.len(), "view names repeat");
    for view in &views.view {
        let map_units = match (&view.scenario, &view.map) {
            (Some(id), None) => {
                assert!(playtest_scenarios::find(id).is_some(), "{}: no scenario {id}", view.name);
                MAP_UNITS
            }
            (None, Some(map)) => sim_core::sim::maps::bundled(map).unwrap_or_else(|| panic!("{}: no map {map}", view.name)).map_units,
            _ => panic!("{}: needs a scenario or a map, not both", view.name),
        };
        let [x, y, altitude] = view.look_at;
        let size = f64::from(map_units);
        assert!((0.0..size).contains(&x) && (0.0..size).contains(&y), "{} looks off its map at ({x}, {y})", view.name);
        // As high as the camera goes, which shows the whole map (camera.rs: 100,000 up for an
        // 81,920-unit map).
        let highest = size * 100_000.0 / 81_920.0;
        assert!((50.0..=highest).contains(&altitude), "{} looks from {altitude} up, outside the camera's 50 to {highest}", view.name);
        assert!(view.tick > 0, "{}: the first picture needs a tick to have played", view.name);
        assert!(view.frames.unwrap_or(1) >= 1 && view.every.unwrap_or(1) >= 1, "{}: frames and every are at least 1", view.name);
    }
}
