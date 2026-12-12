//! The playtest scenarios page (`?scenarios`, linked from the landing page): every scenario in
//! `data/scenarios.toml`, filed by theme, as a compact list to search and filter, each row with
//! its match-up and a Play button, opening to what it shows and what to try, each side's units
//! with their materiel, reach, and sight, and links to play it with fog of war on or off. Stars
//! and recently played scenarios are kept in the browser. The game writes it in the browser from
//! the scenarios and blueprints built into it, the ones it plays, so the page always says what
//! the game does.

use std::fmt::Write as _;

use crate::balance::{cost_at, TARGETS};
use crate::math::fp::Fp;
use crate::sim::blueprints::{BlueprintDb, UnitClass};
use crate::sim::grounds::Ground;
use crate::sim::playtest_scenarios::{Group, PlaytestScenario, Theme};
use crate::unit_database::{escape, number, seconds};

/// The page's own look, the game's dark panels and blue accent, kept apart from the unit
/// database's so either can change alone.
const STYLE: &str = r#"
:root { color-scheme: dark; --bg: #05060a; --panel: #10131b; --panel-raised: #171b26; --line: #262c3a; --text: #c8ccd4; --text-strong: #eef0f4; --muted: #8a91a0; --accent: #3c78ff; --accent-strong: #5b8eff; --star: #ffc94d;
  --land: #8fbf6a; --air: #7fc4ff; --navy: #4f8dff; --coast: #4fc7b8; --defense: #e0a050; --nuclear: #ff6b5b; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--text); font: 15px/1.45 system-ui, sans-serif; }
a { color: var(--accent-strong); }
code { font-size: 13px; }
.page { max-width: 1240px; margin: 0 auto; padding: 20px 16px 64px; }
.top { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 16px; }
.top a.back { text-decoration: none; }
h1 { color: var(--text-strong); font-size: 28px; margin: 6px 0 2px; }
.lede { color: var(--muted); margin: 0 0 10px; max-width: 90ch; font-size: 14px; }
.lede summary { cursor: pointer; color: var(--accent-strong); }
.bar { position: sticky; top: 0; z-index: 2; background: var(--bg); padding: 10px 0 8px; border-bottom: 1px solid var(--line); display: grid; gap: 8px; }
.row1 { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; }
.search { position: relative; flex: 1 1 280px; max-width: 520px; }
.search input { width: 100%; font: inherit; font-size: 16px; color: var(--text-strong); background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 8px 40px 8px 12px; }
.search input:focus { outline: none; border-color: var(--accent); }
.search kbd { position: absolute; right: 10px; top: 50%; transform: translateY(-50%); color: var(--muted); border: 1px solid var(--line); border-radius: 4px; padding: 0 6px; font: 12px/18px system-ui; }
.chips { display: flex; flex-wrap: wrap; gap: 6px; }
.chips button { font: inherit; font-size: 13px; color: var(--text); background: var(--panel); border: 1px solid var(--line); border-radius: 999px; padding: 4px 12px; cursor: pointer; }
.chips button:hover { border-color: var(--muted); }
.chips button[aria-pressed="true"] { background: var(--accent); border-color: var(--accent); color: #fff; }
.chips button .n { opacity: .7; margin-left: 4px; font-variant-numeric: tabular-nums; }
.chips .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-right: 6px; vertical-align: 1px; }
.fog { display: inline-flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; cursor: pointer; user-select: none; }
.fog input { accent-color: var(--accent); width: 16px; height: 16px; }
.count { color: var(--muted); font-size: 13px; margin-left: auto; }
.quick { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 380px), 1fr)); gap: 10px; margin-top: 14px; }
.quick section { min-width: 0; background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; }
.quick h2 { font-size: 12px; text-transform: uppercase; letter-spacing: .08em; color: var(--muted); margin: 0 0 6px; }
.quick ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
.quick li { min-width: 0; display: flex; align-items: center; gap: 8px; }
.quick li a.t { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-strong); text-decoration: none; }
.quick li a.t:hover { text-decoration: underline; }
.theme { margin-top: 22px; }
.theme > header { display: flex; align-items: baseline; gap: 10px; flex-wrap: wrap; border-bottom: 1px solid var(--line); padding-bottom: 6px; margin-bottom: 6px; }
.theme h2 { color: var(--text-strong); font-size: 20px; margin: 0; }
.theme h2 .dot { display: inline-block; width: 10px; height: 10px; border-radius: 50%; margin-right: 8px; vertical-align: 2px; }
.theme header p { margin: 0; color: var(--muted); font-size: 13px; }
.list { display: grid; gap: 4px; }
.scenario { background: var(--panel); border: 1px solid var(--line); border-left: 3px solid var(--tc, var(--line)); border-radius: 8px; scroll-margin-top: 170px; }
.scenario:target, .scenario.hit { border-color: var(--accent-strong); }
.scenario > summary { list-style: none; display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 4px 10px; align-items: center; padding: 8px 10px; cursor: pointer; }
.scenario > summary::-webkit-details-marker { display: none; }
.scenario > summary:hover { background: var(--panel-raised); border-radius: 8px; }
.scenario > summary:focus-visible { outline: 2px solid var(--accent-strong); outline-offset: -2px; }
.star { font: 18px/1 system-ui; color: var(--muted); background: none; border: 0; padding: 2px 4px; cursor: pointer; }
.star[aria-pressed="true"] { color: var(--star); }
.star[hidden] { display: none; }
.name { min-width: 0; }
.name h3 { margin: 0; color: var(--text-strong); font-size: 15px; font-weight: 600; }
.name h3::after { content: " \25B8"; color: var(--muted); font-size: 12px; }
.scenario[open] .name h3::after { content: " \25BE"; }
.vs { color: var(--muted); font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.vs .b { color: #8fb0ff; }
.vs .r { color: #ff9c90; }
.tags { display: inline-flex; gap: 4px; margin-right: 6px; vertical-align: 1px; }
.tag { font-size: 11px; font-weight: 600; letter-spacing: .03em; border-radius: 4px; padding: 0 6px; background: var(--panel-raised); color: var(--muted); border: 1px solid var(--line); }
.tag.tier { color: var(--text-strong); }
.tag.tested { color: #b9d36a; border-color: #3b4524; }
.go { display: flex; gap: 6px; align-items: center; }
.go a { text-decoration: none; font-weight: 600; font-size: 14px; border-radius: 7px; padding: 6px 14px; white-space: nowrap; }
.go a.primary { background: var(--accent); color: #fff; }
.go a.primary:hover { background: var(--accent-strong); }
.go a.alt { font-size: 12px; font-weight: 500; color: var(--muted); padding: 6px 4px; }
.go a:focus-visible { outline: 2px solid var(--text-strong); outline-offset: 2px; }
.more { padding: 2px 14px 14px 44px; }
.more p { margin: 6px 0; max-width: 90ch; }
.try { color: var(--text-strong); }
.try b, .ground b, .target b { color: var(--muted); font-weight: 600; }
.ground, .target { color: var(--muted); font-size: 14px; }
.sides { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr)); gap: 12px; margin: 12px 0; }
.side { background: var(--panel-raised); border-radius: 8px; padding: 10px 12px; }
.side h4 { margin: 0 0 6px; font-size: 13px; text-transform: uppercase; letter-spacing: .08em; }
.side.blue h4 { color: #6f9bff; }
.side.red h4 { color: #ff7a6b; }
.side ul { list-style: none; margin: 0; padding: 0; }
.side li { padding: 5px 0; border-top: 1px solid var(--line); }
.side li:first-child { border-top: 0; }
.side .what { color: var(--text-strong); }
.side .numbers { color: var(--muted); font-size: 13px; font-variant-numeric: tabular-nums; }
.side .total { margin-top: 6px; color: var(--muted); font-size: 13px; }
.play { display: flex; flex-wrap: wrap; gap: 8px; }
.play a { display: inline-block; text-decoration: none; font-weight: 600; border-radius: 8px; padding: 8px 16px; border: 1px solid var(--accent); }
.play a.primary { background: var(--accent); color: #fff; }
.play a.secondary { color: var(--accent-strong); }
.none { display: none; color: var(--muted); padding: 40px 0; text-align: center; }
.none.shown { display: block; }
mark { background: #3c78ff55; color: inherit; border-radius: 2px; }
@media (max-width: 700px) {
  .scenario > summary { grid-template-columns: auto minmax(0, 1fr); }
  .go { grid-column: 2; }
  .vs { white-space: normal; }
  .more { padding-left: 14px; }
  .count { margin-left: 0; }
}
"#;

/// What the page does with a script: searching, filtering, stars, recently played, the fog
/// switch, and opening the scenario an address names. Without it, every scenario is listed.
const SCRIPT: &str = r##"
(() => {
  const store = {
    get(key, fallback) { try { return JSON.parse(localStorage.getItem('scenarios.' + key)) ?? fallback; } catch { return fallback; } },
    set(key, value) { try { localStorage.setItem('scenarios.' + key, JSON.stringify(value)); } catch {} },
  };
  const rows = [...document.querySelectorAll('.scenario')];
  const byId = new Map(rows.map(row => [row.id, row]));
  const search = document.getElementById('q');
  const count = document.getElementById('count');
  const none = document.getElementById('none');
  const fog = document.getElementById('fog');
  let themes = new Set(), tiers = new Set(), starredOnly = false;
  let stars = new Set(store.get('stars', []).filter(id => byId.has(id)));
  let recent = store.get('recent', []).filter(id => byId.has(id));

  fog.checked = store.get('fog', true);
  const playHref = (id, on) => '?scenario=' + id + '&fog=' + (on ? 'on' : 'off');
  const syncFog = () => {
    store.set('fog', fog.checked);
    for (const row of rows) {
      row.querySelector('.go a.primary').href = playHref(row.id, fog.checked);
      row.querySelector('.go a.alt').href = playHref(row.id, !fog.checked);
      row.querySelector('.go a.alt').textContent = fog.checked ? 'no fog' : 'with fog';
    }
    renderQuick();
  };

  const remember = id => {
    recent = [id, ...recent.filter(other => other !== id)].slice(0, 6);
    store.set('recent', recent);
  };
  document.addEventListener('click', event => {
    const link = event.target.closest('a[href*="?scenario="]');
    if (link) remember(new URLSearchParams(link.search).get('scenario'));
  });

  const quickItem = id => {
    const row = byId.get(id);
    const title = row.dataset.title;
    return '<li><span class="tag tier">T' + row.dataset.tier + '</span><a class="t" href="#' + id + '" title="' + title + '">' + title + '</a>'
      + '<span class="go"><a class="primary" href="' + playHref(id, fog.checked) + '">Play</a></span></li>';
  };
  const renderQuick = () => {
    const box = document.getElementById('quick');
    const parts = [];
    if (recent.length) parts.push('<section><h2>Recently played</h2><ol>' + recent.map(quickItem).join('') + '</ol></section>');
    if (stars.size) parts.push('<section><h2>Starred</h2><ol>' + [...stars].map(quickItem).join('') + '</ol></section>');
    box.innerHTML = parts.join('');
    box.hidden = parts.length === 0;
  };

  const words = text => text.toLowerCase().split(/\s+/).filter(Boolean);
  const apply = () => {
    const wanted = words(search.value);
    let shown = 0;
    for (const row of rows) {
      const text = row.dataset.search;
      const ok = (!themes.size || themes.has(row.dataset.theme))
        && (!tiers.size || tiers.has(row.dataset.tier))
        && (!starredOnly || stars.has(row.id))
        && wanted.every(word => text.includes(word));
      row.hidden = !ok;
      if (ok) shown++;
    }
    for (const section of document.querySelectorAll('.theme')) {
      section.hidden = !section.querySelector('.scenario:not([hidden])');
    }
    count.textContent = shown === rows.length ? rows.length + ' scenarios' : shown + ' of ' + rows.length + ' scenarios';
    none.classList.toggle('shown', shown === 0);
  };

  const chips = (selector, set, after) => {
    for (const chip of document.querySelectorAll(selector)) {
      chip.addEventListener('click', () => {
        const key = chip.dataset.key;
        if (key === 'all') {
          set.clear();
        } else if (set.has(key)) {
          set.delete(key);
        } else {
          set.add(key);
        }
        for (const other of document.querySelectorAll(selector)) {
          other.setAttribute('aria-pressed', String(other.dataset.key === 'all' ? set.size === 0 : set.has(other.dataset.key)));
        }
        if (after) after();
        apply();
      });
    }
  };
  chips('#themes button', themes);
  chips('#tiers button', tiers);
  const starChip = document.getElementById('starred');
  starChip.addEventListener('click', () => {
    starredOnly = !starredOnly;
    starChip.setAttribute('aria-pressed', String(starredOnly));
    apply();
  });

  for (const row of rows) {
    const star = row.querySelector('.star');
    star.hidden = false;
    star.setAttribute('aria-pressed', String(stars.has(row.id)));
    star.addEventListener('click', event => {
      event.preventDefault();
      event.stopPropagation();
      if (stars.has(row.id)) stars.delete(row.id); else stars.add(row.id);
      store.set('stars', [...stars]);
      star.setAttribute('aria-pressed', String(stars.has(row.id)));
      renderQuick();
      if (starredOnly) apply();
    });
  }

  search.addEventListener('input', apply);
  search.addEventListener('keydown', event => {
    if (event.key === 'Escape') {
      search.value = '';
      apply();
    } else if (event.key === 'Enter') {
      const first = rows.find(row => !row.hidden);
      if (first) {
        remember(first.id);
        location.href = playHref(first.id, fog.checked);
      }
    }
  });
  document.addEventListener('keydown', event => {
    if (event.key === '/' && document.activeElement !== search) {
      event.preventDefault();
      search.focus();
      search.select();
    }
  });
  fog.addEventListener('change', syncFog);

  const openNamed = () => {
    const row = byId.get(decodeURIComponent(location.hash.slice(1)));
    if (!row) return;
    row.hidden = false;
    row.closest('.theme').hidden = false;
    row.open = true;
    row.scrollIntoView({ block: 'start' });
  };
  window.addEventListener('hashchange', openNamed);

  document.getElementById('tools').hidden = false;
  syncFog();
  apply();
  openNamed();
})();
"##;

/// A ground's short name, for a row's tag.
const fn ground_tag(ground: Ground) -> &'static str {
    match ground {
        Ground::Land => "Land",
        Ground::Water => "Sea",
        Ground::Shore => "Shore",
        Ground::Hills => "Hills",
    }
}

/// A side's units in a few words: "16× Mobile Heavy Artillery, Land Scout".
fn line_up(db: &BlueprintDb, groups: &[Group]) -> String {
    let mut parts: Vec<(String, u32)> = Vec::new();
    for group in groups {
        let name = db.get(db.id(&group.unit)).name.clone();
        match parts.iter_mut().find(|(other, _)| *other == name) {
            Some((_, count)) => *count += group.count,
            None => parts.push((name, group.count)),
        }
    }
    parts.iter().map(|(name, count)| if *count > 1 { format!("{count}&times; {}", escape(name)) } else { escape(name) }).collect::<Vec<_>>().join(", ")
}

/// Everything a search should find a scenario by: its words, its units' names and keys, its
/// theme, ground, tier, and target.
fn search_text(db: &BlueprintDb, scenario: &PlaytestScenario, tier: u8) -> String {
    let mut text = vec![scenario.id.clone(), scenario.title.clone(), scenario.shows.clone(), scenario.to_try.clone(), scenario.theme.key().to_string(), scenario.theme.name().to_string(), ground_tag(scenario.ground).to_string(), format!("t{tier}")];
    for group in scenario.blue.iter().chain(&scenario.red) {
        let unit = db.get(db.id(&group.unit));
        text.push(unit.name.clone());
        text.push(unit.key.replace('_', " "));
    }
    if let Some(target) = &scenario.target {
        text.push(target.clone());
    }
    text.join(" ").to_lowercase()
}

/// A group's materiel at a tier's prices, as the balance harness weighs a fight (`cost_at`):
/// energy valued at the tier's rate, so ships and aircraft, which spend far more energy for
/// their materiel than land units, are weighed as the harness weighs them. A silo's is with the
/// missiles it starts with, which cost far more than it does.
fn materiel(db: &BlueprintDb, group: &Group, tier: u8) -> f64 {
    let unit = db.get(db.id(&group.unit));
    let stocked = stocked(db, group).map_or(0.0, |(missile, stock)| cost_at(db.get(missile), tier) * f64::from(stock));
    cost_at(unit, tier) * f64::from(group.count) + stocked
}

/// What a silo's group starts with built, and how many: none for anything else.
fn stocked(db: &BlueprintDb, group: &Group) -> Option<(crate::sim::blueprints::BlueprintId, u32)> {
    let stock = group.stock.filter(|&stock| stock > 0)?;
    let missile = db.get(db.id(&group.unit)).builds.iter().copied().find(|&made| db.get(made).class == UnitClass::Ammo)?;
    Some((missile, stock))
}

/// A side's materiel at a tier's prices.
pub fn side_materiel(db: &BlueprintDb, groups: &[Group], tier: u8) -> f64 {
    groups.iter().map(|group| materiel(db, group, tier)).sum()
}

/// A target's value from data/balance_targets.toml, by its dotted path, as the file writes it.
pub fn target_value(path: &str) -> Option<String> {
    let table: toml::Table = TARGETS.parse().ok()?;
    let mut value = table.get(path.split('.').next()?)?;
    for key in path.split('.').skip(1) {
        value = value.get(key)?;
    }
    Some(match value {
        toml::Value::Array(items) => format!("[{}]", items.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    })
}

/// One group, with the numbers that matter in these fights.
fn group_item(out: &mut String, db: &BlueprintDb, group: &Group, red: bool, tier: u8) {
    let unit = db.get(db.id(&group.unit));
    let count = if unit.is_structure() { String::new() } else { format!("{} &times; ", group.count) };
    let order = match (red, unit.is_structure(), group.attacks()) {
        (false, ..) => "",
        (true, true, _) => " &middot; holds",
        (true, false, true) => " &middot; attacks at once",
        (true, false, false) => " &middot; holds its ground",
    };
    let mut numbers = vec![format!("{} materiel", number(materiel(db, group, tier), 0))];
    if let Some((missile, stock)) = stocked(db, group) {
        numbers.push(format!("{stock} {}s built, of {} it keeps", escape(&db.get(missile).name), unit.max_stock));
    }
    if let Some(weapon) = unit.weapon {
        numbers.push(format!("reach {}", number(weapon.range.to_num::<f64>(), 0)));
        if weapon.min_range > Fp::ZERO {
            numbers.push(format!("least {}", number(weapon.min_range.to_num::<f64>(), 0)));
        }
        if weapon.setup_ticks > 0 {
            numbers.push(format!("sets up in {}", seconds(weapon.setup_ticks)));
        }
    }
    numbers.push(format!("sight {}", number(unit.vision.to_num::<f64>(), 0)));
    if !unit.is_structure() {
        numbers.push(format!("speed {}", number(unit.speed.to_num::<f64>(), 1)));
    }
    let _ = write!(
        out,
        "<li><span class=\"what\">{count}<a href=\"?units#{}\">{}</a>{order}</span><br><span class=\"numbers\">{}</span></li>",
        escape(&unit.key),
        escape(&unit.name),
        numbers.join(" &middot; "),
    );
}

fn side(out: &mut String, db: &BlueprintDb, groups: &[Group], red: bool, tier: u8) {
    let (class, heading) = if red { ("red", "Red") } else { ("blue", "You, Blue") };
    let _ = write!(out, "<div class=\"side {class}\"><h4>{heading}</h4><ul>");
    for group in groups {
        group_item(out, db, group, red, tier);
    }
    let _ = write!(out, "</ul><p class=\"total\">{} materiel in all, at T{tier} prices</p></div>", number(side_materiel(db, groups, tier), 0));
}

/// One scenario: a row with its match-up and a Play button, opening to the rest.
fn scenario_row(out: &mut String, db: &BlueprintDb, scenario: &PlaytestScenario) {
    let id = escape(&scenario.id);
    let tier = scenario.tier(db);
    let theme = scenario.theme.key();
    let _ = write!(
        out,
        "<details class=\"scenario\" id=\"{id}\" style=\"--tc:var(--{theme})\" data-theme=\"{theme}\" data-tier=\"{tier}\" data-title=\"{}\" data-search=\"{}\">\n<summary>",
        escape(&scenario.title),
        escape(&search_text(db, scenario, tier)),
    );
    let _ = write!(out, "<button type=\"button\" class=\"star\" aria-pressed=\"false\" aria-label=\"Star {}\" title=\"Star it, to keep it at the top\" hidden>&#9733;</button>", escape(&scenario.title));
    let _ = write!(out, "<div class=\"name\"><h3>{}</h3><div class=\"vs\"><span class=\"tags\"><span class=\"tag tier\">T{tier}</span><span class=\"tag\">{}</span>", escape(&scenario.title), ground_tag(scenario.ground));
    if scenario.target.is_some() {
        out.push_str("<span class=\"tag tested\" title=\"A balance test checks this fight\">Tested</span>");
    }
    let _ = write!(out, "</span><span class=\"b\">{}</span> vs <span class=\"r\">{}</span></div></div>", line_up(db, &scenario.blue), line_up(db, &scenario.red));
    let _ = writeln!(out, "<div class=\"go\"><a class=\"primary\" href=\"?scenario={id}&amp;fog=on\">Play</a><a class=\"alt\" href=\"?scenario={id}&amp;fog=off\">no fog</a></div></summary>");
    let _ = writeln!(out, "<div class=\"more\">\n<p class=\"ground\"><b>Where:</b> on {}, at T{tier} prices.</p>\n<p>{}</p>\n<p class=\"try\"><b>Try:</b> {}</p>", escape(scenario.ground.name()), escape(&scenario.shows), escape(&scenario.to_try));
    if let Some(target) = &scenario.target {
        let value = target_value(target).unwrap_or_else(|| "missing".to_string());
        let _ = writeln!(out, "<p class=\"target\"><b>Balance target:</b> <code>{}</code> = <code>{}</code>, in data/balance_targets.toml</p>", escape(target), escape(&value));
    }
    out.push_str("<div class=\"sides\">");
    side(out, db, &scenario.blue, false, tier);
    side(out, db, &scenario.red, true, tier);
    out.push_str("</div>\n");
    let _ = writeln!(
        out,
        "<div class=\"play\"><a class=\"primary\" href=\"?scenario={id}&amp;fog=on\">Play with fog of war</a><a class=\"secondary\" href=\"?scenario={id}&amp;fog=off\">Play without fog of war</a></div>\n</div>\n</details>"
    );
}

/// The page, from the scenarios and the blueprints the game plays with.
pub fn page(scenarios: &[PlaytestScenario], db: &BlueprintDb) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let site = crate::site::site();
    let description = format!("{} small battles from {}'s balance tests to play in your browser: tanks against artillery, fleets against aircraft, sieges and more, filed by theme.", scenarios.len(), site.name);
    out.push_str(&site.head(&crate::site::PageMeta { path: "scenarios/", title: "Playtest scenarios", description: &description }));
    out.push_str("<link rel=\"icon\" type=\"image/png\" href=\"thumbnail.png\">\n");
    out.push_str("<!-- Written by the game from data/scenarios.toml and data/units.toml, by src/scenario_page.rs. -->\n");
    let _ = writeln!(out, "<style>{STYLE}</style>\n</head>\n<body>\n<div class=\"page\">");
    out.push_str("<div class=\"top\"><h1>Playtest scenarios</h1><a class=\"back\" href=\"./\">&larr; Back to the game</a></div>\n");
    out.push_str("<details class=\"lede\"><summary>The fights the balance harness measures, to play yourself. How they work</summary><p>Each is on flat open ground, open sea, or a shore, the sea in the west and land in the east, as it says. Materiel is valued as the harness values it, energy at the fight's tier's rate. You play Blue, in the west, with only the units listed: no commander, factories, or income. Red's units either attack at once or hold their ground. The bar at the top of the game shows how much of each side's materiel is left, weighted by health, as the harness scores a fight: with fog of war on, Red's is hidden. Reload the page to play a scenario again. <b>Tested</b> marks a fight a balance test checks.</p></details>\n");
    let tiers: std::collections::BTreeMap<u8, usize> = scenarios.iter().fold(Default::default(), |mut tiers, scenario| {
        *tiers.entry(scenario.tier(db)).or_default() += 1;
        tiers
    });
    out.push_str("<div class=\"bar\" id=\"tools\" hidden>\n<div class=\"row1\"><label class=\"search\"><input id=\"q\" type=\"search\" placeholder=\"Search scenarios, units, or ideas: torpedo, siege, commander...\" aria-label=\"Search scenarios\" autocomplete=\"off\"><kbd>/</kbd></label>");
    out.push_str("<div class=\"chips\" id=\"tiers\" role=\"group\" aria-label=\"Tier\"><button type=\"button\" data-key=\"all\" aria-pressed=\"true\">Any tier</button>");
    for (tier, count) in &tiers {
        let _ = write!(out, "<button type=\"button\" data-key=\"{tier}\" aria-pressed=\"false\">T{tier}<span class=\"n\">{count}</span></button>");
    }
    out.push_str("</div><label class=\"fog\" title=\"Whether the Play buttons start with fog of war\"><input type=\"checkbox\" id=\"fog\" checked> Fog of war</label><span class=\"count\" id=\"count\"></span></div>\n");
    let _ = write!(out, "<div class=\"chips\" id=\"themes\" role=\"group\" aria-label=\"Theme\"><button type=\"button\" data-key=\"all\" aria-pressed=\"true\">All<span class=\"n\">{}</span></button>", scenarios.len());
    for theme in Theme::ALL {
        let count = scenarios.iter().filter(|scenario| scenario.theme == theme).count();
        if count > 0 {
            let _ = write!(out, "<button type=\"button\" data-key=\"{0}\" aria-pressed=\"false\"><span class=\"dot\" style=\"background:var(--{0})\"></span>{1}<span class=\"n\">{count}</span></button>", theme.key(), theme.name());
        }
    }
    out.push_str("<button type=\"button\" id=\"starred\" aria-pressed=\"false\">&#9733; Starred</button></div>\n</div>\n");
    out.push_str("<div class=\"quick\" id=\"quick\" hidden></div>\n");
    for theme in Theme::ALL {
        let mine: Vec<&PlaytestScenario> = scenarios.iter().filter(|scenario| scenario.theme == theme).collect();
        if mine.is_empty() {
            continue;
        }
        let _ = writeln!(out, "<section class=\"theme\" id=\"theme-{0}\"><header><h2><span class=\"dot\" style=\"background:var(--{0})\"></span>{1}</h2><p>{2} &middot; {3}</p></header>\n<div class=\"list\">", theme.key(), theme.name(), mine.len(), theme.about());
        for scenario in mine {
            scenario_row(&mut out, db, scenario);
        }
        out.push_str("</div>\n</section>\n");
    }
    out.push_str("<p class=\"none\" id=\"none\">No scenario matches. Try fewer words, or clear the filters.</p>\n");
    let _ = writeln!(out, "</div>\n<script>{SCRIPT}</script>\n</body>\n</html>");
    out
}
