# The website and search engines

The site (https://calculusbelli.com/) is built by `trunk build` and finished for search engines
by `cargo run --example site -- dist`, both in the site build of `.github/workflows/ci.yml`, then
served by Cloudflare as the static assets of the Worker that also runs the online relay
(`server/wrangler.toml`). The old address, https://codymorterud.com/sim-engine/ (GitHub Pages),
sends every page on to the same page at the new one.

## The name, in one place

`data/site.toml` holds the game's name, the site's address, the search title's tagline, the
description search results and link previews show, and the structured data's details. Everything
on the web reads it:

- the landing page (`index.html`) has `__SITE_NAME__`, `__SITE_TITLE__` and `<!--__SITE_HEAD__-->`
  placeholders, filled when the site is published (a local `trunk serve` shows the game's
  name in their place);
- the unit database and scenarios pages put it in their titles, descriptions and cards;
- `examples/generate_social_assets.rs` draws it on the link preview picture.

To rename the game on the web: change `name` in `data/site.toml`, run
`cargo run --release --example generate_social_assets` for a new preview picture, and commit.
If the address changes too (a domain of its own), change `url`.

## What the published site has

- A search title, description, canonical address, Open Graph and Twitter card tags on every page.
- Structured data: the landing page describes the game (`VideoGame`, free, played in a browser)
  and the site; the other pages carry a breadcrumb back to it.
- `units/` and `scenarios/`: the unit database and playtest scenarios as plain HTML, the same pages
  the game writes at `?units` and `?scenarios`, so crawlers read every unit's numbers without
  running the game. The game-written pages name these as their canonical address.
- `sitemap.xml` (home, `units/`, `scenarios/`) and `robots.txt`, which crawlers read now that the
  site is the root of its own domain.
- The landing page shows without scripts; it is hidden only when the address starts a game.

## Steps only the owner can take

1. **Google Search Console**: add `calculusbelli.com` as a Domain property (verified by a DNS TXT
   record, which Cloudflare's DNS page adds), then under Sitemaps submit
   `https://calculusbelli.com/sitemap.xml`, and use URL Inspection on the home page to ask for
   indexing. Keep the old `codymorterud.com` property, if there is one, so Google sees the move.
2. **Bing Webmaster Tools**: import the property from Search Console (one click), which also
   covers DuckDuckGo and others that use Bing's index.
3. **The GitHub repository's About box**: set its website to `https://calculusbelli.com`.
4. **Links in**: link the game from codymorterud.com's home page, and share it where players are; links from other sites matter
   more than anything on the page.
5. **Check the cards** after a publish with a link preview checker (for example the Open Graph
   preview at opengraph.xyz) and Google's Rich Results Test.
