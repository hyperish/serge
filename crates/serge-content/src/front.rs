//! A page's front matter: TOML between two `+++` lines at the start of the
//! file. Every problem points at its place in the `.md` file.

use hyve_diagnostics::{Diagnostic, Span, suggest};
use hyve_parser::{Spanned, TomlTable, TomlValue, parse_toml};

const FENCE: &str = "+++";
const KEYS: [&str; 7] = [
    "title",
    "description",
    "status",
    "updated",
    "translation_of",
    "allow_claims",
    "redirect_from",
];
const STATUSES: [&str; 3] = ["alpha", "preview", "stable"];

/// What the front matter says. Spans are in the whole file.
#[derive(Default, Debug)]
pub(crate) struct Front {
    pub title: String,
    pub description: String,
    pub status: Option<String>,
    pub updated: Option<String>,
    pub translation_of: Option<Spanned<String>>,
    pub allow_claims: Vec<Spanned<String>>,
    pub redirect_from: Vec<Spanned<String>>,
    /// The front matter with its fences.
    pub span: Option<Span>,
}

/// Reads the front matter of `source` and says where the text starts.
/// What could be read is returned with the problems, so that the text is
/// checked too.
pub(crate) fn read(source: &str, problems: &mut Vec<Diagnostic>) -> (Front, usize) {
    let mut front = Front::default();
    let bom = source.len() - source.trim_start_matches('\u{feff}').len();
    let first = line(source, bom);
    if source[first.range()].trim_end() != FENCE {
        problems.push(
            Diagnostic::error("the page has no front matter")
                .with_label(first, "the first line must be `+++`")
                .with_help("start the file with\n+++\ntitle = \"..\"\ndescription = \"..\"\n+++"),
        );
        return (front, bom);
    }
    let start = first.end;
    let mut at = start;
    let end = loop {
        if at >= source.len() {
            problems.push(
                Diagnostic::error("the front matter does not end")
                    .with_label(trimmed(source, first), "it starts here")
                    .with_help("write a line with only `+++` after its last key"),
            );
            return (front, source.len());
        }
        let l = line(source, at);
        if source[l.range()].trim_end() == FENCE {
            break l;
        }
        at = l.end;
    };
    front.span = Some(Span::new(bom, end.end));
    match parse_toml(&source[start..end.start]) {
        Err(problem) => problems.push(problem.offset(start)),
        Ok(table) => Reader {
            table: &table,
            offset: start,
            fence: trimmed(source, first),
            problems,
        }
        .fill(&mut front),
    }
    (front, end.end)
}

/// The line at `at`, with its line break.
fn line(source: &str, at: usize) -> Span {
    let end = source[at..].find('\n').map_or(source.len(), |i| at + i + 1);
    Span::new(at, end)
}

fn trimmed(source: &str, span: Span) -> Span {
    Span::new(
        span.start,
        span.start + source[span.range()].trim_end().len(),
    )
}

struct Reader<'a> {
    table: &'a TomlTable,
    offset: usize,
    /// Where the front matter starts, for what is not there.
    fence: Span,
    problems: &'a mut Vec<Diagnostic>,
}

impl Reader<'_> {
    fn fill(mut self, front: &mut Front) {
        for (key, _) in self.table.entries() {
            if !KEYS.contains(&key.value.as_str()) {
                let mut problem = Diagnostic::error(format!("unknown key `{}`", key.value))
                    .with_label(key.span.offset(self.offset), "not a key of front matter");
                problem = match suggest(&key.value, KEYS) {
                    Some(near) => problem.with_help(format!("did you mean `{near}`?")),
                    None => problem.with_help(format!("the keys are {}", KEYS.join(", "))),
                };
                self.problems.push(problem);
            }
        }
        front.title = self.words("title", 1, 60);
        front.description = self.words("description", 50, 160);
        front.status = self.text("status").and_then(|s| {
            if STATUSES.contains(&s.value.as_str()) {
                return Some(s.value);
            }
            let names = STATUSES.map(|n| format!("\"{n}\"")).join(", ");
            self.problems.push(
                Diagnostic::error(format!("`{}` is not a status", s.value))
                    .with_label(s.span, "how finished what the page describes is")
                    .with_help(format!("write one of {names}")),
            );
            None
        });
        front.updated = self.text("updated").and_then(|s| {
            if is_date(&s.value) {
                return Some(s.value);
            }
            self.problems.push(
                Diagnostic::error(format!("`{}` is not a date", s.value))
                    .with_label(s.span, "the day the page was last changed")
                    .with_help("write the year, the month and the day: \"2026-12-25\""),
            );
            None
        });
        front.translation_of = self.text("translation_of");
        front.allow_claims = self.list("allow_claims");
        front.redirect_from = self.list("redirect_from");
        for (i, from) in front.redirect_from.iter().enumerate() {
            let plain = from
                .value
                .strip_prefix('/')
                .is_some_and(|rest| !rest.is_empty() && rest.split('/').all(crate::plain_segment));
            if !plain {
                self.problems.push(
                    Diagnostic::error(format!("`{}` is not an old address", from.value))
                        .with_label(from.span, "an address that led to this page before")
                        .with_help("write a path of the site: \"/old/page\""),
                );
            } else if front.redirect_from[..i]
                .iter()
                .any(|o| o.value == from.value)
            {
                self.problems.push(
                    Diagnostic::error(format!("`{}` is there twice", from.value))
                        .with_label(from.span, "remove one"),
                );
            }
        }
    }

    fn wrong(&mut self, key: &str, value: &Spanned<TomlValue>, takes: &str) {
        self.problems.push(
            Diagnostic::error(format!("`{key}` takes {takes}"))
                .with_label(value.span.offset(self.offset), format!("not {takes}")),
        );
    }

    /// The string `key`, if it is there and is one.
    fn text(&mut self, key: &str) -> Option<Spanned<String>> {
        let value = self.table.get(key)?;
        let TomlValue::String(s) = &value.value else {
            self.wrong(key, value, "a string in quotes");
            return None;
        };
        Some(Spanned {
            value: s.clone(),
            span: value.span.offset(self.offset),
        })
    }

    fn list(&mut self, key: &str) -> Vec<Spanned<String>> {
        let Some(value) = self.table.get(key) else {
            return Vec::new();
        };
        let TomlValue::Array(items) = &value.value else {
            self.wrong(key, value, "a list of strings");
            return Vec::new();
        };
        let mut out = Vec::new();
        for item in items {
            match &item.value {
                TomlValue::String(s) => out.push(Spanned {
                    value: s.clone(),
                    span: item.span.offset(self.offset),
                }),
                _ => self.wrong(key, item, "strings"),
            }
        }
        out
    }

    /// A required string of `min` to `max` characters.
    fn words(&mut self, key: &str, min: usize, max: usize) -> String {
        if self.table.get(key).is_none() {
            self.problems.push(
                Diagnostic::error(format!("the page has no `{key}`"))
                    .with_label(self.fence, "in this front matter")
                    .with_help(format!("add `{key} = \"..\"`, {min} to {max} characters")),
            );
            return String::new();
        }
        let Some(s) = self.text(key) else {
            return String::new();
        };
        let length = s.value.chars().count();
        if length < min || length > max || s.value.trim() != s.value {
            let label = if s.value.trim() != s.value {
                "it starts or ends with a space".to_owned()
            } else {
                format!("this has {length}")
            };
            self.problems.push(
                Diagnostic::error(format!("`{key}` takes {min} to {max} characters"))
                    .with_label(s.span, label),
            );
        }
        s.value
    }
}

/// `YYYY-MM-DD`, a day that exists.
fn is_date(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let [y, m, d] = parts[..] else { return false };
    let number = |p: &str, digits: usize| {
        (p.len() == digits && p.bytes().all(|b| b.is_ascii_digit()))
            .then(|| p.parse::<u32>().ok())
            .flatten()
    };
    let (Some(y), Some(m), Some(d)) = (number(y, 4), number(m, 2), number(d, 2)) else {
        return false;
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_days_that_exist() {
        for good in ["2026-12-25", "2024-02-29"] {
            assert!(is_date(good), "{good}");
        }
        for bad in [
            "2026-2-3",
            "2026-02-29",
            "2026-13-01",
            "26-12-25",
            "today",
            "2026-12-25T00:00",
        ] {
            assert!(!is_date(bad), "{bad}");
        }
    }
}
