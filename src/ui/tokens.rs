//! `theme.json` dagi ilovaning o'z ranglari.

use nsh_base::theme;
use nsh_core::prelude::*;

pub(crate) fn token(name: &str) -> AdaptiveColor {
    // Noto'g'ri nom ko'zga tashlansin.
    theme().color(name).unwrap_or(theme().destructive)
}

pub(crate) fn tile_background(name: &str) -> AdaptiveColor {
    let sum: u32 = name.bytes().map(u32::from).sum();
    token(["tile-1", "tile-2", "tile-3", "tile-4", "tile-5"][sum as usize % 5])
}

pub(crate) fn card_radius() -> Points {
    px(theme().number("radius-card").unwrap_or(0.0))
}
