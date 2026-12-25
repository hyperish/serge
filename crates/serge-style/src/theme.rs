//! Theme colors: roles a style names (`ThemeColor::Muted`), the two themes
//! that give them values, and the contrast check an app's palette must pass
//! (`docs/01-dx-and-dsl.md` §1 "테마 색").
//!
//! A style keeps the role, not a color: the web writes it as a CSS variable
//! (`var(--serge-muted)`), so the same HTML is right in either theme, and
//! native renderers resolve it against the window's theme when they collect
//! the scene.

use std::fmt;

use crate::Color;

/// A color role of the theme in use, named in a style (`color:
/// ThemeColor::Muted`). Its value comes from the theme: the web writes
/// `var(--serge-muted)`, native targets the window's theme color.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ThemeColor {
    /// Page background.
    Background,
    /// Card and input background.
    Surface,
    /// Faint areas: sidebars, table headers.
    SurfaceSubtle,
    /// Body text.
    Text,
    /// Secondary text, placeholders.
    Muted,
    /// Accent: buttons, links.
    Primary,
    /// Text on the accent.
    OnPrimary,
    /// Borders and tracks.
    Border,
    /// The focus ring.
    Focus,
    /// Errors and destructive actions.
    Danger,
    /// Success.
    Success,
    /// Warnings.
    Warning,
    /// Code block background.
    CodeBackground,
}

impl ThemeColor {
    /// Every role, in [`Theme`] field order.
    pub const ALL: [ThemeColor; 13] = [
        ThemeColor::Background,
        ThemeColor::Surface,
        ThemeColor::SurfaceSubtle,
        ThemeColor::Text,
        ThemeColor::Muted,
        ThemeColor::Primary,
        ThemeColor::OnPrimary,
        ThemeColor::Border,
        ThemeColor::Focus,
        ThemeColor::Danger,
        ThemeColor::Success,
        ThemeColor::Warning,
        ThemeColor::CodeBackground,
    ];

    /// The name of its CSS custom property after `--serge-` (`on-primary`).
    pub const fn name(self) -> &'static str {
        match self {
            ThemeColor::Background => "background",
            ThemeColor::Surface => "surface",
            ThemeColor::SurfaceSubtle => "surface-subtle",
            ThemeColor::Text => "text",
            ThemeColor::Muted => "muted",
            ThemeColor::Primary => "primary",
            ThemeColor::OnPrimary => "on-primary",
            ThemeColor::Border => "border",
            ThemeColor::Focus => "focus",
            ThemeColor::Danger => "danger",
            ThemeColor::Success => "success",
            ThemeColor::Warning => "warning",
            ThemeColor::CodeBackground => "code-background",
        }
    }

    /// This role at opacity `a` (0.0–1.0, kept in whole percent and
    /// multiplied with the theme color's own alpha):
    /// `ThemeColor::Primary.with_alpha(0.1)` is a tint of the accent. The
    /// web writes it as `color-mix(in srgb, var(--serge-primary) 10%,
    /// transparent)`.
    pub const fn with_alpha(self, a: f32) -> StyleColor {
        let a = if a.is_nan() || a < 0.0 {
            0.0
        } else if a > 1.0 {
            1.0
        } else {
            a
        };
        StyleColor::Theme(self, (a * 100.0 + 0.5) as u8)
    }
}

/// A color as a style property takes it: fixed, or a role of the theme in
/// use. `Color::hex(..)`, `ThemeColor::Muted` and
/// `ThemeColor::Primary.with_alpha(0.1)` all are one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StyleColor {
    /// The same in every theme.
    Fixed(Color),
    /// The theme's color at this opacity in percent (100 keeps the
    /// theme's own alpha).
    Theme(ThemeColor, u8),
}

impl StyleColor {
    /// Fully transparent.
    pub const TRANSPARENT: StyleColor = StyleColor::Fixed(Color::TRANSPARENT);

    /// The role at full opacity.
    pub const fn theme(role: ThemeColor) -> StyleColor {
        StyleColor::Theme(role, 100)
    }

    /// The color in `theme` (what native renderers draw).
    pub const fn resolve(self, theme: &Theme) -> Color {
        match self {
            StyleColor::Fixed(c) => c,
            StyleColor::Theme(t, pct) => {
                let c = theme.color(t);
                let pct = if pct > 100 { 100 } else { pct };
                let a = (c.a as u16 * pct as u16 + 50) / 100;
                Color::rgba(c.r, c.g, c.b, a as u8)
            }
        }
    }

    /// Whether it is fully transparent in every theme.
    pub const fn is_transparent(self) -> bool {
        match self {
            StyleColor::Fixed(c) => c.a == 0,
            StyleColor::Theme(_, pct) => pct == 0,
        }
    }

    /// CSS form, the same in every theme: `var(--serge-muted)`,
    /// `color-mix(in srgb, var(--serge-primary) 10%, transparent)`, or a
    /// fixed `rgba(..)` (`transparent` when fully transparent).
    pub fn css(self) -> String {
        match self {
            StyleColor::Fixed(c) if c.a == 0 => "transparent".into(),
            StyleColor::Fixed(c) => c.css(),
            StyleColor::Theme(t, pct) if pct >= 100 => format!("var(--serge-{})", t.name()),
            StyleColor::Theme(t, pct) => format!(
                "color-mix(in srgb, var(--serge-{}) {pct}%, transparent)",
                t.name()
            ),
        }
    }
}

impl From<Color> for StyleColor {
    fn from(c: Color) -> Self {
        StyleColor::Fixed(c)
    }
}

impl From<ThemeColor> for StyleColor {
    fn from(t: ThemeColor) -> Self {
        StyleColor::theme(t)
    }
}

/// The colors of one theme, a field per [`ThemeColor`]. Web pages get them
/// as CSS custom properties (`--serge-primary`, …); native renderers use
/// them directly.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    /// Page background.
    pub background: Color,
    /// Card and input background.
    pub surface: Color,
    /// Faint areas: sidebars, table headers.
    pub surface_subtle: Color,
    /// Body text.
    pub text: Color,
    /// Secondary text, placeholders.
    pub muted: Color,
    /// Accent (buttons, links, slider fill).
    pub primary: Color,
    /// Text on the accent.
    pub on_primary: Color,
    /// Borders and tracks.
    pub border: Color,
    /// The focus ring.
    pub focus: Color,
    /// Errors and destructive actions.
    pub danger: Color,
    /// Success.
    pub success: Color,
    /// Warnings.
    pub warning: Color,
    /// Code block background.
    pub code_background: Color,
}

impl Theme {
    /// The light theme.
    pub const LIGHT: Theme = Theme {
        background: Color::hex(0xf4f5f7),
        surface: Color::hex(0xffffff),
        surface_subtle: Color::hex(0xeceef2),
        text: Color::hex(0x1d1f24),
        muted: Color::hex(0x636a78),
        primary: Color::hex(0x3b5bdb),
        on_primary: Color::hex(0xffffff),
        border: Color::hex(0xd6d9e0),
        focus: Color::hex(0x3b5bdb),
        danger: Color::hex(0xb42318),
        success: Color::hex(0x1f7a35),
        warning: Color::hex(0x8a5300),
        code_background: Color::hex(0xeceef2),
    };

    /// The dark theme.
    pub const DARK: Theme = Theme {
        background: Color::hex(0x15171c),
        surface: Color::hex(0x1f2229),
        surface_subtle: Color::hex(0x1a1d23),
        text: Color::hex(0xe8eaef),
        muted: Color::hex(0x9aa1ad),
        primary: Color::hex(0x7b93ff),
        on_primary: Color::hex(0x0d1020),
        border: Color::hex(0x343844),
        focus: Color::hex(0x7b93ff),
        danger: Color::hex(0xff8a80),
        success: Color::hex(0x5fd47a),
        warning: Color::hex(0xf5c04a),
        code_background: Color::hex(0x262a33),
    };

    /// The color `role` has in this theme.
    pub const fn color(&self, role: ThemeColor) -> Color {
        match role {
            ThemeColor::Background => self.background,
            ThemeColor::Surface => self.surface,
            ThemeColor::SurfaceSubtle => self.surface_subtle,
            ThemeColor::Text => self.text,
            ThemeColor::Muted => self.muted,
            ThemeColor::Primary => self.primary,
            ThemeColor::OnPrimary => self.on_primary,
            ThemeColor::Border => self.border,
            ThemeColor::Focus => self.focus,
            ThemeColor::Danger => self.danger,
            ThemeColor::Success => self.success,
            ThemeColor::Warning => self.warning,
            ThemeColor::CodeBackground => self.code_background,
        }
    }

    /// Whether it is a dark theme: its background is closer to black than
    /// to white (the page's `color-scheme`).
    pub fn is_dark(&self) -> bool {
        contrast_ratio(Color::WHITE, self.background)
            > contrast_ratio(Color::BLACK, self.background)
    }

    /// The value of `role`'s CSS variable: `#rrggbb` when opaque, else
    /// `rgba(..)`.
    pub fn css_color(&self, role: ThemeColor) -> String {
        let c = self.color(role);
        if c.a == 255 {
            format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
        } else {
            c.css()
        }
    }

    /// The theme as CSS custom property declarations
    /// (`--serge-background: #f4f5f7;`), in [`ThemeColor::ALL`] order,
    /// separated by spaces.
    pub fn css_variables(&self) -> String {
        ThemeColor::ALL
            .iter()
            .map(|&t| format!("--serge-{}: {};", t.name(), self.css_color(t)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// An app's colors for both themes. Apps set their brand colors over the
/// built-in ones:
///
/// ```
/// use serge_style::{Color, Palette, Theme};
/// const BRAND: Palette = Palette {
///     light: Theme { primary: Color::hex(0x2f5bd3), focus: Color::hex(0x2f5bd3), ..Theme::LIGHT },
///     dark: Theme { primary: Color::hex(0x8aa7ff), focus: Color::hex(0x8aa7ff), ..Theme::DARK },
/// };
/// assert!(BRAND.contrast_issues().is_empty());
/// ```
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    /// The light theme.
    pub light: Theme,
    /// The dark theme.
    pub dark: Theme,
}

impl Palette {
    /// The built-in themes ([`Theme::LIGHT`], [`Theme::DARK`]).
    pub const DEFAULT: Palette = Palette {
        light: Theme::LIGHT,
        dark: Theme::DARK,
    };

    /// The theme for a dark or light appearance.
    pub const fn theme(&self, dark: bool) -> Theme {
        if dark { self.dark } else { self.light }
    }

    /// The color pairs of both themes whose contrast is below WCAG 2 AA
    /// ([`CONTRAST_PAIRS`]). A build refuses a palette with any.
    pub fn contrast_issues(&self) -> Vec<ContrastIssue> {
        let mut out = Vec::new();
        for (name, theme) in [("light", &self.light), ("dark", &self.dark)] {
            for &(fg, bg, minimum) in &CONTRAST_PAIRS {
                let ratio = contrast_ratio(theme.color(fg), theme.color(bg));
                if ratio < minimum {
                    out.push(ContrastIssue {
                        theme: name,
                        foreground: fg,
                        background: bg,
                        ratio,
                        minimum,
                    });
                }
            }
        }
        out
    }
}

impl Default for Palette {
    fn default() -> Self {
        Palette::DEFAULT
    }
}

/// The pairs a palette is checked on: a role drawn over another and the
/// WCAG 2 AA minimum for it. Text is 4.5:1 (success criterion 1.4.3); the
/// focus ring is a non-text indicator, 3:1 (1.4.11). Borders are not
/// checked: they separate areas that differ in more than the line.
pub const CONTRAST_PAIRS: [(ThemeColor, ThemeColor, f32); 22] = {
    use ThemeColor::*;
    [
        (Text, Background, 4.5),
        (Text, Surface, 4.5),
        (Text, SurfaceSubtle, 4.5),
        (Text, CodeBackground, 4.5),
        (Muted, Background, 4.5),
        (Muted, Surface, 4.5),
        (Muted, SurfaceSubtle, 4.5),
        (Primary, Background, 4.5),
        (Primary, Surface, 4.5),
        (OnPrimary, Primary, 4.5),
        (Danger, Background, 4.5),
        (Danger, Surface, 4.5),
        (Success, Background, 4.5),
        (Success, Surface, 4.5),
        (Warning, Background, 4.5),
        (Warning, Surface, 4.5),
        // The kinds of token in highlighted code.
        (Muted, CodeBackground, 4.5),
        (Primary, CodeBackground, 4.5),
        (Success, CodeBackground, 4.5),
        (Warning, CodeBackground, 4.5),
        (Focus, Background, 3.0),
        (Focus, Surface, 3.0),
    ]
};

/// A pair of a palette below its WCAG AA minimum.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ContrastIssue {
    /// `"light"` or `"dark"`.
    pub theme: &'static str,
    /// The role drawn on top.
    pub foreground: ThemeColor,
    /// The role under it.
    pub background: ThemeColor,
    /// Their contrast ratio.
    pub ratio: f32,
    /// The minimum.
    pub minimum: f32,
}

impl fmt::Display for ContrastIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} theme: {:?} on {:?} has contrast {:.2}:1, below the WCAG AA {}:1",
            self.theme, self.foreground, self.background, self.ratio, self.minimum
        )
    }
}

/// The WCAG 2 contrast ratio of two colors (1.0–21.0). A translucent
/// `foreground` is composited over `background`; `background` is taken as
/// opaque.
pub fn contrast_ratio(foreground: Color, background: Color) -> f32 {
    let bg = Color {
        a: 255,
        ..background
    };
    let fg = Color::rgb(
        over(foreground.r, bg.r, foreground.a),
        over(foreground.g, bg.g, foreground.a),
        over(foreground.b, bg.b, foreground.a),
    );
    let (a, b) = (luminance(fg), luminance(bg));
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

fn over(fg: u8, bg: u8, alpha: u8) -> u8 {
    let a = f32::from(alpha) / 255.0;
    (f32::from(fg) * a + f32::from(bg) * (1.0 - a)).round() as u8
}

/// WCAG 2 relative luminance of an sRGB color.
fn luminance(c: Color) -> f32 {
    let channel = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_are_named_and_resolved_per_theme() {
        let names: Vec<_> = ThemeColor::ALL.iter().map(|t| t.name()).collect();
        assert_eq!(names[2], "surface-subtle");
        assert_eq!(names[6], "on-primary");
        assert_eq!(names[12], "code-background");
        for t in ThemeColor::ALL {
            let css = Theme::DARK.css_variables();
            assert!(css.contains(&format!("--serge-{}: ", t.name())), "{css}");
            assert_eq!(
                StyleColor::theme(t).resolve(&Theme::DARK),
                Theme::DARK.color(t)
            );
        }
        assert!(
            Theme::LIGHT
                .css_variables()
                .starts_with("--serge-background: #f4f5f7; --serge-surface: #ffffff;")
        );
        assert!(Theme::DARK.is_dark() && !Theme::LIGHT.is_dark());
    }

    #[test]
    fn tints_keep_whole_percent_on_both_targets() {
        let tint = ThemeColor::Primary.with_alpha(0.1);
        assert_eq!(tint, StyleColor::Theme(ThemeColor::Primary, 10));
        assert_eq!(
            tint.css(),
            "color-mix(in srgb, var(--serge-primary) 10%, transparent)"
        );
        assert_eq!(
            StyleColor::from(ThemeColor::Muted).css(),
            "var(--serge-muted)"
        );
        assert_eq!(tint.resolve(&Theme::LIGHT).a, 26);
        assert_eq!(ThemeColor::Text.with_alpha(2.0), ThemeColor::Text.into());
        assert_eq!(
            ThemeColor::Text.with_alpha(f32::NAN),
            StyleColor::Theme(ThemeColor::Text, 0)
        );
        // Opacity multiplies a theme color's own alpha.
        let glass = Theme {
            surface: Color::rgba(255, 255, 255, 128),
            ..Theme::LIGHT
        };
        assert_eq!(
            StyleColor::theme(ThemeColor::Surface).resolve(&glass).a,
            128
        );
        assert_eq!(ThemeColor::Surface.with_alpha(0.5).resolve(&glass).a, 64);
        assert_eq!(
            StyleColor::Fixed(Color::hex(0x102030)).css(),
            "rgba(16, 32, 48, 1)"
        );
    }

    #[test]
    fn built_in_palette_passes_aa_and_a_weak_brand_does_not() {
        assert_eq!(Palette::DEFAULT.contrast_issues(), []);
        // Known WCAG values.
        assert!((contrast_ratio(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(Color::hex(0x767676), Color::WHITE) - 4.54).abs() < 0.01);
        let weak = Palette {
            light: Theme {
                muted: Color::hex(0xa0a4ab),
                ..Theme::LIGHT
            },
            ..Palette::DEFAULT
        };
        let issues = weak.contrast_issues();
        assert!(!issues.is_empty());
        assert!(
            issues
                .iter()
                .all(|i| i.theme == "light" && i.foreground == ThemeColor::Muted)
        );
        let message = issues[0].to_string();
        assert!(
            message.starts_with("light theme: Muted on Background has contrast"),
            "{message}"
        );
    }
}
