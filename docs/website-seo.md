# The website and search engines

The site (https://codymorterud.com/sim-engine/) is built by `trunk build` and finished for
search engines by `cargo run --example site -- dist`, both in the Pages build of
`.github/workflows/ci.yml`.

## The name, in one place

`data/site.toml` holds the game's name, the site's address, the search title's tagline, the
description search results and link previews show, and the structured data's details. Everything
on the web reads it:

- the landing page (`index.html`) has `__SITE_NAME__`, `__SITE_TITLE__` and `<!--__SITE_HEAD__-->`
  placeholders, filled when the site is published (a local `trunk serve` shows the repository's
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
- `sitemap.xml` (home, `units/`, `scenarios/`) and `robots.txt`.
- The landing page shows without scripts; it is hidden only when the address starts a game.

## Steps only the owner can take

1. **Google Search Console**: add `https://codymorterud.com/` as a Domain property (verified by a
   DNS TXT record at the domain's DNS host), then under Sitemaps submit
   `https://codymorterud.com/sim-engine/sitemap.xml`, and use URL Inspection on the home page to
   ask for indexing.
2. **Bing Webmaster Tools**: import the property from Search Console (one click), which also
   covers DuckDuckGo and others that use Bing's index.
3. **The domain's robots.txt**: crawlers read robots.txt only at a domain's root, so the one in
   `/sim-engine/` is not read while the site lives there. Add this line to
   `https://codymorterud.com/robots.txt` (the repository that publishes the domain's root):
   `Sitemap: https://codymorterud.com/sim-engine/sitemap.xml`
4. **Links in**: link the game from the domain's home page and from the GitHub repository's
   About box (website field), and share it where players are; links from other sites matter
   more than anything on the page.
5. **Check the cards** after a publish with a link preview checker (for example the Open Graph
   preview at opengraph.xyz) and Google's Rich Results Test.
