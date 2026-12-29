//! "Kashf etish": katta kartalar va tanlovlar.

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use super::page;
use crate::{
    catalog::{
        Package,
        picks::{Category, FEATURED, POPULAR},
    },
    store::{Route, Store},
    ui::{Extra, Tone, app_icon, card_radius, get, grid, quiet, token},
};

/// Bosh sahifada har bir bo'limdan shuncha dastur ko'rinadi.
const PREVIEW: usize = 4;

pub(super) fn home(store: Store) -> impl IntoElement {
    page(
        tr!("Kashf etish", "Обзор", "Discover"),
        dynamic(move || {
            let popular = store.chosen(POPULAR);
            if popular.is_empty() {
                return waiting(store).into_element();
            }
            view()
                .gap_8()
                .child(
                    view()
                        .flex_row()
                        .gap_5()
                        .children(FEATURED.iter().enumerate().filter_map(
                            move |(index, (id, headline))| {
                                let package = store.chosen(&[id]).pop()?;
                                Some(hero(
                                    store,
                                    package,
                                    headline[crate::i18n::current() as usize],
                                    index,
                                ))
                            },
                        )),
                )
                .child(section(
                    tr!("Eng mashhurlari", "Самые популярные", "Most popular"),
                    None,
                    store,
                    popular,
                ))
                .children(Category::ALL.map(move |category| {
                    let mut packages = store.category(category);
                    packages.truncate(PREVIEW);
                    section(
                        category.label(),
                        Some(Route::Category(category)),
                        store,
                        packages,
                    )
                }))
                .into_element()
        }),
    )
}

/// Katalog hali yo'q: yuklanyapti yoki yuklanmadi.
pub(super) fn waiting(store: Store) -> impl IntoElement {
    dynamic(move || match store.catalog_problem() {
        Some(error) => view()
            .items_start()
            .gap_2()
            .child(super::note(trf!(
                "Dasturlar ro'yxati yuklanmadi: {error}.",
                "Список программ не загрузился: {error}.",
                "The app list did not load: {error}."
            )))
            .child(
                quiet(
                    tr!("Qayta urinish", "Повторить", "Try again"),
                    text(tr!("Qayta urinish", "Повторить", "Try again"))
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().primary),
                    move || store.retry(),
                )
                .ml(px(-8.0)),
            )
            .into_element(),
        None => {
            let bone = |height: f32| {
                view()
                    .h(px(height))
                    .flex_1()
                    .rounded(card_radius)
                    .bg(move || theme().muted)
            };
            view()
                .gap_6()
                .animate_pulse()
                .label(tr!(
                    "Dasturlar ro'yxati yuklanmoqda",
                    "Список программ загружается",
                    "Loading the app list"
                ))
                .child(
                    view()
                        .flex_row()
                        .gap_5()
                        .child(bone(210.0))
                        .child(bone(210.0)),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_5()
                        .child(bone(64.0))
                        .child(bone(64.0)),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_5()
                        .child(bone(64.0))
                        .child(bone(64.0)),
                )
                .into_element()
        }
    })
}

fn section(
    title: &'static str,
    all: Option<Route>,
    store: Store,
    packages: Vec<Package>,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(title)
                        .role(AccessibilityRole::Header)
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(all.map(|route| {
                    quiet(
                        tr!("Hammasi", "Все", "All"),
                        text(tr!("Hammasi", "Все", "All"))
                            .text_sm()
                            .text_color(move || theme().primary),
                        move || store.show(route.clone()),
                    )
                })),
        )
        .child(grid(store, packages, Extra::None))
}

fn hero(store: Store, package: Package, headline: &'static str, index: usize) -> impl IntoElement {
    let (from, to) = if index == 0 {
        ("hero-1", "hero-1-end")
    } else {
        ("hero-2", "hero-2-end")
    };
    let opened = stored(package.clone());
    let light = || token("hero-foreground");
    view()
        .flex_1()
        .min_w(px(0.0))
        .h(px(220.0))
        .p_5()
        .justify_between()
        .rounded(card_radius)
        .overflow_hidden()
        .bg_linear(deg(135.0))
        .gradient_from(move || token(from))
        .gradient_to(move || token(to))
        .child(
            button()
                .on_press(move || store.open(opened.get()))
                .accessibility_label(format!("{}: {headline}", package.name))
                .flex_1()
                .gap_1()
                .rounded(move || theme().radius)
                .active(|s| s.opacity(0.8))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(light))
                .child(
                    text(tr!("TANLOVIMIZ", "НАШ ВЫБОР", "OUR PICK"))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .opacity(0.8)
                        .text_color(light),
                )
                .child(
                    text(headline)
                        .number_of_lines(2)
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(light),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(app_icon(&package, 48.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            text(package.name.clone())
                                .number_of_lines(1)
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(light),
                        )
                        .child(
                            text(package.tagline.clone())
                                .number_of_lines(1)
                                .text_xs()
                                .opacity(0.85)
                                .text_color(light),
                        ),
                )
                .child(get(store, &package, Tone::OnColor)),
        )
}
