//! Oyna: yon panel va o'ngda ochiq sahifa.

mod app;
mod home;
mod search;
mod sidebar;

use nsh_base::theme;
use nsh_core::prelude::*;

pub(crate) use sidebar::sidebar;

use crate::{
    catalog::picks::Category,
    store::{Route, Store},
    ui::{Extra, Icon, grid, icon, quiet},
};

pub(crate) fn content(store: Store) -> impl IntoElement {
    let route = computed(move || store.route());
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(move || theme().background)
        .child(when(
            move || store.can_go_back(),
            move || {
                view().px_6().pt_3().items_start().child(
                    quiet(
                        tr!("Orqaga", "Назад", "Back"),
                        icon(Icon::Back, 18.0).text_color(move || theme().primary),
                        move || store.back(),
                    )
                    .child(
                        text(tr!("Orqaga", "Назад", "Back"))
                            .text_sm()
                            .text_color(move || theme().primary),
                    ),
                )
            },
        ))
        .child(dynamic(move || match route.get() {
            Route::Home => home::home(store).into_element(),
            Route::Category(category) => category_page(store, category).into_element(),
            Route::Search => search::search(store).into_element(),
            Route::Installed => installed(store).into_element(),
            Route::App(package) => app::app(store, *package).into_element(),
        }))
}

/// Sahifaning umumiy qolipi: aylanadigan qism va katta sarlavha.
fn page(title: impl IntoReactive<SharedString>, body: impl IntoElement) -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .px_8()
            .pt_6()
            .pb_8()
            .gap_6()
            .child(
                text(title)
                    .role(AccessibilityRole::Header)
                    .text_3xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || theme().foreground),
            )
            .child(body),
    )
}

fn category_page(store: Store, category: Category) -> impl IntoElement {
    page(
        category.label(),
        dynamic(move || {
            let packages = store.category(category);
            if packages.is_empty() {
                home::waiting(store).into_element()
            } else {
                grid(store, packages, Extra::None).into_element()
            }
        }),
    )
}

fn installed(store: Store) -> impl IntoElement {
    page(
        tr!("O'rnatilganlar", "Установленные", "Installed"),
        dynamic(move || {
            let packages = store.installed_packages();
            if packages.is_empty() {
                note(tr!(
                    "Tanlovimizdagi dasturlardan hali hech biri o'rnatilmagan.",
                    "Установленные программы появятся здесь.",
                    "Installed apps will appear here."
                ))
                .into_element()
            } else {
                grid(store, packages, Extra::Remove).into_element()
            }
        }),
    )
}

fn note(message: impl IntoReactive<SharedString>) -> impl IntoElement {
    text(message)
        .text_sm()
        .text_color(move || theme().muted_foreground)
}
