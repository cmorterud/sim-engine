//! Finishes the website for publishing, after `trunk build` has written it to a folder (`dist`):
//! fills the landing page's site placeholders from `data/site.toml`, writes the unit database
//! and the playtest scenarios as plain pages in their own folders (`units/`, `scenarios/`), so
//! search engines read them without running the game, and writes `sitemap.xml` and `robots.txt`.
//!
//! `cargo run --example site -- dist [last-modified date, as 2026-12-06]`
use std::path::PathBuf;

use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::site::{into_folder, site};

/// The site's pages, for the sitemap, relative to its address.
const PAGES: [&str; 3] = ["", "units/", "scenarios/"];

fn main() {
    let mut args = std::env::args().skip(1);
    let dist = PathBuf::from(args.next().expect("the built site's folder, as dist"));
    let last_modified = args.next();
    let site = site();

    let landing = dist.join("index.html");
    let html = std::fs::read_to_string(&landing).expect("the built site has index.html");
    let db = BlueprintDb::standard();
    let filled = site.fill_landing(&html);
    assert!(filled.contains("rel=\"canonical\""), "index.html has no <!--__SITE_HEAD__--> to fill");
    // The unit data this build plays, so the replay vault can mark replays it no longer plays.
    assert!(filled.contains("__UNITS_HASH__"), "index.html has no __UNITS_HASH__ to fill");
    let filled = filled.replace("__UNITS_HASH__", &sim_engine::replay_vault::units_hex(db.content_hash()));
    std::fs::write(&landing, filled).expect("index.html saves");

    let pages = [
        ("units", sim_engine::unit_database::page(&db)),
        ("scenarios", sim_engine::scenario_page::page(&sim_engine::sim::playtest_scenarios::all(), &db)),
    ];
    for (folder, page) in pages {
        let folder = dist.join(folder);
        std::fs::create_dir_all(&folder).expect("page folder can be made");
        std::fs::write(folder.join("index.html"), into_folder(&page)).expect("page saves");
    }

    std::fs::write(dist.join("sitemap.xml"), site.sitemap(&PAGES, last_modified.as_deref())).expect("sitemap saves");
    std::fs::write(dist.join("robots.txt"), site.robots()).expect("robots.txt saves");
    println!("{} finished in {}: landing page filled, units/, scenarios/, sitemap.xml, robots.txt", site.name, dist.display());
}
