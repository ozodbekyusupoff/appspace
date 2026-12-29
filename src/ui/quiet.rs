//! Fonsiz kichik tugma: "Orqaga", "Qayta urinish", tozalash belgisi.

use nsh_base::{ButtonElement, button, theme};
use nsh_core::prelude::*;

pub(crate) fn quiet(
    label: &'static str,
    content: impl IntoElement,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .h(px(28.0))
        .min_w(px(28.0))
        .px_2()
        .flex_row()
        .gap_1()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.6))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(content)
}
