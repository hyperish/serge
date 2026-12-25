//! A folder of pages through the compiler: the expression it makes, the
//! images it copies, and where each problem is.
#![allow(missing_docs)]

use std::path::{Path, PathBuf};

use serge_content::{Compiled, Content};

/// The compiled pages of `tests/site`. `crates/serge/tests` draws them on
/// the server and in the browser, so one Markdown file is checked from its
/// text to both renderers' HTML. `SERGE_BLESS=1` rewrites it.
const EXPRESSION: &str = "../serge/tests/support/document.in";

fn site() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/site")
}

fn compile(content: &Content, package: &Path) -> Compiled {
    content.compile(package).unwrap_or_else(|p| panic!("{p}"))
}

#[test]
fn the_pages_are_the_expression_the_renderers_draw() {
    let compiled = compile(&Content::new().forbid("Faster than Bun"), &site());
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(EXPRESSION);
    if std::env::var_os("SERGE_BLESS").is_some() {
        std::fs::write(&file, &compiled.code).unwrap();
    }
    // A package alone has no sibling to compare with.
    if file.parent().unwrap().is_dir() {
        let before = std::fs::read_to_string(&file).expect("fixture (run with SERGE_BLESS=1)");
        assert_eq!(
            compiled.code, before,
            "the compiled pages changed; rerun with SERGE_BLESS=1 if intended"
        );
    }
    let copied: Vec<_> = compiled.images.iter().map(|i| i.to.as_str()).collect();
    assert_eq!(copied, ["docs/img/flow.svg"]);
    assert_eq!(compiled.reads, ["public/logo.svg"]);
}

/// A package with these files in `content/`.
fn package(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join("content").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

const FRONT: &str = "+++\ntitle = \"A page\"\ndescription = \"Fifty characters at the least, which this line has.\"\n+++\n";

fn problems(content: &Content, files: &[(&str, &str)]) -> Vec<String> {
    let dir = package(files);
    match content.compile(dir.path()) {
        Ok(_) => Vec::new(),
        Err(p) => p.lines(),
    }
}

/// The problems of a text after [`FRONT`]; its first line is line 5.
fn in_text(text: &str) -> Vec<String> {
    problems(&Content::new(), &[("a.md", &format!("{FRONT}{text}"))])
}

#[test]
fn front_matter_problems_are_on_their_line() {
    let front = |lines: &str| problems(&Content::new(), &[("a.md", lines)]);
    let description = "description = \"Fifty characters at the least, which this line has.\"\n";
    let with = |line: &str| {
        front(&format!(
            "+++\ntitle = \"A\"\n{description}{line}\n+++\nText.\n"
        ))
    };
    assert_eq!(with("status = \"alpha\""), [""; 0]);
    for (line, want) in [
        ("titel = \"x\"", "content/a.md:4:1: unknown key `titel`"),
        (
            "status = \"beta\"",
            "content/a.md:4:10: `beta` is not a status",
        ),
        (
            "updated = \"2026-02-30\"",
            "content/a.md:4:11: `2026-02-30` is not a date",
        ),
        (
            "updated = 2026",
            "content/a.md:4:11: `updated` takes a string in quotes",
        ),
        (
            "redirect_from = \"/x\"",
            "content/a.md:4:17: `redirect_from` takes a list of strings",
        ),
        (
            "redirect_from = [\"x\"]",
            "content/a.md:4:18: `x` is not an old address",
        ),
        (
            "redirect_from = [\"/x\", \"/x\"]",
            "content/a.md:4:24: `/x` is there twice",
        ),
        (
            "redirect_from = [\"/a\"]",
            "content/a.md:4:18: `/a` belongs to `content/a.md`",
        ),
        (
            "translation_of = \"/a\"",
            "content/a.md:4:18: `/a` cannot be the original",
        ),
        (
            "translation_of = \"/b\"",
            "content/a.md:4:18: `/b` cannot be the original",
        ),
        (
            "allow_claims = [\"best\"]",
            "content/a.md:4:17: `best` is not a forbidden phrase",
        ),
    ] {
        assert_eq!(with(line), [want], "{line}");
    }
    assert_eq!(
        front("Text.\n"),
        ["content/a.md:1:1: the page has no front matter"]
    );
    assert_eq!(
        front("+++\ntitle = \"A\"\n"),
        ["content/a.md:1:1: the front matter does not end"]
    );
    assert_eq!(
        front(&format!(
            "+++\ntitle = \"{}\"\ndescription = \"Short.\"\n+++\n",
            "x".repeat(61)
        )),
        [
            "content/a.md:2:9: `title` takes 1 to 60 characters",
            "content/a.md:3:15: `description` takes 50 to 160 characters",
        ]
    );
    // Characters, not bytes: these 60 letters are 180 bytes.
    let korean = format!("+++\ntitle = \"{}\"\n{description}+++\n", "가".repeat(60));
    assert_eq!(front(&korean), [""; 0]);
    let broken = front("+++\ntitle = \"A\ndescription = 1\n+++\n");
    assert!(broken[0].starts_with("content/a.md:2:"), "{broken:?}");
    // Windows line breaks count the same.
    let crlf = front(&format!(
        "+++\r\ntitle = \"A\"\r\n{}\r\nx = 1\r\n+++\r\n",
        description.trim()
    ));
    assert_eq!(crlf, ["content/a.md:4:1: unknown key `x`"]);
}

#[test]
fn text_problems_are_on_their_line() {
    for (text, want) in [
        ("# Title", "5:1: the text has a level 1 heading"),
        (
            "## A\n\n#### B",
            "7:1: a level 4 heading follows a level 2 heading",
        ),
        ("### B", "5:1: a level 3 heading follows the title"),
        (
            "## A {.big}",
            "5:1: a heading takes only an anchor in braces",
        ),
        (
            "## A {#x}\n\n## B {#x}",
            "7:1: two headings have the anchor `x`",
        ),
        ("## !?", "5:1: no anchor can be made from this heading"),
        ("Text\n\n<div>x</div>", "7:1: HTML is not supported"),
        ("one<br>two", "5:4: HTML is not supported"),
        ("- [ ] do it", "5:3: task lists are not supported"),
        (
            "> [!NOTE]\n> Mind.",
            "5:1: notes such as `[!NOTE]` are not supported",
        ),
        ("[a][nowhere]", "5:1: nothing defines the link `[nowhere]`"),
        ("[](https://a.co)", "5:1: a link has no words"),
        ("a [b](c.md)", "5:3: there is no page `c.md`"),
        ("[b](a.md#x)", "5:1: no heading has the anchor `#x`"),
        (
            "## Install\n\n[b](#instal)",
            "7:1: no heading has the anchor `#instal`",
        ),
        ("[b](/a#x)", "5:1: no heading has the anchor `#x`"),
        (
            "[b](javascript:x)",
            "5:1: a link cannot lead to `javascript:`",
        ),
        ("[b](//a.co)", "5:1: a link has no scheme"),
        ("[b](install)", "5:1: `install` is not a page or an address"),
        ("![](x.png)", "5:1: an image has no description"),
        ("![x](x.png)", "5:1: there is no image `content/x.png`"),
        (
            "![x](../x.png)",
            "5:1: `../x.png` is not a file of `content/`",
        ),
        (
            "![x](https://a.co/x.png)",
            "5:1: a page shows only the site's own images",
        ),
        ("![x](a.md)", "5:1: `content/a.md` is not an image"),
        (
            "```rsut\nx\n```",
            "5:1: `rsut` is not a language serge highlights",
        ),
        (
            "```rust,ignore\nx\n```",
            "5:1: `rust,ignore` is not a language serge highlights",
        ),
    ] {
        let found = in_text(text);
        assert_eq!(
            found[0],
            format!("content/a.md:{want}"),
            "{text:?}: {found:?}"
        );
    }
    let notes = in_text("Text[^1].\n\n[^1]: Note.");
    assert_eq!(
        notes,
        [
            "content/a.md:5:5: footnotes are not supported",
            "content/a.md:7:1: footnotes are not supported",
        ]
    );
    // Brackets in a sentence are not a link.
    assert_eq!(in_text("An array `a[0]` or [optional] words."), [""; 0]);
}

#[test]
fn a_problem_shows_the_line_and_what_to_write() {
    let dir = package(&[("a.md", &format!("{FRONT}See [b](b.md).\n"))]);
    let all = Content::new().compile(dir.path()).unwrap_err().to_string();
    for part in [
        "content/a.md:5:5",
        "See [b](b.md).",
        "write its path from this file",
        "1 problem in",
    ] {
        assert!(all.contains(part), "missing {part} in\n{all}");
    }
}

#[test]
fn a_forbidden_phrase_is_on_its_line_unless_the_page_may_say_it() {
    let content = Content::new()
        .forbid("production-ready")
        .forbid("faster than bun");
    let text = format!("{FRONT}It is Production-Ready, and faster\nthan bun.\n");
    assert_eq!(
        problems(&content, &[("a.md", &text)]),
        [
            "content/a.md:5:7: the page says `production-ready`",
            "content/a.md:5:29: the page says `faster than bun`",
        ]
    );
    let allowed = text.replacen(
        "+++\nIt",
        "allow_claims = [\"production-ready\", \"faster than bun\"]\n+++\nIt",
        1,
    );
    assert_eq!(problems(&content, &[("a.md", &allowed)]), [""; 0]);
}

#[test]
fn folders_are_mounted_and_pages_point_at_each_other() {
    let content = Content::new().mount("en", "/").mount("ko", "/ko");
    let page =
        |extra: &str, text: &str| FRONT.replacen("+++\n", &format!("+++\n{extra}"), 1) + text;
    let en = page("", "## Install\n\n[the other](../../ko/docs/a.md#설치)\n");
    let ko = page("translation_of = \"/docs/a\"\n", "## 설치\n\n글.\n");
    let dir = package(&[
        ("en/docs/a.md", &en),
        ("ko/docs/a.md", &ko),
        ("draft.md", "not read"),
    ]);
    let code = compile(&content, dir.path()).code;
    assert!(
        code.contains(r#"path:"/docs/a""#) && code.contains(r#"path:"/ko/docs/a""#),
        "{code}"
    );
    assert!(code.contains(r##"href:"/ko/docs/a#설치""##), "{code}");
    assert!(code.contains(r#"translation_of:Some("/docs/a")"#), "{code}");

    let same = [("docs.md", FRONT), ("docs/index.md", FRONT)];
    assert_eq!(
        problems(&Content::new(), &same),
        ["content/docs.md:1:1: `/docs` is already the address of `content/docs/index.md`"]
    );
    let two = page("redirect_from = [\"/old\"]\n", "");
    assert_eq!(
        problems(&Content::new(), &[("a.md", &two), ("b.md", &two)]),
        ["content/b.md:2:18: `/old` belongs to `content/a.md`"]
    );
    for (name, why) in [
        ("a b.md", "`a b` cannot be a part of an address"),
        ("설치.md", "`설치` cannot be a part of an address"),
        (
            "v1.2.md",
            "the page's address would end like a file's (`/v1.2`)",
        ),
    ] {
        assert_eq!(
            problems(&Content::new(), &[(name, FRONT)]),
            [format!("content/{name}:1:1: {why}")]
        );
    }
}
