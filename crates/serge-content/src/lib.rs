//! `serge-content` — compiles an app's Markdown pages at build time
//! (`docs/01-dx-and-dsl.md` §1 "Markdown 문서"). It is a build dependency:
//! nothing of it is in the app's program or its wasm.
//!
//! ```no_run
//! // The app's `build.rs`, in `main`:
//! serge_content::build();
//! ```
//!
//! Every `.md` file of the package's `content/` folder becomes a page:
//! `content/docs/install.md` is `/docs/install`. The pages are checked, and
//! all their problems are printed with the file, the line and what to write
//! instead. The result is a Rust expression that the app includes:
//!
//! ```ignore
//! pub static PAGES: &[serge::content::Page] = serge::content!();
//! ```

mod front;
mod highlight;
mod markdown;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use hyve_diagnostics::{Diagnostic, Span};
use serge_asset::Asset;

use front::Front;
use highlight::Highlighter;
use markdown::{Heading, Taken, find_phrase};

/// The folder of a package that holds its pages.
const FOLDER: &str = "content";
/// Where the pages' images go, under `web/`: the web build ships them from
/// there like every other file of the app.
const IMAGES: &str = "web/content";
/// The first line of the `.gitignore` in [`IMAGES`]. Only a folder that has
/// it is written to, so a folder the app made is never touched.
const MARKER: &str = "# Written by serge-content: the images of content/";
/// The file the app includes (`serge::content!()`).
const OUTPUT: &str = "serge_content.rs";

/// Compiles `content/` with the defaults: [`Content::new`]`().build()`.
pub fn build() {
    Content::new().build();
}

/// How an app's pages are compiled.
#[derive(Clone, Debug, Default)]
pub struct Content {
    mounts: Vec<(String, String)>,
    forbidden: Vec<String>,
}

impl Content {
    /// Every page of `content/` at the site's root.
    pub fn new() -> Content {
        Content::default()
    }

    /// Puts the pages of one folder of `content/` at an address:
    /// `.mount("en", "/").mount("ko", "/ko")`. Folders that are not mounted
    /// are not read.
    #[must_use]
    pub fn mount(mut self, folder: &str, address: &str) -> Content {
        self.mounts.push((folder.to_owned(), address.to_owned()));
        self
    }

    /// A phrase no page may have, whatever its case and line breaks. A page
    /// that has to say it lists it in `allow_claims`.
    #[must_use]
    pub fn forbid(mut self, phrase: &str) -> Content {
        self.forbidden.push(phrase.to_owned());
        self
    }

    /// Compiles the pages of the package whose build script this is called
    /// from. A problem in a page ends the build with every problem printed.
    pub fn build(self) {
        let folder = |name: &str| {
            PathBuf::from(
                std::env::var_os(name)
                    .unwrap_or_else(|| panic!("serge-content runs in a build script: no {name}")),
            )
        };
        let (package, out) = (folder("CARGO_MANIFEST_DIR"), folder("OUT_DIR"));
        println!("cargo::rerun-if-changed={FOLDER}");
        let compiled = match self.compile(&package) {
            Ok(compiled) => compiled,
            Err(problems) => {
                eprintln!("{problems}");
                std::process::exit(1);
            }
        };
        for file in &compiled.reads {
            println!("cargo::rerun-if-changed={file}");
        }
        // Someone may delete a copied image; Cargo then runs this again.
        for image in &compiled.images {
            println!("cargo::rerun-if-changed={IMAGES}/{}", image.to);
        }
        let written = write_images(&package, &compiled.images)
            .and_then(|()| write_if_new(&out.join(OUTPUT), compiled.code.as_bytes()));
        if let Err(e) = written {
            eprintln!("serge-content: {e}");
            std::process::exit(1);
        }
    }

    /// Compiles the pages of the package at `package` without writing
    /// anything.
    pub fn compile(&self, package: &Path) -> Result<Compiled, Problems> {
        let mut problems = Problems::default();
        let pages = self.read(package, &mut problems);
        let site = Site {
            package,
            pages: &pages,
            highlighter: Highlighter::new(),
            images: RefCell::default(),
            reads: RefCell::default(),
        };
        let mut code = String::from(
            "{#[allow(unused_imports)]use ::serge::content::{Block as B,ColumnAlign as A,Document as D,Inline as I,Page as P,Status as S,TocEntry as E,Token as T};&[\n",
        );
        for page in &pages {
            let mut found = Vec::new();
            self.check(page, &pages, &mut found);
            let blocks = markdown::blocks(&site, page, &mut found);
            problems.add(page, found);
            code.push_str(&expression(page, &blocks));
            code.push_str(",\n");
        }
        code.push_str("]}\n");
        if problems.0.is_empty() {
            Ok(Compiled {
                code,
                images: site
                    .images
                    .into_inner()
                    .into_iter()
                    .map(|(to, (from, bytes))| Image { from, to, bytes })
                    .collect(),
                reads: site.reads.into_inner().into_iter().collect(),
            })
        } else {
            Err(problems)
        }
    }

    /// The pages in the order of their addresses, with their front matter
    /// and headings.
    fn read(&self, package: &Path, problems: &mut Problems) -> Vec<Source> {
        let root = package.join(FOLDER);
        let all = [(String::new(), "/".to_owned())];
        let mounts = if self.mounts.is_empty() {
            &all[..]
        } else {
            &self.mounts
        };
        let mut pages: Vec<Source> = Vec::new();
        for (folder, address) in mounts {
            let mut files = Vec::new();
            let folder = folder.trim_matches('/');
            if let Err(e) = markdown_files(&root, folder, &mut files) {
                let shown = if folder.is_empty() {
                    FOLDER.to_owned()
                } else {
                    format!("{FOLDER}/{folder}")
                };
                problems.file(shown, Diagnostic::error(format!("could not be read: {e}")));
                continue;
            }
            for file in files {
                let shown = format!("{FOLDER}/{file}");
                let text = match std::fs::read(root.join(&file)).map(String::from_utf8) {
                    Ok(Ok(text)) => text,
                    Ok(Err(_)) => {
                        problems.file(shown, Diagnostic::error("the page is not UTF-8 text"));
                        continue;
                    }
                    Err(e) => {
                        problems.file(shown, Diagnostic::error(format!("could not be read: {e}")));
                        continue;
                    }
                };
                let within = file.strip_prefix(folder).unwrap_or(&file);
                let address = match address_of(address, within.trim_start_matches('/')) {
                    Ok(address) => address,
                    Err(why) => {
                        problems.file(shown, why);
                        continue;
                    }
                };
                let mut found = Vec::new();
                let (front, body) = front::read(&text, &mut found);
                let headings = markdown::outline(&text, body, &mut found);
                let page = Source {
                    shown,
                    file,
                    address,
                    text,
                    body,
                    front,
                    headings,
                };
                if let Some(other) = pages.iter().find(|p| p.address == page.address) {
                    found.push(
                        Diagnostic::error(format!(
                            "`{}` is already the address of `{}`",
                            page.address, other.shown
                        ))
                        .with_help("rename or remove one of the two files"),
                    );
                }
                problems.add(&page, found);
                pages.push(page);
            }
        }
        pages.sort_by(|a, b| a.address.cmp(&b.address));
        pages
    }

    /// What a page says about the others, and the phrases it may not have.
    fn check(&self, page: &Source, pages: &[Source], problems: &mut Vec<Diagnostic>) {
        if let Some(of) = &page.front.translation_of {
            let original = pages.iter().find(|p| p.address == of.value);
            let (label, help) = match original {
                Some(o) if o.address == page.address => {
                    ("this page itself", "write the address of the original")
                }
                Some(o) if o.front.translation_of.is_some() => (
                    "a translation too",
                    "write the address of the page both translate",
                ),
                Some(_) => ("", ""),
                None => (
                    "no page has this address",
                    "write the original's address: \"/docs/install\"",
                ),
            };
            if !help.is_empty() {
                problems.push(
                    Diagnostic::error(format!("`{}` cannot be the original", of.value))
                        .with_label(of.span, label)
                        .with_help(help),
                );
            }
        }
        // An old address may not hide a page or lead to two.
        let mut taken = Taken::new();
        for p in pages {
            taken.insert(&p.address, &p.shown);
        }
        for p in pages.iter().take_while(|p| p.address != page.address) {
            for from in &p.front.redirect_from {
                taken.entry(&from.value).or_insert(&p.shown);
            }
        }
        for from in &page.front.redirect_from {
            if let Some(other) = taken.get(from.value.trim_end_matches('/')) {
                problems.push(
                    Diagnostic::error(format!("`{}` belongs to `{other}`", from.value))
                        .with_label(from.span, "it would lead to two places"),
                );
            }
        }
        for allowed in &page.front.allow_claims {
            if !self
                .forbidden
                .iter()
                .any(|f| f.eq_ignore_ascii_case(&allowed.value))
            {
                problems.push(
                    Diagnostic::error(format!("`{}` is not a forbidden phrase", allowed.value))
                        .with_label(allowed.span, "there is nothing to allow")
                        .with_help("remove it, or write the phrase as `build.rs` forbids it"),
                );
            }
        }
        for phrase in &self.forbidden {
            let allowed = &page.front.allow_claims;
            if allowed.iter().any(|a| a.value.eq_ignore_ascii_case(phrase)) {
                continue;
            }
            for span in find_phrase(&page.text, phrase) {
                problems.push(
                    Diagnostic::error(format!("the page says `{phrase}`"))
                        .with_label(span, "this site does not claim it")
                        .with_help(format!(
                            "say what is measured or known instead, or add `allow_claims = [{phrase:?}]` to the front matter"
                        )),
                );
            }
        }
    }
}

/// A page's file.
pub(crate) struct Source {
    /// Its path for messages (`content/docs/install.md`).
    shown: String,
    /// Its path in `content/` (`docs/install.md`).
    file: String,
    /// Its address (`/docs/install`).
    address: String,
    text: String,
    /// Where the Markdown starts.
    body: usize,
    front: Front,
    headings: Vec<Heading>,
}

/// What a page is compiled with.
pub(crate) struct Site<'a> {
    package: &'a Path,
    pages: &'a [Source],
    highlighter: Highlighter,
    /// The images to copy, by their place in [`IMAGES`].
    images: RefCell<BTreeMap<String, (PathBuf, Vec<u8>)>>,
    /// Files outside `content/` that were read.
    reads: RefCell<BTreeSet<String>>,
}

/// An image as a page shows it.
pub(crate) struct Shown {
    url: String,
    size: (u32, u32),
}

impl Site<'_> {
    /// The image `src` of `page`, or what is wrong with it and what to do.
    fn image(&self, page: &Source, src: &str) -> Result<Shown, (String, String)> {
        let beside_page = "save the file next to the page and write its path";
        if src.starts_with("//") || markdown::scheme(src).is_some() {
            return Err((
                "a page shows only the site's own images".into(),
                format!("the site's Content-Security-Policy blocks other servers: {beside_page}"),
            ));
        }
        let (path, shown, file) = if let Some(public) = src.strip_prefix('/') {
            if !public.split('/').all(plain_segment) {
                return Err((format!("`{src}` is not a file"), beside_page.into()));
            }
            let shown = format!("public/{public}");
            self.reads.borrow_mut().insert(shown.clone());
            (self.package.join(&shown), shown, None)
        } else {
            let file = beside(&page.file, src).ok_or_else(|| {
                (
                    format!("`{src}` is not a file of `content/`"),
                    beside_page.into(),
                )
            })?;
            let shown = format!("{FOLDER}/{file}");
            (self.package.join(&shown), shown, Some(file))
        };
        let bytes = std::fs::read(&path).map_err(|e| {
            let why = if e.kind() == std::io::ErrorKind::NotFound {
                format!("there is no image `{shown}`")
            } else {
                format!("`{shown}` could not be read: {e}")
            };
            (
                why,
                format!("{beside_page}, or `/name.png` for a file of `public/`"),
            )
        })?;
        let asset = Asset::of(&shown, &bytes).map_err(|why| (why, beside_page.into()))?;
        let Some(size) = asset.size else {
            return Err((
                format!("`{shown}` is not an image"),
                "a page shows PNG, JPEG, GIF, WebP, AVIF and SVG files".into(),
            ));
        };
        let url = match file {
            Some(file) => {
                self.images.borrow_mut().insert(file, (path, bytes));
                asset.url
            }
            None => src.to_owned(),
        };
        Ok(Shown { url, size })
    }
}

/// Compiled pages.
#[derive(Debug)]
pub struct Compiled {
    /// The Rust expression `serge::content!()` includes.
    pub code: String,
    /// The images the pages show.
    pub images: Vec<Image>,
    /// Files outside `content/` the pages depend on, from the package.
    pub reads: Vec<String>,
}

/// An image of a page.
#[derive(Debug)]
pub struct Image {
    /// The file.
    pub from: PathBuf,
    /// Its place in the app's `web/content/` folder.
    pub to: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// What is wrong with the pages. Its text has every problem with its file,
/// line and column, the line itself and how to put it right.
#[derive(Default)]
pub struct Problems(Vec<(String, String, Diagnostic)>);

impl Problems {
    fn add(&mut self, page: &Source, mut found: Vec<Diagnostic>) {
        found.sort_by_key(|d| d.primary_span().map_or(0, |s| s.start));
        for d in found {
            self.0.push((page.shown.clone(), page.text.clone(), d));
        }
    }

    fn file(&mut self, shown: String, problem: Diagnostic) {
        self.0.push((shown, String::new(), problem));
    }

    /// `file:line:column: message` for each problem, in the order of the
    /// text.
    pub fn lines(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|(file, source, d)| {
                let (line, column) = place(source, d.primary_span().unwrap_or_default());
                format!("{file}:{line}:{column}: {}", d.message())
            })
            .collect()
    }
}

/// The line and column of a span's start, from 1; columns count characters.
fn place(source: &str, span: Span) -> (usize, usize) {
    let before = &source[..span.start.min(source.len())];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count() + 1)
}

impl fmt::Display for Problems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (file, source, d) in &self.0 {
            writeln!(f, "{}", d.render(file, source).trim_end())?;
        }
        let n = self.0.len();
        let s = if n == 1 { "" } else { "s" };
        write!(
            f,
            "serge-content: {n} problem{s} in the pages of `{FOLDER}/`"
        )
    }
}

impl fmt::Debug for Problems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// A page as a value of `serge_core::content::Page`.
fn expression(page: &Source, blocks: &str) -> String {
    let strings = |items: &[hyve_parser::Spanned<String>]| {
        let items: Vec<String> = items.iter().map(|s| format!("{:?}", s.value)).collect();
        format!("&[{}]", items.join(","))
    };
    let front = &page.front;
    let status = match front.status.as_deref() {
        Some("alpha") => "Some(S::Alpha)",
        Some("preview") => "Some(S::Preview)",
        Some("stable") => "Some(S::Stable)",
        _ => "None",
    };
    let toc: Vec<String> = page
        .headings
        .iter()
        .map(|h| format!("E{{level:{},id:{:?},title:{:?}}}", h.level, h.id, h.title))
        .collect();
    format!(
        "P{{path:{:?},title:{title:?},description:{:?},status:{status},updated:{:?},translation_of:{:?},allow_claims:{},redirect_from:{},toc:&[{}],body:D{{title:{title:?},blocks:{blocks}}}}}",
        page.address,
        front.description,
        front.updated,
        front.translation_of.as_ref().map(|s| &s.value),
        strings(&front.allow_claims),
        strings(&front.redirect_from),
        toc.join(","),
        title = front.title,
    )
}

/// The `.md` files under `root/folder`, as paths from `root` with `/`.
fn markdown_files(root: &Path, folder: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(root.join(folder))?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let path = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        if entry.file_type()?.is_dir() {
            markdown_files(root, &path, out)?;
        } else if name.ends_with(".md") {
            out.push(path);
        }
    }
    Ok(())
}

/// The address of `file` (a path in a mounted folder) under `base`.
fn address_of(base: &str, file: &str) -> Result<String, Diagnostic> {
    let name = file.strip_suffix(".md").unwrap_or(file);
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    parts.extend(name.split('/'));
    if parts.last() == Some(&"index") {
        parts.pop();
    }
    if let Some(bad) = parts.iter().find(|p| !plain_segment(p)) {
        return Err(
            Diagnostic::error(format!("`{bad}` cannot be a part of an address")).with_help(
                "name files and folders with ASCII letters, digits, `-`, `.`, `_` and `~`",
            ),
        );
    }
    if parts.last().is_some_and(|p| p.contains('.')) {
        return Err(
            Diagnostic::error("the page's address would end like a file's (`/v1.2`)")
                .with_help("name the file without a `.` before `.md`"),
        );
    }
    Ok(format!("/{}", parts.join("/")))
}

/// Characters of an address that are also a file name on every host, as the
/// static export asks for.
pub(crate) fn plain_segment(s: &str) -> bool {
    !s.is_empty()
        && !matches!(s, "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

/// The path in `content/` that `path` is, seen from `file`; `None` when it
/// leaves the folder.
pub(crate) fn beside(file: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            "" => return None,
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Copies the images into `web/content/` and removes what an earlier build
/// put there and no page shows now. A file that is the same is left alone,
/// so nothing that watches `web/` starts again.
fn write_images(package: &Path, images: &[Image]) -> Result<(), String> {
    let dir = package.join(IMAGES);
    let ignore = dir.join(".gitignore");
    let ours = std::fs::read_to_string(&ignore).is_ok_and(|s| s.starts_with(MARKER));
    let empty = std::fs::read_dir(&dir).map_or(true, |mut d| d.next().is_none());
    if !ours && !empty {
        return Err(format!(
            "`{IMAGES}/` holds files that serge-content did not write: it needs the folder for the images of `{FOLDER}/`; move them to another folder of `web/`"
        ));
    }
    if !ours && images.is_empty() {
        return Ok(());
    }
    let failed = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    write_if_new(&ignore, format!("{MARKER}\n*\n").as_bytes())?;
    for image in images {
        let to = dir.join(&image.to);
        if write_if_new(&to, &image.bytes)? {
            continue;
        }
        // As old as its source: a copy newer than this run would make Cargo
        // run the build script once more.
        let time = std::fs::metadata(&image.from).and_then(|m| m.modified());
        let set = time.and_then(|t| {
            std::fs::File::options()
                .write(true)
                .open(&to)?
                .set_modified(t)
        });
        set.map_err(|e| failed(&to, e))?;
    }
    let keep: BTreeSet<PathBuf> = images
        .iter()
        .map(|i| dir.join(&i.to))
        .chain([ignore])
        .collect();
    remove_others(&dir, &keep).map_err(|e| failed(&dir, e))
}

/// Removes the files under `dir` that are not in `keep`, and the folders
/// that leaves empty.
fn remove_others(dir: &Path, keep: &BTreeSet<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        // Another run of the script may be writing it (`write_if_new`).
        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        if entry.file_type()?.is_dir() {
            remove_others(&path, keep)?;
            if std::fs::read_dir(&path)?.next().is_none() {
                std::fs::remove_dir(&path)?;
            }
        } else if !keep.contains(&path) {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// Writes `bytes` to `path` unless it has them. The wasm build and the
/// host's may run this at once, so the file appears whole. Says whether the
/// file was there already.
fn write_if_new(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(true);
    }
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(failed)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let fresh = dir.join(format!(".{name}.{}", std::process::id()));
    std::fs::write(&fresh, bytes).map_err(failed)?;
    std::fs::rename(&fresh, path).map_err(failed)?;
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_images_follow_the_pages_and_leave_other_files_alone() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.png");
        std::fs::write(&source, "a").unwrap();
        let image = |to: &str, bytes: &str| Image {
            from: source.clone(),
            to: to.into(),
            bytes: bytes.into(),
        };
        let at = |name: &str| dir.path().join(IMAGES).join(name);
        let modified = |path: &Path| std::fs::metadata(path).unwrap().modified().unwrap();

        // A package without images gets no folder.
        write_images(dir.path(), &[]).unwrap();
        assert!(!dir.path().join("web").exists());

        write_images(dir.path(), &[image("docs/a.png", "a"), image("b.png", "b")]).unwrap();
        assert_eq!(std::fs::read(at("docs/a.png")).unwrap(), b"a");
        assert_eq!(modified(&at("docs/a.png")), modified(&source));
        let ignored = std::fs::read_to_string(at(".gitignore")).unwrap();
        assert!(
            ignored.starts_with(MARKER) && ignored.ends_with("\n*\n"),
            "{ignored}"
        );

        // The same again writes nothing; what no page shows goes, with the
        // folder it leaves empty.
        let old = std::time::SystemTime::UNIX_EPOCH;
        let file = std::fs::File::options()
            .write(true)
            .open(at("b.png"))
            .unwrap();
        file.set_modified(old).unwrap();
        write_images(dir.path(), &[image("b.png", "b")]).unwrap();
        assert_eq!(modified(&at("b.png")), old);
        assert!(!at("docs").exists());

        // Nor is what another run is writing at the same time.
        std::fs::write(at(".b.png.7"), "half").unwrap();
        write_images(dir.path(), &[]).unwrap();
        assert!(at(".b.png.7").exists() && !at("b.png").exists());

        // A folder of the app's own is not touched.
        let other = tempfile::tempdir().unwrap();
        let theirs = other.path().join(IMAGES).join("mine.png");
        std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        std::fs::write(&theirs, "mine").unwrap();
        let refused = write_images(other.path(), &[image("b.png", "b")]).unwrap_err();
        assert!(refused.contains("`web/content/` holds files"), "{refused}");
        assert_eq!(std::fs::read(theirs).unwrap(), b"mine");
    }
}
