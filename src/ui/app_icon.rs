//! Dasturning ikonkasi. Yuklanguncha yoki topilmasa, bosh harfi ko'rinadi.

use nsh_core::prelude::*;

use super::tokens::{tile_background, token};
use crate::catalog::Package;

pub(crate) fn app_icon(package: &Package, size: f32) -> impl IntoElement {
    let loaded = signal(false);
    let name = package.name.clone();
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "?".to_owned(), |c| c.to_uppercase().collect());
    view()
        .size(px(size))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.225))
        .overflow_hidden()
        .style_when(
            move || !loaded.get(),
            move |s| s.bg(move || tile_background(&name)),
        )
        .child(when(
            move || !loaded.get(),
            move || {
                text(letter.clone())
                    .text_size(px(size * 0.45))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(|| token("tile-foreground"))
            },
        ))
        .child(package.icon.clone().map(|url| {
            image(url)
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size(px(size))
                .object_fit(ResizeMode::Contain)
                .on_load(move |_: &Size<DevicePixels>| loaded.set(true))
        }))
}
