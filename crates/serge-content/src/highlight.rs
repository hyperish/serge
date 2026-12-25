//! Code in pieces: syntect reads it with a grammar, and its scopes become
//! the few kinds of token serge styles (`serge_core::content::Token`).
//!
//! The languages are the ones whose grammar has its source and license in
//! `docs/02-architecture.md` "하이라이팅 문법".

use syntect::parsing::{
    ParseState, Scope, ScopeStack, SyntaxDefinition, SyntaxSet, SyntaxSetBuilder,
};
use syntect::util::LinesWithEndings;

/// A language: its name in the page (`language-rust`), other names a fence
/// may use, and its grammar in the set that has it.
struct Language {
    name: &'static str,
    aliases: &'static [&'static str],
    grammar: Grammar,
}

enum Grammar {
    /// In syntect's own set, by this name.
    Packaged(&'static str),
    /// In `syntaxes/`, by this name.
    Own(&'static str),
    /// Nothing is highlighted.
    Plain,
}

const LANGUAGES: &[Language] = &[
    Language {
        name: "rust",
        aliases: &["rs"],
        grammar: Grammar::Packaged("Rust"),
    },
    Language {
        name: "toml",
        aliases: &[],
        grammar: Grammar::Own("TOML"),
    },
    Language {
        name: "sh",
        aliases: &["bash", "shell", "zsh"],
        grammar: Grammar::Packaged("Bourne Again Shell (bash)"),
    },
    Language {
        name: "ts",
        aliases: &["typescript"],
        grammar: Grammar::Own("TypeScript"),
    },
    Language {
        name: "js",
        aliases: &["javascript", "mjs"],
        grammar: Grammar::Packaged("JavaScript"),
    },
    Language {
        name: "json",
        aliases: &[],
        grammar: Grammar::Packaged("JSON"),
    },
    Language {
        name: "sql",
        aliases: &[],
        grammar: Grammar::Packaged("SQL"),
    },
    Language {
        name: "text",
        aliases: &["txt", "plain"],
        grammar: Grammar::Plain,
    },
];

/// The names a fence may use, for a message.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    LANGUAGES.iter().map(|l| l.name)
}

/// Every name, other names included, to find what a typo meant.
pub(crate) fn all_names() -> impl Iterator<Item = &'static str> {
    LANGUAGES
        .iter()
        .flat_map(|l| std::iter::once(l.name).chain(l.aliases.iter().copied()))
}

/// A variant of `serge_core::content::Token`, by name.
pub(crate) type Token = &'static str;
const PLAIN: Token = "Plain";

pub(crate) struct Highlighter {
    packaged: SyntaxSet,
    own: SyntaxSet,
}

impl Highlighter {
    pub(crate) fn new() -> Highlighter {
        let mut own = SyntaxSetBuilder::new();
        for source in [
            include_str!("../syntaxes/TOML.sublime-syntax"),
            include_str!("../syntaxes/TypeScript.sublime-syntax"),
        ] {
            own.add(SyntaxDefinition::load_from_str(source, true, None).expect("our own grammar"));
        }
        Highlighter {
            packaged: SyntaxSet::load_defaults_newlines(),
            own: own.build(),
        }
    }

    /// The language's name and the code in pieces, or `None` when there is
    /// no such language.
    pub(crate) fn highlight(
        &self,
        lang: &str,
        code: &str,
    ) -> Option<(&'static str, Vec<(Token, String)>)> {
        let language = LANGUAGES
            .iter()
            .find(|l| l.name == lang || l.aliases.contains(&lang))?;
        let (set, name) = match language.grammar {
            Grammar::Packaged(name) => (&self.packaged, name),
            Grammar::Own(name) => (&self.own, name),
            Grammar::Plain => return Some((language.name, plain(code))),
        };
        let syntax = set.find_syntax_by_name(name).expect("a listed grammar");
        let mut state = ParseState::new(syntax);
        let mut stack = ScopeStack::new();
        let mut out = Vec::new();
        for line in LinesWithEndings::from(code) {
            let Ok(ops) = state.parse_line(line, set) else {
                // A grammar that fails leaves the code readable.
                return Some((language.name, plain(code)));
            };
            let mut start = 0;
            for (at, op) in ops {
                piece(&mut out, &stack, &line[start..at]);
                start = at;
                if stack.apply(&op).is_err() {
                    return Some((language.name, plain(code)));
                }
            }
            piece(&mut out, &stack, &line[start..]);
        }
        Some((language.name, joined(out)))
    }
}

/// Code in the text's own color.
pub(crate) fn plain(code: &str) -> Vec<(Token, String)> {
    if code.is_empty() {
        Vec::new()
    } else {
        vec![(PLAIN, code.to_owned())]
    }
}

fn piece(out: &mut Vec<(Token, String)>, stack: &ScopeStack, text: &str) {
    if text.is_empty() {
        return;
    }
    let token = token(stack.as_slice(), text);
    match out.last_mut() {
        Some((last, words)) if *last == token => words.push_str(text),
        _ => out.push((token, text.to_owned())),
    }
}

/// Joins pieces of one kind with only spaces between them (`pub fn`): an
/// element fewer in the page.
fn joined(pieces: Vec<(Token, String)>) -> Vec<(Token, String)> {
    let mut out: Vec<(Token, String)> = Vec::with_capacity(pieces.len());
    for (token, text) in pieces {
        if token != PLAIN
            && out.len() >= 2
            && out[out.len() - 1].0 == PLAIN
            && out[out.len() - 1].1.bytes().all(|b| b == b' ')
            && out[out.len() - 2].0 == token
        {
            let (_, space) = out.pop().expect("two pieces");
            let last = out.last_mut().expect("a piece");
            last.1.push_str(&space);
            last.1.push_str(&text);
        } else {
            out.push((token, text));
        }
    }
    out
}

/// What the innermost scope with a meaning says the text is.
fn token(stack: &[Scope], text: &str) -> Token {
    let names: Vec<String> = stack.iter().map(|s| s.build_string()).collect();
    // A key of a JSON object is a string there, and a name to a reader.
    if names
        .iter()
        .any(|n| n.starts_with("meta.structure.dictionary.key"))
        && names.iter().any(|n| n.starts_with("string."))
    {
        return "Type";
    }
    for name in names.iter().rev() {
        let is = |prefixes: &[&str]| {
            prefixes.iter().any(|p| {
                name.strip_prefix(p)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            })
        };
        if is(&["comment"]) {
            return "Comment";
        }
        // Escapes belong to their string.
        if is(&["constant.character.escape", "constant.other.placeholder"]) {
            continue;
        }
        if is(&["string", "constant.character"]) {
            return "Str";
        }
        // `${..}` in a template string is code again.
        if is(&["source.embedded", "meta.template.expression"]) || name.ends_with(".embedded.js") {
            return PLAIN;
        }
        if is(&["constant.numeric", "constant.language", "constant.other"]) {
            return "Constant";
        }
        if is(&["keyword.operator"]) {
            // `and`, `typeof`; not `=`.
            return if text.chars().any(char::is_alphabetic) {
                "Keyword"
            } else {
                PLAIN
            };
        }
        if is(&["keyword", "storage"]) {
            return "Keyword";
        }
        if is(&[
            "entity.name.function",
            "variable.function",
            "support.function",
            "support.macro",
            "entity.name.macro",
        ]) {
            return "Function";
        }
        if is(&[
            "entity.name",
            "entity.other.attribute-name",
            "entity.other.inherited-class",
            "support.type",
            "support.class",
            "variable.annotation",
        ]) {
            return "Type";
        }
    }
    PLAIN
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `keyword[fn] function[main]…`: the pieces that are not plain.
    fn shown(lang: &str, code: &str) -> String {
        let (_, pieces) = Highlighter::new().highlight(lang, code).unwrap();
        let whole: String = pieces.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(whole, code, "the code changed");
        pieces
            .iter()
            .filter(|(t, _)| *t != PLAIN)
            .map(|(t, text)| format!("{t}[{}]", text.trim()))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn each_language_marks_what_a_reader_looks_for() {
        for (lang, code, want) in [
            (
                "rust",
                "/// Doc.\n#[component]\npub fn Home(n: &u32) {\n    let x = \"a\\n{b}\"; // why\n    if n > 1.5 { return MAX; }\n}\n",
                "Comment[/// Doc.] Type[component] Keyword[pub fn] Function[Home] Keyword[u32] Keyword[let] Str[\"a\\n{b}\"] Comment[// why] Keyword[if] Constant[1.5] Keyword[return] Constant[MAX]",
            ),
            (
                "toml",
                "[package]\nname = \"a\" # note\n\"quoted key\" = 'b'\nn = 1_000\nok = true\nlist = [\"x\", 2]\nd = { path = \"..\" }\n[[bin]]\n",
                "Type[package] Str[\"a\"] Comment[# note] Str['b'] Constant[1_000] Constant[true] Str[\"x\"] Constant[2] Str[\"..\"] Type[bin]",
            ),
            (
                "bash",
                "# get it\ncargo install hyve --version \"$V\"\nif true; then echo 'hi'; fi\n",
                "Comment[# get it] Function[cargo] Str[\"$V\"] Keyword[if] Function[true] Keyword[then] Function[echo] Str['hi'] Keyword[fi]",
            ),
            (
                "ts",
                "import { a } from \"./a\";\nexport async function run<T>(x: number): Promise<void> {\n  const s = `n ${m.get(x) ?? {a: 1}} end`;\n  m.delete(s); return new Foo(0x1f, true);\n}\n",
                "Keyword[import] Keyword[from] Str[\"./a\"] Keyword[export async function] Type[T] Type[number] Type[Promise] Type[void] Keyword[const] Str[`n ${] Function[get] Constant[1] Str[} end`] Function[delete] Keyword[return new] Function[Foo] Constant[0x1f] Constant[true]",
            ),
            (
                "js",
                "const a = `x ${b(1)}`; /* c */ function f() { return null }\n",
                "Keyword[const] Str[`x] Function[b] Constant[1] Str[`] Comment[/* c */] Keyword[function] Function[f] Keyword[return] Constant[null]",
            ),
            (
                "json",
                "{\"a\": [1, true, \"s\"]}\n",
                "Type[\"a\"] Constant[1] Constant[true] Str[\"s\"]",
            ),
            (
                "sql",
                "-- all\nSELECT count(*) FROM users WHERE name = 'x' AND n > 3;\n",
                "Comment[-- all] Keyword[SELECT] Function[count] Keyword[FROM] Keyword[WHERE] Str['x'] Keyword[AND] Constant[3]",
            ),
            ("text", "let it = \"be\"\n", ""),
        ] {
            assert_eq!(shown(lang, code), want, "{lang}");
        }
        assert!(Highlighter::new().highlight("rsut", "").is_none());
    }
}
