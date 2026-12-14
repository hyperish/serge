//! The base stylesheet of web pages: the theme's variables and the rules
//! for the document and the widget classes (`.serge-text`, ...). The
//! browser runtime injects it when it mounts; a page delivered `static`
//! loads no wasm, so it carries the same text in its `<head>` from the
//! export (`docs/03-adapters-and-pipeline.md` §3.2). The hashed
//! `serge.css` of §1.1 (M2) takes over from both.

use serge_style::Theme;

/// The `id` of the `<style>` holding the stylesheet in a page. The runtime
/// injects none when the page already has it.
pub const STYLESHEET_ID: &str = "serge-style";

const BASE_CSS: &str = r#"
html, body { margin: 0; padding: 0; }
body {
  background: var(--serge-background); color: var(--serge-text);
  font-family: system-ui, -apple-system, "Segoe UI", Roboto, "Noto Sans KR", "Apple SD Gothic Neo", sans-serif;
  font-size: 16px; line-height: 1.25; -webkit-font-smoothing: antialiased;
}
#serge-root { display: flex; flex-direction: column; min-height: 100vh; box-sizing: border-box; }
.serge-text, .serge-button, .serge-link, .serge-checkbox span { white-space: pre-wrap; }
.serge-button { cursor: pointer; font: inherit; line-height: 1.25; }
.serge-button:hover { filter: brightness(1.08); }
.serge-button:active { filter: brightness(0.92); }
.serge-button:disabled { opacity: 0.5; cursor: default; filter: none; }
.serge-input { font: inherit; outline: none; }
.serge-input:focus { border-color: var(--serge-primary) !important; box-shadow: 0 0 0 1px var(--serge-primary); }
.serge-input::placeholder { color: var(--serge-muted); }
.serge-slider { accent-color: var(--serge-primary); margin: 0; cursor: pointer; }
.serge-checkbox { cursor: pointer; user-select: none; }
.serge-checkbox input { accent-color: var(--serge-primary); width: 18px; height: 18px; margin: 0; cursor: pointer; }
.serge-link { cursor: pointer; text-decoration: none; }
.serge-link:hover { text-decoration: underline; }
.serge-progress > div { height: 100%; border-radius: inherit; background: var(--serge-primary); }
.serge-canvas { position: relative; min-width: 0; }
.serge-canvas > canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
"#;

/// The stylesheet for `theme`: its variables on `:root`, its colour scheme
/// and the base rules. It holds no `</`, so it can sit in a `<style>`.
pub fn stylesheet(theme: &Theme) -> String {
    format!(
        ":root {{ {} color-scheme: {}; }}\n{BASE_CSS}",
        theme.css_variables(),
        if theme.background.r < 128 {
            "dark"
        } else {
            "light"
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stylesheet_sets_the_theme_and_fits_in_a_style_element() {
        let light = stylesheet(&Theme::LIGHT);
        assert!(light.starts_with(":root {") && light.contains("color-scheme: light;"));
        assert!(light.contains("--serge-background") && light.contains(".serge-link:hover"));
        assert!(stylesheet(&Theme::DARK).contains("color-scheme: dark;"));
        assert!(!light.contains("</"));
    }
}
