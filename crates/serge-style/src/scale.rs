//! The size scale, in `rem`: text sizes, spacing and corner radii. A `rem`
//! is the reader's root font size on the web (16 px unless they changed
//! it) and 16 logical pixels on native, so pages follow the reader's text
//! size and native windows keep their pixels. Written as paths, they are
//! fixed values the web bakes into templates (`padding: scale::SPACE_4`).
//!
//! The web also gets the text sizes as CSS variables (`--serge-text-sm`, …)
//! for document styles.

use crate::Length;

/// 0.75rem (12 px).
pub const TEXT_XS: Length = Length::Rem(0.75);
/// 0.875rem (14 px).
pub const TEXT_SM: Length = Length::Rem(0.875);
/// 1rem (16 px): body text.
pub const TEXT_BASE: Length = Length::Rem(1.0);
/// 1.125rem (18 px).
pub const TEXT_LG: Length = Length::Rem(1.125);
/// 1.25rem (20 px).
pub const TEXT_XL: Length = Length::Rem(1.25);
/// 1.5rem (24 px).
pub const TEXT_2XL: Length = Length::Rem(1.5);
/// 1.875rem (30 px).
pub const TEXT_3XL: Length = Length::Rem(1.875);
/// 2.25rem (36 px).
pub const TEXT_4XL: Length = Length::Rem(2.25);

/// The text sizes with their CSS variable names (after `--serge-`).
pub const TEXT: [(&str, Length); 8] = [
    ("text-xs", TEXT_XS),
    ("text-sm", TEXT_SM),
    ("text-base", TEXT_BASE),
    ("text-lg", TEXT_LG),
    ("text-xl", TEXT_XL),
    ("text-2xl", TEXT_2XL),
    ("text-3xl", TEXT_3XL),
    ("text-4xl", TEXT_4XL),
];

/// 0.
pub const SPACE_0: Length = Length::Rem(0.0);
/// 0.25rem (4 px).
pub const SPACE_1: Length = Length::Rem(0.25);
/// 0.5rem (8 px).
pub const SPACE_2: Length = Length::Rem(0.5);
/// 0.75rem (12 px).
pub const SPACE_3: Length = Length::Rem(0.75);
/// 1rem (16 px).
pub const SPACE_4: Length = Length::Rem(1.0);
/// 1.5rem (24 px).
pub const SPACE_6: Length = Length::Rem(1.5);
/// 2rem (32 px).
pub const SPACE_8: Length = Length::Rem(2.0);
/// 3rem (48 px).
pub const SPACE_12: Length = Length::Rem(3.0);
/// 4rem (64 px).
pub const SPACE_16: Length = Length::Rem(4.0);

/// 0.25rem (4 px).
pub const RADIUS_SM: Length = Length::Rem(0.25);
/// 0.5rem (8 px).
pub const RADIUS_MD: Length = Length::Rem(0.5);
/// 0.75rem (12 px).
pub const RADIUS_LG: Length = Length::Rem(0.75);
/// Fully rounded ends (pills, dots).
pub const RADIUS_FULL: Length = Length::Px(9999.0);
