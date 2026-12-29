//! AppSpace: Windows dasturlarini topib, bitta tugma bilan o'rnatadi.

#[macro_use]
pub mod i18n;

pub mod backend;
pub mod catalog;
pub mod install;
mod pages;
mod store;
mod ui;

use nsh_base::theme;
use nsh_core::{
    desktop::WindowAttributes, element::desktop::window as app_window, geometry::size, prelude::*,
};

use store::Store;

#[native_module("appspace/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// Ilovaning ildizi: bitta oyna, ikki qism.
#[component]
pub fn App() -> impl IntoElement {
    let store = Store::start();
    let mut attributes = WindowAttributes::default();
    attributes.min_size = Some(Some(size(px(900.0), px(560.0))));
    app_window()
        .id("main")
        .attributes(attributes)
        .content(move || {
            // Til almashganda hamma narsa yangi matnlar bilan qayta quriladi.
            dynamic(move || {
                store.lang();
                view()
                    .flex_1()
                    .flex_row()
                    .bg(move || theme().background)
                    .child(pages::sidebar(store))
                    .child(pages::content(store))
                    .into_element()
            })
        })
}

/// Ildiz ilovaning ranglari bilan: `cargo run` va testlar uchun
/// (`nsh run` ranglarni `nsh.json` dan oladi).
pub fn root() -> nsh_core::element::Root {
    nsh_core::element::Root::of::<App>().tokens(
        nsh_base::Theme::from_json(include_str!("../theme.json"))
            .expect("theme.json yaroqli")
            .into_tokens(),
    )
}
