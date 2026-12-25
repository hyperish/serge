//! The document model: a page of Markdown as typed data
//! (`docs/01-dx-and-dsl.md` §1 "Markdown 문서"). `serge-content` compiles an
//! app's `content/` folder into these types at build time, and the `Prose`
//! widget draws a [`Document`]. Everything is `Copy` and points at static
//! data, so a page costs nothing to read and one that no code names is not
//! in the program.

/// A page: its front matter, its table of contents and its text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Page {
    /// Its address (`/docs/install`).
    pub path: &'static str,
    /// Its title, 1 to 60 characters. The text has no level 1 heading.
    pub title: &'static str,
    /// What it is about, 50 to 160 characters.
    pub description: &'static str,
    /// How finished what it describes is.
    pub status: Option<Status>,
    /// The day it was last changed (`2026-12-25`).
    pub updated: Option<&'static str>,
    /// The address of the page this one translates.
    pub translation_of: Option<&'static str>,
    /// The phrases the app forbids that this page may use.
    pub allow_claims: &'static [&'static str],
    /// Old addresses that lead here: `Head { redirect_from:
    /// page.redirect_from }`.
    pub redirect_from: &'static [&'static str],
    /// Its headings in order.
    pub toc: &'static [TocEntry],
    /// Its text, for `Prose { doc: page.body }`.
    pub body: Document,
}

/// How finished what a page describes is (`status = "preview"`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Status {
    /// Early: it changes without notice.
    Alpha,
    /// Usable, and still changing.
    Preview,
    /// Kept compatible.
    Stable,
}

impl Status {
    /// Its name in front matter.
    pub const fn name(self) -> &'static str {
        match self {
            Status::Alpha => "alpha",
            Status::Preview => "preview",
            Status::Stable => "stable",
        }
    }
}

/// A heading of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TocEntry {
    /// Its level, 2 to 6.
    pub level: u8,
    /// Its anchor (`install` for `#install`).
    pub id: &'static str,
    /// Its words.
    pub title: &'static str,
}

/// The text of a page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Document {
    /// The page's title, which names the document where it is not drawn (a
    /// native window).
    pub title: &'static str,
    /// Its blocks in order.
    pub blocks: &'static [Block],
}

/// A block of text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Block {
    /// A heading with its anchor.
    Heading {
        /// 2 to 6.
        level: u8,
        /// Its anchor.
        id: &'static str,
        /// Its words.
        content: &'static [Inline],
    },
    /// A paragraph.
    Paragraph(&'static [Inline]),
    /// The words of a list item that is not a paragraph of its own.
    Plain(&'static [Inline]),
    /// A list.
    List {
        /// The first number of a numbered list.
        start: Option<u32>,
        /// Its items.
        items: &'static [&'static [Block]],
    },
    /// Lines of code.
    Code {
        /// The language (`rust`), or `""`.
        lang: &'static str,
        /// The code in pieces, in order.
        tokens: &'static [(Token, &'static str)],
    },
    /// A table.
    Table {
        /// Where each column's cells sit.
        align: &'static [ColumnAlign],
        /// The header cells.
        head: &'static [&'static [Inline]],
        /// The rows' cells.
        rows: &'static [&'static [&'static [Inline]]],
    },
    /// A quotation.
    Quote(&'static [Block]),
    /// A line between two parts.
    Rule,
}

/// Where a table column's cells sit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColumnAlign {
    /// Where a line starts.
    Start,
    /// In the middle.
    Center,
    /// Where a line ends (numbers).
    End,
}

/// A piece of a sentence.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Inline {
    /// Words.
    Text(&'static str),
    /// Code.
    Code(&'static str),
    /// Important words.
    Strong(&'static [Inline]),
    /// Stressed words.
    Em(&'static [Inline]),
    /// Words that no longer hold.
    Strike(&'static [Inline]),
    /// A link.
    Link {
        /// Where it goes.
        href: &'static str,
        /// Its tooltip, or `""`.
        title: &'static str,
        /// Its words.
        content: &'static [Inline],
    },
    /// An image.
    Image {
        /// Its address.
        src: &'static str,
        /// Its own size in pixels.
        size: Option<(u32, u32)>,
        /// What it shows, in words.
        alt: &'static str,
        /// Its tooltip, or `""`.
        title: &'static str,
    },
    /// A line break inside the paragraph.
    Break,
}

/// What a piece of code is. The web writes a class per kind and
/// `serge.css` colors it with a theme role, so highlighted code follows the
/// theme.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Token {
    /// Anything else, in the text's own color.
    Plain,
    /// A keyword or an operator word.
    Keyword,
    /// A string or a character.
    Str,
    /// A comment.
    Comment,
    /// A number or a named constant (`true`).
    Constant,
    /// A type, an attribute or a table's name.
    Type,
    /// A function or a macro.
    Function,
}

impl Token {
    /// Every kind that has a class.
    pub const ALL: [Token; 6] = [
        Token::Keyword,
        Token::Str,
        Token::Comment,
        Token::Constant,
        Token::Type,
        Token::Function,
    ];

    /// Its class on the web; plain code has no element of its own.
    pub const fn class(self) -> Option<&'static str> {
        Some(match self {
            Token::Plain => return None,
            Token::Keyword => "serge-kw",
            Token::Str => "serge-str",
            Token::Comment => "serge-com",
            Token::Constant => "serge-num",
            Token::Type => "serge-ty",
            Token::Function => "serge-fn",
        })
    }
}

/// The HTML inside a highlighted code block's `<code>`, the same string on
/// the server and in the browser. Its elements are not widgets, so
/// hydration has nothing to do for them.
pub fn highlighted_html(tokens: &[(Token, &str)]) -> String {
    let mut out = String::new();
    for (token, text) in tokens {
        let class = token.class();
        if let Some(class) = class {
            out.push_str("<span class=\"");
            out.push_str(class);
            out.push_str("\">");
        }
        crate::shape::escape_text(text, &mut out);
        if class.is_some() {
            out.push_str("</span>");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlighted_code_is_escaped_and_plain_code_has_no_element() {
        let html = highlighted_html(&[
            (Token::Keyword, "let"),
            (Token::Plain, " x = a < b && "),
            (Token::Str, "\"</code>\""),
        ]);
        assert_eq!(
            html,
            "<span class=\"serge-kw\">let</span> x = a &lt; b &amp;&amp; <span class=\"serge-str\">\"&lt;/code&gt;\"</span>"
        );
    }
}
