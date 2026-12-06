//! The website's identity (`data/site.toml`): the game's name, the site's address and how it is
//! described, kept in one place so that renaming the game on the web is one edit. From it come
//! every page's search title, description, canonical address, link preview (Open Graph and
//! Twitter cards) and structured data, the sitemap and robots.txt (`examples/site.rs`), and the
//! landing page's `__SITE_*__` placeholders, filled in when the site is published. See
//! docs/website-seo.md.
use std::fmt::Write as _;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::unit_database::escape;

/// The site's settings, as `data/site.toml` gives them.
#[derive(Debug, Clone, Deserialize)]
pub struct Site {
    pub name: String,
    /// The motto, shown beside the name.
    pub motto: String,
    /// The published site's address, ending in a slash.
    pub url: String,
    pub tagline: String,
    pub description: String,
    /// The link preview picture, relative to `url`.
    pub image: String,
    pub image_alt: String,
    pub author: String,
    pub author_url: String,
    pub source: String,
    pub license: String,
    pub genre: Vec<String>,
}

/// The site's settings, read once from `data/site.toml` as built into the game.
pub fn site() -> &'static Site {
    static SITE: OnceLock<Site> = OnceLock::new();
    SITE.get_or_init(|| toml::from_str(include_str!("../data/site.toml")).expect("data/site.toml parses"))
}

/// One page of the site, for its head: where it is (relative to the site's address, "" for the
/// landing page) and what search results and link previews say of it.
pub struct PageMeta<'a> {
    pub path: &'a str,
    /// The page's own title; the site's name follows it.
    pub title: &'a str,
    pub description: &'a str,
}

impl Site {
    /// The page's full address.
    pub fn address(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }

    /// The tags for a page's head: title, description, canonical address, link previews, and a
    /// breadcrumb trail back to the landing page as structured data.
    pub fn head(&self, page: &PageMeta) -> String {
        let title = format!("{} | {}", page.title, self.name);
        let address = self.address(page.path);
        let mut out = String::new();
        let _ = writeln!(out, "<title>{}</title>", escape(&title));
        out.push_str(&self.common_tags(&title, page.description, &address, "website"));
        let crumbs = format!(
            r#"{{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{{"@type":"ListItem","position":1,"name":{},"item":{}}},{{"@type":"ListItem","position":2,"name":{},"item":{}}}]}}"#,
            json(&self.name),
            json(&self.url),
            json(page.title),
            json(&address)
        );
        let _ = writeln!(out, "<script type=\"application/ld+json\">{crumbs}</script>");
        out
    }

    /// Description, canonical address, Open Graph and Twitter card tags.
    fn common_tags(&self, title: &str, description: &str, address: &str, kind: &str) -> String {
        let image = self.address(&self.image);
        let (title, description, address, image, alt, name) = (escape(title), escape(description), escape(address), escape(&image), escape(&self.image_alt), escape(&self.name));
        let mut out = String::new();
        let _ = writeln!(out, "<meta name=\"description\" content=\"{description}\">");
        let _ = writeln!(out, "<link rel=\"canonical\" href=\"{address}\">");
        let _ = writeln!(out, "<meta property=\"og:type\" content=\"{kind}\">");
        let _ = writeln!(out, "<meta property=\"og:site_name\" content=\"{name}\">");
        let _ = writeln!(out, "<meta property=\"og:url\" content=\"{address}\">");
        let _ = writeln!(out, "<meta property=\"og:title\" content=\"{title}\">");
        let _ = writeln!(out, "<meta property=\"og:description\" content=\"{description}\">");
        let _ = writeln!(out, "<meta property=\"og:image\" content=\"{image}\">");
        out.push_str("<meta property=\"og:image:width\" content=\"1200\">\n<meta property=\"og:image:height\" content=\"630\">\n");
        let _ = writeln!(out, "<meta property=\"og:image:alt\" content=\"{alt}\">");
        out.push_str("<meta name=\"twitter:card\" content=\"summary_large_image\">\n");
        let _ = writeln!(out, "<meta name=\"twitter:title\" content=\"{title}\">");
        let _ = writeln!(out, "<meta name=\"twitter:description\" content=\"{description}\">");
        let _ = writeln!(out, "<meta name=\"twitter:image\" content=\"{image}\">");
        let _ = writeln!(out, "<meta name=\"twitter:image:alt\" content=\"{alt}\">");
        out
    }

    /// The landing page's structured data: the game, playable free in a browser, and the site.
    pub fn game_json_ld(&self) -> String {
        let genre: Vec<String> = self.genre.iter().map(|genre| json(genre)).collect();
        format!(
            concat!(
                r#"{{"@context":"https://schema.org","@graph":["#,
                r#"{{"@type":"WebSite","@id":{url_id},"url":{url},"name":{name},"description":{description},"inLanguage":"en"}},"#,
                r#"{{"@type":["VideoGame","WebApplication"],"@id":{game_id},"name":{name},"url":{url},"description":{description},"image":{image},"#,
                r#""genre":[{genre}],"gamePlatform":"Web browser","applicationCategory":"GameApplication","operatingSystem":"Any (a browser with WebGPU or WebGL2)","#,
                r#""playMode":["SinglePlayer","MultiPlayer"],"isAccessibleForFree":true,"offers":{{"@type":"Offer","price":"0","priceCurrency":"USD"}},"#,
                r#""author":{{"@type":"Person","name":{author},"url":{author_url}}},"license":{license},"#,
                r#""sameAs":[{source}],"isPartOf":{{"@id":{url_id}}}}}"#,
                r#"]}}"#
            ),
            url_id = json(&format!("{}#website", self.url)),
            game_id = json(&format!("{}#game", self.url)),
            url = json(&self.url),
            name = json(&self.name),
            description = json(&self.description),
            image = json(&self.address(&self.image)),
            genre = genre.join(","),
            author = json(&self.author),
            author_url = json(&self.author_url),
            license = json(&self.license),
            source = json(&self.source),
        )
    }

    /// The landing page with its placeholders filled: `__SITE_NAME__`, `__SITE_TITLE__` (the
    /// search result title), `__SITE_DESCRIPTION__`, `__SITE_HEAD__` (canonical address, link
    /// previews and structured data) and `__SITE_URL__`.
    pub fn fill_landing(&self, html: &str) -> String {
        let title = format!("{}: {}", self.name, self.tagline);
        let mut head = self.common_tags(&title, &self.description, &self.url, "website");
        let _ = write!(head, "<script type=\"application/ld+json\">{}</script>", self.game_json_ld().replace("</", "<\\/"));
        html.replace("<!--__SITE_HEAD__-->", &head)
            .replace("__SITE_TITLE__", &escape(&title))
            .replace("__SITE_DESCRIPTION__", &escape(&self.description))
            .replace("__SITE_NAME__", &escape(&self.name))
            .replace("__SITE_URL__", &escape(&self.url))
    }

    /// The site's address as people write it: no scheme and no closing slash.
    pub fn bare_address(&self) -> &str {
        let url = self.url.strip_prefix("https://").unwrap_or(&self.url);
        url.strip_suffix('/').unwrap_or(url)
    }

    /// The sitemap: the pages a search engine should know, all under the site's address.
    pub fn sitemap(&self, paths: &[&str], last_modified: Option<&str>) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for path in paths {
            let _ = write!(out, "  <url><loc>{}</loc>", escape(&self.address(path)));
            if let Some(date) = last_modified {
                let _ = write!(out, "<lastmod>{}</lastmod>", escape(date));
            }
            out.push_str("</url>\n");
        }
        out.push_str("</urlset>\n");
        out
    }

    /// robots.txt: everything may be crawled, and here is the sitemap. Crawlers read it only at
    /// the root of a domain, so it counts once the site has a domain of its own.
    pub fn robots(&self) -> String {
        format!("User-agent: *\nAllow: /\n\nSitemap: {}\n", self.address("sitemap.xml"))
    }
}

/// A string as JSON.
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            letter if (letter as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", letter as u32);
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// A page the game writes (`?units`, `?scenarios`) moved into its own folder of the site
/// (`units/`, `scenarios/`), where it is plain HTML a search engine reads without running the
/// game: its links back into the site, the game's addresses and its pictures, go up a folder.
pub fn into_folder(html: &str) -> String {
    html.replace("href=\"./\"", "href=\"../\"")
        .replace("href=\"?units#", "href=\"../units/#")
        .replace("href=\"?", "href=\"../?")
        .replace("\"?scenario=", "\"../?scenario=")
        .replace("'?scenario=' +", "'../?scenario=' +")
        .replace("href=\"thumbnail.png\"", "href=\"../thumbnail.png\"")
        .replace("url(\"portraits.png\")", "url(\"../portraits.png\")")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_settings_read_and_the_address_ends_in_a_slash() {
        let site = site();
        assert!(site.url.starts_with("https://") && site.url.ends_with('/'), "{}", site.url);
        assert!((50..=170).contains(&site.description.len()), "description is {} characters", site.description.len());
        assert!(!site.motto.is_empty());
    }

    #[test]
    fn the_bare_address_drops_the_scheme_and_closing_slash() {
        let mut site = site().clone();
        site.url = "https://example.com/game/".into();
        assert_eq!(site.bare_address(), "example.com/game");
    }

    #[test]
    fn structured_data_is_json() {
        let site = site();
        for text in [site.game_json_ld(), site.head(&PageMeta { path: "units/", title: "Unit \"database\"", description: "x" })] {
            let json = text.split("application/ld+json\">").nth(1).map_or(text.as_str(), |rest| rest.split("</script>").next().unwrap());
            serde_json::from_str::<serde_json::Value>(json).unwrap_or_else(|error| panic!("{error}: {json}"));
        }
    }

    #[test]
    fn the_landing_page_has_every_placeholder_filled() {
        let landing = include_str!("../index.html");
        assert!(landing.contains("<!--__SITE_HEAD__-->") && landing.contains("<title>__SITE_TITLE__</title>"));
        let filled = site().fill_landing(landing);
        // The local build's fallback looks for the placeholders by name; nothing else may be left.
        let rest = filled.replace("startsWith('__SITE')", "").replace("'__SITE_TITLE__'", "").replace("'__SITE_NAME__'", "").replace("includes('__SITE_')", "");
        assert!(!rest.contains("__SITE_"), "a __SITE_ placeholder is left in index.html");
        assert_eq!(filled.matches("rel=\"canonical\"").count(), 1);
    }

    #[test]
    fn pages_moved_into_a_folder_link_back_up() {
        let page = "<a href=\"./\">x</a><a href=\"?scenario=a&amp;fog=on\">y</a><a href=\"?units#tank\">z</a> url(\"portraits.png\") \"?scenario=\" + id '?scenario=' + id";
        let moved = into_folder(page);
        assert_eq!(moved, "<a href=\"../\">x</a><a href=\"../?scenario=a&amp;fog=on\">y</a><a href=\"../units/#tank\">z</a> url(\"../portraits.png\") \"../?scenario=\" + id '../?scenario=' + id");
    }

    #[test]
    fn the_real_pages_moved_into_folders_start_the_game_from_the_site_root() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        for page in [crate::unit_database::page(&db), crate::scenario_page::page(&crate::sim::playtest_scenarios::all(), &db)] {
            let moved = into_folder(&page);
            for stray in ["href=\"?", "\"?scenario=", "'?scenario=", "url(\"portraits.png", "href=\"./\""] {
                assert!(!moved.contains(stray), "a moved page still links {stray}");
            }
        }
    }
}
