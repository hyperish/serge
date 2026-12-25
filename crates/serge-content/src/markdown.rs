//! The text of a page: Markdown events become the Rust expression of its
//! blocks (`serge_core::content`). A construct the model has no place for
//! is a problem with its line, never left out.

use std::collections::{HashMap, HashSet};

use hyve_diagnostics::{Diagnostic, Span, suggest};
use pulldown_cmark::{
    Alignment, BrokenLink, CodeBlockKind, CowStr, Event, LinkType, Options, Parser, Tag, TagEnd,
};

use crate::highlight::{self, plain};
use crate::{Site, Source};

/// A heading of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heading {
    pub level: u8,
    pub id: String,
    pub title: String,
}

/// What is read. Footnotes, task lists and GitHub's `[!NOTE]` are read only
/// to say that they are not supported.
fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
}

type Events<'a> = Vec<(Event<'a>, Span)>;

/// The events of `source` from `body` on, with spans in the whole file, and
/// the references (`[text][name]`) that nothing defines.
fn events(source: &str, body: usize) -> (Events<'_>, Vec<(String, Span)>) {
    let mut broken = Vec::new();
    let found = |link: BrokenLink<'_>| -> Option<(CowStr<'_>, CowStr<'_>)> {
        // `[x]` alone is also how a sentence writes brackets.
        if !matches!(
            link.link_type,
            LinkType::Shortcut | LinkType::ShortcutUnknown
        ) {
            broken.push((link.reference.to_string(), link.span));
        }
        None
    };
    let parser = Parser::new_with_broken_link_callback(&source[body..], options(), Some(found));
    let events = parser
        .into_offset_iter()
        .map(|(e, range)| (e, Span::from(range).offset(body)))
        .collect();
    let broken = broken
        .into_iter()
        .map(|(name, range)| (name, Span::from(range).offset(body)))
        .collect();
    (events, broken)
}

/// The page's headings with their anchors.
pub(crate) fn outline(source: &str, body: usize, problems: &mut Vec<Diagnostic>) -> Vec<Heading> {
    let (events, broken) = events(source, body);
    for (name, span) in broken {
        problems.push(
            Diagnostic::error(format!("nothing defines the link `[{name}]`"))
                .with_label(span, "a link by reference")
                .with_help(format!(
                    "add a line `[{name}]: address`, or write `[text](address)`"
                )),
        );
    }
    let mut found: Vec<(u8, Option<String>, String, Span)> = Vec::new();
    let mut open = false;
    for (event, span) in &events {
        match event {
            Event::Start(Tag::Heading {
                level,
                id,
                classes,
                attrs,
            }) => {
                if !classes.is_empty() || !attrs.is_empty() {
                    problems.push(
                        Diagnostic::error("a heading takes only an anchor in braces")
                            .with_label(heading_line(source, *span), "a class or an attribute")
                            .with_help("write `## Install {#install}`"),
                    );
                }
                found.push((
                    *level as u8,
                    id.as_ref().map(ToString::to_string),
                    String::new(),
                    heading_line(source, *span),
                ));
                open = true;
            }
            Event::End(TagEnd::Heading(_)) => open = false,
            Event::Text(t) | Event::Code(t) if open => {
                found.last_mut().expect("an open heading").2.push_str(t);
            }
            Event::SoftBreak | Event::HardBreak if open => {
                found.last_mut().expect("an open heading").2.push(' ');
            }
            _ => {}
        }
    }
    let mut last = 1;
    for (level, _, title, span) in &found {
        if *level == 1 {
            problems.push(
                Diagnostic::error("the text has a level 1 heading")
                    .with_label(*span, "a page has one, its title")
                    .with_help("start the text's headings at `##`; the page's title is `title` in the front matter"),
            );
        } else if *level > last + 1 {
            problems.push(
                Diagnostic::error(format!(
                    "a level {level} heading follows {}",
                    if last == 1 {
                        "the title".to_owned()
                    } else {
                        format!("a level {last} heading")
                    }
                ))
                .with_label(*span, "a reader who goes by headings misses a level")
                .with_help(format!("write `{}`", "#".repeat(usize::from(last) + 1))),
            );
        }
        last = *level;
        if title.trim().is_empty() {
            problems
                .push(Diagnostic::error("a heading has no words").with_label(*span, "add them"));
        }
    }
    anchors(found, problems)
}

/// The first line of a heading, without its line break.
fn heading_line(source: &str, span: Span) -> Span {
    let text = &source[span.range()];
    let end = text.find('\n').unwrap_or(text.len());
    Span::new(span.start, span.start + text[..end].trim_end().len())
}

fn anchors(
    found: Vec<(u8, Option<String>, String, Span)>,
    problems: &mut Vec<Diagnostic>,
) -> Vec<Heading> {
    // Anchors written by hand keep their name whatever comes before them.
    let mut used = HashSet::new();
    for (_, id, _, span) in &found {
        let Some(id) = id else { continue };
        if id.is_empty() || !id.chars().all(in_anchor) {
            problems.push(
                Diagnostic::error(format!("`{id}` is not an anchor"))
                    .with_label(*span, "letters, digits, `-` and `_`"),
            );
        } else if !used.insert(id.clone()) {
            problems.push(
                Diagnostic::error(format!("two headings have the anchor `{id}`"))
                    .with_label(*span, "the second one"),
            );
        }
    }
    let mut out = Vec::with_capacity(found.len());
    for (level, id, title, span) in found {
        let id = id.unwrap_or_else(|| {
            let base = slug(&title);
            if base.is_empty() && !title.trim().is_empty() {
                problems.push(
                    Diagnostic::error("no anchor can be made from this heading")
                        .with_label(span, "it has no letter or digit")
                        .with_help("give it one: `{#name}` at its end"),
                );
            }
            let mut id = base.clone();
            let mut n = 0;
            while !used.insert(id.clone()) {
                n += 1;
                id = format!("{base}-{n}");
            }
            id
        });
        out.push(Heading {
            level,
            id,
            title: title.trim().to_owned(),
        });
    }
    out
}

fn in_anchor(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

/// `Serve & run` is `serve--run`, as on GitHub.
fn slug(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == ' ' { '-' } else { c })
        .filter(|c| in_anchor(*c))
        .collect()
}

/// The page's blocks as a Rust expression.
pub(crate) fn blocks(site: &Site<'_>, page: &Source, problems: &mut Vec<Diagnostic>) -> String {
    let (events, _) = events(&page.text, page.body);
    let mut walker = Walker {
        site,
        page,
        events,
        at: 0,
        headings: 0,
        problems,
    };
    list(&walker.blocks(None))
}

/// `&[a,b]`.
fn list(items: &[String]) -> String {
    format!("&[{}]", items.join(","))
}

struct Walker<'a, 'p> {
    site: &'a Site<'a>,
    page: &'a Source,
    events: Events<'a>,
    at: usize,
    /// How many headings were written.
    headings: usize,
    problems: &'p mut Vec<Diagnostic>,
}

impl<'a> Walker<'a, '_> {
    fn next(&mut self) -> Option<(Event<'a>, Span)> {
        let e = self.events.get(self.at).cloned();
        self.at += 1;
        e
    }

    fn problem(&mut self, message: &str, span: Span, label: &str, help: &str) {
        self.problems.push(
            Diagnostic::error(message)
                .with_label(span, label)
                .with_help(help),
        );
    }

    /// Past the end of the element whose start was just read.
    fn skip(&mut self) {
        let mut depth = 1;
        while depth > 0 {
            match self.next() {
                Some((Event::Start(_), _)) => depth += 1,
                Some((Event::End(_), _)) => depth -= 1,
                Some(_) => {}
                None => return,
            }
        }
    }

    /// Blocks up to the end of the element they are in (or of the page).
    fn blocks(&mut self, until: Option<TagEnd>) -> Vec<String> {
        let mut out = Vec::new();
        while let Some((event, span)) = self.next() {
            match event {
                Event::End(end) if Some(end) == until => break,
                Event::Start(Tag::Paragraph) => {
                    let words = self.inlines(Some(TagEnd::Paragraph));
                    out.push(format!("B::Paragraph({})", list(&words)));
                }
                Event::Start(Tag::Heading { level, .. }) => {
                    let words = self.inlines(Some(TagEnd::Heading(level)));
                    let heading = &self.page.headings[self.headings];
                    self.headings += 1;
                    out.push(format!(
                        "B::Heading{{level:{},id:{:?},content:{}}}",
                        heading.level,
                        heading.id,
                        list(&words)
                    ));
                }
                Event::Start(Tag::List(start)) => {
                    let mut items = Vec::new();
                    while let Some((Event::Start(Tag::Item), _)) = self.next() {
                        items.push(list(&self.blocks(Some(TagEnd::Item))));
                    }
                    out.push(format!("B::List{{start:{start:?},items:{}}}", list(&items)));
                }
                Event::Start(Tag::BlockQuote(kind)) => {
                    if kind.is_some() {
                        self.problem(
                            "notes such as `[!NOTE]` are not supported",
                            first_line(&self.page.text, span),
                            "a note",
                            "write a quotation or a paragraph that starts with **Note:**",
                        );
                    }
                    let inside = self.blocks(Some(TagEnd::BlockQuote(kind)));
                    out.push(format!("B::Quote({})", list(&inside)));
                }
                Event::Start(Tag::CodeBlock(kind)) => out.push(self.code(&kind, span)),
                Event::Start(Tag::Table(align)) => out.push(self.table(&align)),
                Event::Rule => out.push("B::Rule".into()),
                Event::Start(Tag::HtmlBlock) => {
                    let mut html = String::new();
                    while let Some((event, _)) = self.next() {
                        match event {
                            Event::Html(h) | Event::Text(h) => html.push_str(&h),
                            _ => break,
                        }
                    }
                    self.html(&html, first_line(&self.page.text, span));
                }
                Event::Start(Tag::FootnoteDefinition(_)) => {
                    self.footnote(first_line(&self.page.text, span));
                    self.skip();
                }
                event if is_inline(&event) => {
                    self.at -= 1;
                    let words = self.inlines(None);
                    if !words.is_empty() {
                        out.push(format!("B::Plain({})", list(&words)));
                    }
                }
                Event::Start(_) => {
                    self.unknown(span);
                    self.skip();
                }
                _ => self.unknown(span),
            }
        }
        out
    }

    fn unknown(&mut self, span: Span) {
        self.problem(
            "this Markdown is not supported",
            first_line(&self.page.text, span),
            "a document has no place for it",
            "`docs/01-dx-and-dsl.md` of serge lists what a page can have",
        );
    }

    fn footnote(&mut self, span: Span) {
        self.problem(
            "footnotes are not supported",
            span,
            "a footnote",
            "say it in the sentence, or link to where it is said",
        );
    }

    /// A comment is for the author; other HTML has no place in a document.
    fn html(&mut self, html: &str, span: Span) {
        let html = html.trim();
        if html.starts_with("<!--") && html.ends_with("-->") {
            return;
        }
        let help = if html.starts_with("<br") {
            "end the line with `\\` for a line break"
        } else {
            "write it in Markdown, or show `<` as `\\<`"
        };
        self.problem("HTML is not supported", span, "HTML", help);
    }

    /// The pieces of a sentence: up to the end of the element they are in,
    /// or, for the loose words of a list item, up to the next block.
    fn inlines(&mut self, until: Option<TagEnd>) -> Vec<String> {
        let mut out = Vec::new();
        // The parser cuts words at escapes and entities.
        let mut words = String::new();
        let flush = |words: &mut String, out: &mut Vec<String>| {
            if !words.is_empty() {
                out.push(format!("I::Text({words:?})"));
                words.clear();
            }
        };
        while let Some((event, span)) = self.next() {
            let piece = match event {
                Event::End(end) if Some(end) == until => break,
                event if until.is_none() && !is_inline(&event) => {
                    self.at -= 1;
                    break;
                }
                Event::Text(t) => {
                    words.push_str(&t);
                    continue;
                }
                Event::SoftBreak => {
                    words.push(' ');
                    continue;
                }
                Event::HardBreak => "I::Break".to_owned(),
                Event::Code(t) => format!("I::Code({:?})", &*t),
                Event::Start(Tag::Strong) => {
                    format!("I::Strong({})", list(&self.inlines(Some(TagEnd::Strong))))
                }
                Event::Start(Tag::Emphasis) => {
                    format!("I::Em({})", list(&self.inlines(Some(TagEnd::Emphasis))))
                }
                Event::Start(Tag::Strikethrough) => format!(
                    "I::Strike({})",
                    list(&self.inlines(Some(TagEnd::Strikethrough)))
                ),
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                }) => {
                    let content = self.inlines(Some(TagEnd::Link));
                    if content.is_empty() {
                        self.problem(
                            "a link has no words",
                            span,
                            "a reader cannot see it",
                            "write `[words](address)`",
                        );
                    }
                    let to = if link_type == LinkType::Email {
                        format!("mailto:{dest_url}")
                    } else {
                        self.href(&dest_url, span)
                    };
                    format!(
                        "I::Link{{href:{to:?},title:{:?},content:{}}}",
                        &*title,
                        list(&content)
                    )
                }
                Event::Start(Tag::Image {
                    dest_url, title, ..
                }) => self.image(&dest_url, &title, span),
                Event::InlineHtml(html) | Event::Html(html) => {
                    self.html(&html, span);
                    continue;
                }
                Event::FootnoteReference(_) => {
                    self.footnote(span);
                    continue;
                }
                Event::TaskListMarker(_) => {
                    self.problem(
                        "task lists are not supported",
                        span,
                        "a box to tick",
                        "write a list, or a table with a column for what is done",
                    );
                    continue;
                }
                Event::Start(_) => {
                    self.unknown(span);
                    self.skip();
                    continue;
                }
                _ => {
                    self.unknown(span);
                    continue;
                }
            };
            flush(&mut words, &mut out);
            out.push(piece);
        }
        flush(&mut words, &mut out);
        out
    }

    fn code(&mut self, kind: &CodeBlockKind<'_>, span: Span) -> String {
        let mut code = String::new();
        while let Some((Event::Text(t), _)) = self.next() {
            code.push_str(&t);
        }
        let code = code.strip_suffix('\n').unwrap_or(&code);
        let info = match kind {
            CodeBlockKind::Fenced(info) => info.trim(),
            CodeBlockKind::Indented => "",
        };
        let fence = first_line(&self.page.text, span);
        let (lang, pieces) = if info.is_empty() {
            ("", plain(code))
        } else if let Some(found) = self.site.highlighter.highlight(info, code) {
            found
        } else {
            let help = match suggest(info, highlight::all_names()) {
                Some(near) => format!("did you mean `{near}`?"),
                None => format!(
                    "write one of {}, or `text` for no colors",
                    highlight::names().collect::<Vec<_>>().join(", ")
                ),
            };
            self.problem(
                &format!("`{info}` is not a language serge highlights"),
                fence,
                "the language of this code",
                &help,
            );
            ("", plain(code))
        };
        let tokens: Vec<String> = pieces
            .iter()
            .map(|(token, text)| format!("(T::{token},{text:?})"))
            .collect();
        format!("B::Code{{lang:{lang:?},tokens:{}}}", list(&tokens))
    }

    fn table(&mut self, align: &[Alignment]) -> String {
        let align: Vec<String> = align
            .iter()
            .map(|a| {
                match a {
                    Alignment::None | Alignment::Left => "A::Start",
                    Alignment::Center => "A::Center",
                    Alignment::Right => "A::End",
                }
                .to_owned()
            })
            .collect();
        let mut head = String::from("&[]");
        let mut rows = Vec::new();
        while let Some((event, _)) = self.next() {
            match event {
                Event::Start(Tag::TableHead) => head = self.cells(),
                Event::Start(Tag::TableRow) => rows.push(self.cells()),
                _ => break,
            }
        }
        format!(
            "B::Table{{align:{},head:{head},rows:{}}}",
            list(&align),
            list(&rows)
        )
    }

    fn cells(&mut self) -> String {
        let mut cells = Vec::new();
        while let Some((Event::Start(Tag::TableCell), _)) = self.next() {
            cells.push(list(&self.inlines(Some(TagEnd::TableCell))));
        }
        list(&cells)
    }

    /// The address a link leads to. Another page is written as its file.
    fn href(&mut self, to: &str, span: Span) -> String {
        if let Some(anchor) = to.strip_prefix('#') {
            self.anchor(self.page, anchor, span);
            return to.to_owned();
        }
        if to.starts_with("//") {
            self.problem(
                "a link has no scheme",
                span,
                "it takes the page's own",
                "write `https://`",
            );
            return to.to_owned();
        }
        if let Some(scheme) = scheme(to) {
            // What `serge_core::link_href` keeps.
            if !["http", "https", "mailto", "tel"].contains(&scheme.as_str()) {
                self.problem(
                    &format!("a link cannot lead to `{scheme}:`"),
                    span,
                    "it would have no address in the page",
                    "`http`, `https`, `mailto` and `tel` can",
                );
            }
            return to.to_owned();
        }
        let site = self.site;
        if to.starts_with('/') {
            let (path, anchor) = to.split_once('#').unwrap_or((to, ""));
            if let Some(page) = site.pages.iter().find(|p| p.address == path)
                && !anchor.is_empty()
            {
                self.anchor(page, anchor, span);
            }
            return to.to_owned();
        }
        let (file, anchor) = to.split_once('#').unwrap_or((to, ""));
        if !file.ends_with(".md") {
            self.problem(
                &format!("`{to}` is not a page or an address"),
                span,
                "a link",
                "write the other page's file (`install.md`), an address of the site (`/docs/install`) or `https://`",
            );
            return to.to_owned();
        }
        let page = crate::beside(&self.page.file, file)
            .and_then(|file| site.pages.iter().find(|p| p.file == file));
        let Some(page) = page else {
            let known = site.pages.iter().map(|p| p.file.as_str());
            let name = file.rsplit('/').next().unwrap_or(file);
            let near: Vec<&str> = known
                .filter(|f| f.rsplit('/').next() == Some(name))
                .collect();
            let help = if near.is_empty() {
                "write its path from this file".to_owned()
            } else {
                format!("`content/` has {}", near.join(", "))
            };
            self.problem(
                &format!("there is no page `{file}`"),
                span,
                "seen from this file",
                &help,
            );
            return to.to_owned();
        };
        if anchor.is_empty() {
            return page.address.clone();
        }
        self.anchor(page, anchor, span);
        format!("{}#{anchor}", page.address)
    }

    fn anchor(&mut self, page: &Source, anchor: &str, span: Span) {
        if page.headings.iter().any(|h| h.id == anchor) {
            return;
        }
        let ids: Vec<&str> = page.headings.iter().map(|h| h.id.as_str()).collect();
        let help = match suggest(anchor, ids.iter().copied()) {
            Some(near) => format!("did you mean `#{near}`?"),
            None if ids.is_empty() => format!("`{}` has no headings", page.shown),
            None => format!("`{}` has #{}", page.shown, ids.join(", #")),
        };
        self.problem(
            &format!("no heading has the anchor `#{anchor}`"),
            span,
            "a link to a part of a page",
            &help,
        );
    }

    fn image(&mut self, src: &str, title: &str, span: Span) -> String {
        let mut alt = String::new();
        let mut depth = 1;
        while depth > 0 {
            match self.next() {
                Some((Event::Start(_), _)) => depth += 1,
                Some((Event::End(_), _)) => depth -= 1,
                Some((Event::Text(t) | Event::Code(t), _)) => alt.push_str(&t),
                Some((Event::SoftBreak | Event::HardBreak, _)) => alt.push(' '),
                Some(_) => {}
                None => break,
            }
        }
        if alt.trim().is_empty() {
            self.problem(
                "an image has no description",
                span,
                "a reader who does not see it gets nothing",
                "say what it shows: `![The first screen](first.png)`",
            );
        }
        let file = match self.site.image(self.page, src) {
            Ok(file) => file,
            Err((message, help)) => {
                self.problem(&message, span, "this image", &help);
                return "I::Break".into();
            }
        };
        format!(
            "I::Image{{src:{:?},size:Some({:?}),alt:{alt:?},title:{title:?}}}",
            file.url, file.size
        )
    }
}

fn is_inline(event: &Event<'_>) -> bool {
    match event {
        Event::Start(tag) => matches!(
            tag,
            Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
        ),
        Event::End(_) | Event::Rule | Event::Html(_) => false,
        _ => true,
    }
}

/// The first line of `span`, for a label that does not cover a whole block.
fn first_line(source: &str, span: Span) -> Span {
    heading_line(source, span)
}

/// The scheme of an address (`https`), lowercase.
pub(crate) fn scheme(to: &str) -> Option<String> {
    let (scheme, _) = to.split_once(':')?;
    let mut bytes = scheme.bytes();
    let ok = bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    ok.then(|| scheme.to_ascii_lowercase())
}

/// Every place `phrase` is in `text`, whatever the case; a space in it is
/// any run of spaces and line breaks.
pub(crate) fn find_phrase(text: &str, phrase: &str) -> Vec<Span> {
    let words: Vec<String> = phrase.split_whitespace().map(str::to_lowercase).collect();
    let mut out = Vec::new();
    if words.is_empty() {
        return out;
    }
    let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let mut from = 0;
    for start in starts {
        if start < from {
            continue;
        }
        let mut at = start;
        let whole = words.iter().enumerate().all(|(i, word)| {
            if i > 0 {
                let rest = &text[at..];
                let gap = rest.len() - rest.trim_start().len();
                if gap == 0 {
                    return false;
                }
                at += gap;
            }
            let mut left = word.as_str();
            for c in text[at..].chars() {
                if left.is_empty() {
                    break;
                }
                let lower: String = c.to_lowercase().collect();
                let Some(rest) = left.strip_prefix(lower.as_str()) else {
                    return false;
                };
                left = rest;
                at += c.len_utf8();
            }
            left.is_empty()
        });
        if whole {
            out.push(Span::new(start, at));
            from = at;
        }
    }
    out
}

/// The addresses pages say they had, by who says it.
pub(crate) type Taken<'a> = HashMap<&'a str, &'a str>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_keep_letters_of_every_language() {
        for (title, id) in [
            ("Install", "install"),
            ("Serve & run", "serve--run"),
            ("`hyve dev`: what it does", "hyve-dev-what-it-does"),
            ("설치 방법", "설치-방법"),
            ("snake_case", "snake_case"),
        ] {
            assert_eq!(slug(&title.replace('`', "")), id);
        }
    }

    #[test]
    fn phrases_are_found_across_cases_and_lines() {
        let text = "It is Faster\n  than Bun, and FASTER THAN BUN.";
        let found: Vec<&str> = find_phrase(text, "faster than bun")
            .into_iter()
            .map(|s| &text[s.range()])
            .collect();
        assert_eq!(found, ["Faster\n  than Bun", "FASTER THAN BUN"]);
        assert!(find_phrase("faster thanbun", "faster than bun").is_empty());
        assert!(find_phrase("x", " ").is_empty());
    }

    #[test]
    fn schemes() {
        assert_eq!(scheme("HTTPS://x").as_deref(), Some("https"));
        assert_eq!(scheme("javascript:x").as_deref(), Some("javascript"));
        assert_eq!(scheme("docs/a:b"), None);
        assert_eq!(scheme("install.md"), None);
    }
}
