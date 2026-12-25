//! The link check of a static export (`docs/03-adapters-and-pipeline.md`
//! §3.6): every `href` and `src` of every page leads to a file of the
//! site, or to a host the site allows. Nothing is fetched.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::{Error, Site};

/// What the check reads.
pub(crate) struct Check<'a> {
    /// The app's `site` table.
    pub site: &'a Site,
    /// Every file of the site by relative path.
    pub files: &'a BTreeMap<String, Vec<u8>>,
    /// Old addresses and where `_redirects` leads them.
    pub redirects: BTreeMap<String, String>,
    /// Pages the browser draws: their HTML does not have their anchors.
    pub drawn_later: BTreeSet<String>,
}

/// Checks every page; the error has each wrong address once, with the
/// pages that have it.
pub(crate) fn check(input: &Check<'_>) -> Result<(), Error> {
    let pages: BTreeMap<&str, Page> = input
        .files
        .iter()
        .filter(|(name, _)| name.ends_with(".html"))
        .map(|(name, bytes)| (name.as_str(), read(&String::from_utf8_lossy(bytes))))
        .collect();
    let mut wrong: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    for (name, page) in &pages {
        for link in &page.links {
            if let Err(why) = input.link(name, link, &pages) {
                let found = wrong.entry((link.to.clone(), why)).or_default();
                if found.last() != Some(name) {
                    found.push(name);
                }
            }
        }
    }
    if wrong.is_empty() {
        return Ok(());
    }
    let n = wrong.len();
    let mut message = format!(
        "the static site has {n} address{} that lead{} nowhere:",
        if n == 1 { "" } else { "es" },
        if n == 1 { "s" } else { "" },
    );
    for ((to, why), at) in &wrong {
        let shown = at.iter().take(3).copied().collect::<Vec<_>>().join(", ");
        let more = match at.len() {
            0..=3 => String::new(),
            n => format!(" and {} more", n - 3),
        };
        message.push_str(&format!("\n  - `{to}` {why} (in {shown}{more})"));
    }
    Err(Error::new(message))
}

/// Whether the site's HTML has an element Pagefind indexes.
pub(crate) fn marks_a_body(files: &BTreeMap<String, Vec<u8>>) -> bool {
    files
        .iter()
        .filter(|(name, _)| name.ends_with(".html"))
        .any(|(_, bytes)| read(&String::from_utf8_lossy(bytes)).body)
}

impl Check<'_> {
    /// Whether `link` of the page `from` leads somewhere, or why not.
    fn link(&self, from: &str, link: &Link, pages: &BTreeMap<&str, Page>) -> Result<(), String> {
        // As a browser reads it (WHATWG URL): spaces around it and line
        // breaks in it do not count.
        let to: String = link
            .to
            .trim_matches(|c: char| c <= ' ')
            .chars()
            .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
            .collect();
        let origin = &self.site.origin;
        let scheme = scheme(&to);
        let path = match scheme.as_deref() {
            Some("http" | "https") => match to.strip_prefix(origin.as_str()) {
                Some(rest) if rest.is_empty() || rest.starts_with(['/', '?', '#']) => {
                    if rest.starts_with('/') {
                        rest.to_owned()
                    } else {
                        format!("/{rest}")
                    }
                }
                _ => return self.elsewhere(link, &to),
            },
            Some("data") if link.loads => return Ok(()),
            Some("mailto" | "tel") if !link.loads => return Ok(()),
            Some(other) => {
                return Err(format!(
                    "has the scheme `{other}:`, which a page cannot use"
                ));
            }
            None if to.starts_with("//") => return self.elsewhere(link, &to),
            None => to,
        };
        let (path, anchor) = match path.split_once('#') {
            Some((path, anchor)) => (path.to_owned(), anchor.to_owned()),
            None => (path, String::new()),
        };
        let path = path.split('?').next().unwrap_or_default();
        let file = if path.is_empty() {
            from.to_owned()
        } else {
            let absolute = decode_percent(&resolve(from, path));
            if let Some(new) = self.redirects.get(&absolute).or_else(|| {
                self.redirects
                    .get(absolute.strip_suffix('/').unwrap_or(&absolute))
            }) {
                return Err(format!("is an old address: write `{new}`"));
            }
            self.file(&absolute)
                .ok_or_else(|| "is not a file of the site".to_owned())?
        };
        // `:~:text=..` is for the browser, and `#top` is every page's top.
        let anchor = decode_percent(anchor.split(":~:").next().unwrap_or_default());
        if anchor.is_empty() || anchor.eq_ignore_ascii_case("top") {
            return Ok(());
        }
        match pages.get(file.as_str()) {
            Some(page) if !self.drawn_later.contains(&file) && !page.ids.contains(&anchor) => {
                Err(format!("has the anchor of no element of {file}"))
            }
            _ => Ok(()),
        }
    }

    /// An address on another host.
    fn elsewhere(&self, link: &Link, to: &str) -> Result<(), String> {
        if link.loads {
            return Err(
                "is on another host: the site's Content-Security-Policy blocks it".to_owned(),
            );
        }
        let Some(allowed) = &self.site.link_hosts else {
            return Ok(());
        };
        let host = host(to);
        if allowed.contains(&host) {
            Ok(())
        } else {
            Err(format!(
                "is on `{host}`, which `site.link_hosts` does not have"
            ))
        }
    }

    /// The file a static host answers the path with.
    fn file(&self, path: &str) -> Option<String> {
        let rel = path.strip_prefix('/').unwrap_or(path);
        if rel.starts_with("pagefind/") && self.site.search {
            // Written after this check.
            return Some(rel.to_owned());
        }
        let bare = rel.strip_suffix('/').unwrap_or(rel);
        let names = if bare.is_empty() {
            vec!["index.html".to_owned()]
        } else if rel.ends_with('/') {
            vec![format!("{bare}/index.html"), format!("{bare}.html")]
        } else {
            vec![
                bare.to_owned(),
                format!("{bare}.html"),
                format!("{bare}/index.html"),
            ]
        };
        names.into_iter().find(|n| {
            !matches!(n.as_str(), "_headers" | "_redirects") && self.files.contains_key(n)
        })
    }
}

/// `path` seen from the page in the file `from`, from the root.
fn resolve(from: &str, path: &str) -> String {
    let joined = if path.starts_with('/') {
        path.to_owned()
    } else {
        // `docs/x.html` is served at `/docs/x`, `docs/x/index.html` at
        // `/docs/x/`: either way the folder is what is before the last `/`.
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        format!("/{folder}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    let last = joined.rsplit('/').next().unwrap_or_default();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let mut out = format!("/{}", parts.join("/"));
    if matches!(last, "" | "." | "..") && out != "/" {
        out.push('/');
    }
    out
}

/// The scheme of an address (`https`), lowercase.
fn scheme(to: &str) -> Option<String> {
    let (scheme, _) = to.split_once(':')?;
    let mut bytes = scheme.bytes();
    let ok = bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    ok.then(|| scheme.to_ascii_lowercase())
}

/// The host of `https://user@host:port/path` or `//host/path`, lowercase.
fn host(to: &str) -> String {
    let rest = to.split_once("//").map_or(to, |(_, rest)| rest);
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host
        .rsplit_once(':')
        .filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit()))
        .map_or(host, |(host, _)| host);
    host.to_ascii_lowercase()
}

/// `%EC%84%A4` as the characters it stands for; left as it is when it is
/// not UTF-8.
fn decode_percent(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if bytes[i] == b'%'
            && let (Some(&a), Some(&b)) = (bytes.get(i + 1), bytes.get(i + 2))
            && let (Some(a), Some(b)) = (hex(a), hex(b))
        {
            out.push((a * 16 + b) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

/// What the check needs of a page.
#[derive(Default)]
struct Page {
    links: Vec<Link>,
    ids: HashSet<String>,
    /// Whether an element has `data-pagefind-body`.
    body: bool,
}

struct Link {
    /// The address as the page has it, with its entities read.
    to: String,
    /// Whether the page loads it (an image, a script, a style), not only
    /// leads to it.
    loads: bool,
}

/// Reads a page's tags. Comments and the contents of scripts, styles and
/// other elements whose text is not HTML are passed over.
fn read(html: &str) -> Page {
    let mut page = Page::default();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let open = &rest[1..];
        if !open.starts_with(|c: char| c.is_ascii_alphabetic()) {
            // `</a>`, `<!doctype>`, or a `<` in a text.
            rest = open;
            continue;
        }
        let end = open
            .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
            .unwrap_or(open.len());
        let tag = open[..end].to_ascii_lowercase();
        let (attributes, after) = attributes(&open[end..]);
        rest = after;
        page.element(&tag, &attributes);
        if ["script", "style", "textarea", "title"].contains(&tag.as_str()) {
            rest = past_text_of(&tag, rest);
        }
    }
    page
}

/// What follows the contents of a `<script>` and the like: its closing tag.
fn past_text_of<'a>(tag: &str, html: &'a str) -> &'a str {
    let mut from = 0;
    while let Some(at) = html[from..].find("</") {
        let start = from + at + 2;
        let name = html.as_bytes().get(start..start + tag.len());
        if name.is_some_and(|n| n.eq_ignore_ascii_case(tag.as_bytes())) {
            return &html[start..];
        }
        from = start;
    }
    ""
}

/// The attributes of an open tag, and what follows its `>`.
fn attributes(mut s: &str) -> (Vec<(String, String)>, &str) {
    let mut out = Vec::new();
    loop {
        s = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if s.is_empty() {
            return (out, s);
        }
        if let Some(after) = s.strip_prefix('>') {
            return (out, after);
        }
        let end = s
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.is_ascii_whitespace() || matches!(c, '=' | '>' | '/'))
            .map_or(s.len(), |(i, _)| i);
        let name = s[..end].to_ascii_lowercase();
        s = s[end..].trim_start();
        let mut value = String::new();
        if let Some(after) = s.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
            let (raw, left) = match quote {
                Some(q) => after[1..].split_once(q).unwrap_or((&after[1..], "")),
                None => {
                    let end = after
                        .find(|c: char| c.is_ascii_whitespace() || c == '>')
                        .unwrap_or(after.len());
                    after.split_at(end)
                }
            };
            value = unescape(raw);
            s = left;
        }
        out.push((name, value));
    }
}

/// An attribute's value with its character references read: the ones serge
/// and people write in addresses. Others stay as they are.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let named = rest[1..].split_once(';').and_then(|(name, after)| {
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, after))
        });
        match named {
            Some((c, after)) => {
                out.push(c);
                rest = after;
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

impl Page {
    fn element(&mut self, tag: &str, attributes: &[(String, String)]) {
        let get = |name: &str| {
            attributes
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
        };
        if let Some(id) = get("id") {
            self.ids.insert(id.to_owned());
        }
        self.body |= get("data-pagefind-body").is_some();
        if let Some(to) = get("src") {
            self.links.push(Link {
                to: to.to_owned(),
                loads: true,
            });
        }
        if let Some(to) = get("href") {
            // A `<link>` with one of these loads its address, as `src` does.
            let loads = tag == "link"
                && get("rel").unwrap_or_default().split_whitespace().any(|r| {
                    [
                        "stylesheet",
                        "icon",
                        "apple-touch-icon",
                        "mask-icon",
                        "manifest",
                        "preload",
                        "modulepreload",
                    ]
                    .contains(&r.to_ascii_lowercase().as_str())
                });
            self.links.push(Link {
                to: to.to_owned(),
                loads,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(link_hosts: Option<&[&str]>) -> Site {
        Site {
            origin: "https://a.co".into(),
            trailing_slash: false,
            link_hosts: link_hosts.map(|h| h.iter().map(|h| (*h).to_owned()).collect()),
            search: false,
        }
    }

    /// The problems of `html` as `docs/guide.html` in a small site.
    fn problems(site: &Site, html: &str) -> String {
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for (name, text) in [
            ("index.html", "<h1 id=top-of-it>x</h1>"),
            ("docs.html", "<h2 id=\"설치\">x</h2>"),
            ("docs/install.html", ""),
            ("live.html", ""),
            ("404.html", ""),
            ("assets/ab/logo.png", ""),
            ("sitemap.xml", ""),
            ("_headers", ""),
        ] {
            files.insert(name.into(), text.into());
        }
        files.insert("docs/guide.html".into(), html.into());
        let result = check(&Check {
            site,
            files: &files,
            redirects: BTreeMap::from([("/install".into(), "/docs/install".into())]),
            drawn_later: BTreeSet::from(["live.html".to_owned()]),
        });
        result.err().map(|e| e.to_string()).unwrap_or_default()
    }

    #[test]
    fn addresses_of_the_site_are_its_files() {
        let good = r##"
            <link rel="canonical" href="https://a.co/docs/guide">
            <link rel=icon href="data:,">
            <h2 id="use &amp; run">x</h2>
            <a href="/">a</a> <a href="/docs">a</a> <a href='/docs/'>a</a> <a href=/docs/install>a</a>
            <a href="install">a</a> <a href="../docs">a</a> <a href="./install?x=1#">a</a>
            <a href="#use%20&amp;%20run">a</a> <a href="#top">a</a> <a href="">a</a>
            <a href="/docs#설치">a</a> <a href="/docs#%EC%84%A4%EC%B9%98">a</a>
            <a href="/#top-of-it">a</a> <a href="/live#anything">a</a> <a href="/sitemap.xml">a</a>
            <a href="/docs#:~:text=x">a</a> <a href="mailto:a@a.co">a</a> <a href="tel:1">a</a>
            <a href="https://other.dev/x">a</a> <a name="no-address">a</a>
            <img src="/assets/ab/logo.png"> <img src="data:image/png;base64,AA==">
            <!-- <a href="/no"> --> <script>"<a href='/no'>"</script> <title><a href="/no"></title>
        "##;
        assert_eq!(problems(&site(None), good), "");
        for (html, why) in [
            (
                "<a href=\"/no\">",
                "`/no` is not a file of the site (in docs/guide.html)",
            ),
            ("<a href=\"no.html\">", "`no.html` is not a file"),
            (
                "<a href=\"https://a.co/no\">",
                "`https://a.co/no` is not a file",
            ),
            ("<a href=\"/_headers\">", "`/_headers` is not a file"),
            ("<a href=\"/Docs\">", "`/Docs` is not a file"),
            ("<img src=\"/no.png\">", "`/no.png` is not a file"),
            ("<script src=/no.js></script>", "`/no.js` is not a file"),
            (
                "<a href=\"/install\">",
                "`/install` is an old address: write `/docs/install`",
            ),
            ("<a href=\"/install/#x\">", "is an old address"),
            (
                "<a href=\"#no\">",
                "`#no` has the anchor of no element of docs/guide.html",
            ),
            ("<a href=\"/docs#no\">", "of no element of docs.html"),
            ("<a href=\"javascript:x\">", "has the scheme `javascript:`"),
            (
                "<img src=\"https://other.dev/x.png\">",
                "is on another host",
            ),
            ("<img src=\"//other.dev/x.png\">", "is on another host"),
            (
                "<link rel=\"preload stylesheet\" href=\"https://f.dev/x.css\">",
                "is on another host",
            ),
            ("<noscript><img src=\"/no.png\"></noscript>", "`/no.png`"),
        ] {
            let found = problems(&site(None), html);
            assert!(found.contains(why), "{html}: {found}");
        }
    }

    #[test]
    fn other_hosts_are_the_ones_the_site_lists() {
        let site = site(Some(&["github.com"]));
        assert_eq!(
            problems(&site, "<a href=\"https://GitHub.com/hyperish\">"),
            ""
        );
        for other in [
            "https://docs.rs/serge",
            "https://github.com.evil.dev/",
            "https://github.com@evil.dev/",
            "https://a.co.evil.dev/",
            "//gist.github.com/x",
        ] {
            let found = problems(&site, &format!("<a href=\"{other}\">"));
            assert!(
                found.contains("`site.link_hosts` does not have"),
                "{other}: {found}"
            );
        }
    }

    #[test]
    fn one_wrong_address_is_said_once_with_its_pages() {
        let mut files = BTreeMap::new();
        for i in 0..5 {
            files.insert(format!("{i}.html"), b"<a href=/no><a href=/no>".to_vec());
        }
        let e = check(&Check {
            site: &site(None),
            files: &files,
            redirects: BTreeMap::new(),
            drawn_later: BTreeSet::new(),
        });
        assert_eq!(
            e.unwrap_err().to_string(),
            "the static site has 1 address that leads nowhere:\n  - `/no` is not a file of the site (in 0.html, 1.html, 2.html and 2 more)"
        );
    }

    #[test]
    fn the_mark_of_a_document_is_found() {
        let has = |html: &str| marks_a_body(&BTreeMap::from([("a.html".into(), html.into())]));
        assert!(has("<div class=\"serge-prose\" data-pagefind-body=\"\">"));
        assert!(!has(
            "<p>data-pagefind-body</p><!-- <p data-pagefind-body> -->"
        ));
    }
}
