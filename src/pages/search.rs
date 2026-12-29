//! Qidiruv natijalari: barcha manbalar yoki tanlangan bittasi.

use nsh_base::{tab, tabs, theme};
use nsh_core::prelude::*;

use super::{note, page};
use crate::{
    catalog::Source,
    store::Store,
    ui::{Extra, Icon, grid, icon, quiet},
};

pub(super) fn search(store: Store) -> impl IntoElement {
    let found = computed(move || store.found());
    page(
        move || SharedString::from(format!("\u{201c}{}\u{201d}", store.query().trim())),
        view()
            .gap_4()
            .child(sources(store))
            .child(note(move || {
                let count = found.with(Vec::len);
                SharedString::from(if store.loading_catalog() {
                    tr!(
                        "Dasturlar ro'yxati yuklanmoqda...",
                        "Список программ загружается...",
                        "Loading the app list..."
                    )
                    .to_owned()
                } else if store.searching() {
                    tr!(
                        "Barcha manbalardan qidirilmoqda...",
                        "Поиск по всем источникам...",
                        "Searching all sources..."
                    )
                    .to_owned()
                } else if count == 0 {
                    tr!(
                        "Hech narsa topilmadi. Nomni boshqacha yozib ko'ring.",
                        "Ничего не найдено. Попробуйте написать название иначе.",
                        "Nothing found. Try spelling the name differently."
                    )
                    .to_owned()
                } else {
                    trf!(
                        "{count} ta dastur topildi",
                        "Найдено программ: {count}",
                        "Apps found: {count}"
                    )
                })
            }))
            .child(when(
                move || store.search_problem().is_some(),
                move || problem(store),
            ))
            .child(dynamic(move || grid(store, found.get(), Extra::Source))),
    )
}

fn sources(store: Store) -> impl IntoElement {
    let item = move |filter: Option<Source>| {
        let chosen = move || store.filter() == filter;
        tab()
            .selected(chosen)
            .on_press(move |_: &()| store.set_filter(filter))
            .h(px(28.0))
            .px_3()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(move || {
                if chosen() {
                    theme().primary
                } else {
                    theme().secondary
                }
            })
            .focus_visible(|s| {
                s.outline(px(2.0))
                    .outline_offset(px(2.0))
                    .outline_color(move || theme().ring)
            })
            .child(
                text(filter.map_or(tr!("Hammasi", "Все", "All"), Source::label))
                    .text_xs()
                    .number_of_lines(1)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if chosen() {
                            theme().primary_foreground
                        } else {
                            theme().foreground
                        }
                    }),
            )
    };
    tabs()
        .accessibility_label(tr!("Manba", "Источник", "Source"))
        .flex_row()
        .gap_2()
        .child(item(None))
        .child(Source::ALL.map(|source| item(Some(source))))
}

fn problem(store: Store) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3()
        .pr_1()
        .py_1()
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .child(icon(Icon::Alert, 16.0).text_color(move || theme().muted_foreground))
        .child(
            text(move || store.search_problem().unwrap_or_default())
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(2)
                .text_xs()
                .text_color(move || theme().foreground),
        )
        .child(quiet(
            tr!("Qayta urinish", "Повторить", "Try again"),
            text(tr!("Qayta urinish", "Повторить", "Try again"))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary),
            move || store.retry(),
        ))
}
