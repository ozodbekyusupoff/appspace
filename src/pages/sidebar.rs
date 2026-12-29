//! Yon panel: qidiruv va bo'limlar.

use nsh_base::{button, input, tab, tabs, theme};
use nsh_core::prelude::*;

use crate::{
    catalog::picks::Category,
    i18n::Lang,
    store::{Route, Store},
    ui::{Icon, icon, quiet, token},
};

pub(crate) fn sidebar(store: Store) -> impl IntoElement {
    view()
        .w(px(232.0))
        .flex_shrink_0()
        .p_3()
        .gap(px(2.0))
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().border)
        .child(search_field(store))
        .child(item(
            store,
            Icon::Star,
            tr!("Kashf etish", "Обзор", "Discover"),
            Route::Home,
        ))
        .child(Category::ALL.map(|category| {
            item(
                store,
                category_icon(category),
                category.label(),
                Route::Category(category),
            )
        }))
        .child(view().flex_1())
        .child(item(
            store,
            Icon::Installed,
            tr!("O'rnatilganlar", "Установленные", "Installed"),
            Route::Installed,
        ))
        .child(languages(store))
}

/// Til almashtirgich: har bir til o'z nomi bilan.
fn languages(store: Store) -> impl IntoElement {
    tabs()
        .accessibility_label("Til / Язык / Language")
        .flex_row()
        .mt_2()
        .p(px(2.0))
        .rounded(move || theme().radius)
        .bg(move || theme().accent)
        .child(Lang::ALL.map(move |lang| {
            let chosen = move || store.lang() == lang;
            tab()
                .selected(chosen)
                .on_press(move |_: &()| store.set_lang(lang))
                .flex_1()
                .h(px(26.0))
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .style_when(chosen, |s| s.bg(move || theme().card))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(
                    text(lang.label())
                        .text_xs()
                        .number_of_lines(1)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if chosen() {
                                theme().foreground
                            } else {
                                theme().muted_foreground
                            }
                        }),
                )
        }))
}

fn category_icon(category: Category) -> Icon {
    match category {
        Category::Browsers => Icon::Globe,
        Category::Chat => Icon::Chat,
        Category::Work => Icon::Document,
        Category::Media => Icon::Play,
        Category::Create => Icon::Brush,
        Category::Games => Icon::Gamepad,
        Category::Code => Icon::Code,
        Category::Tools => Icon::Wrench,
    }
}

fn search_field(store: Store) -> impl IntoElement {
    let field = element_ref();
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(34.0))
        .mb_3()
        .pl(px(10.0))
        .pr_1()
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().input)
        .bg(move || theme().card)
        .focus_within(|s| s.border_color(move || theme().ring))
        .child(icon(Icon::Search, 16.0).text_color(move || theme().muted_foreground))
        .child(
            input()
                .value(move || store.query())
                .on_change(move |text: &str| store.set_query(text))
                .placeholder(tr!("Qidirish", "Поиск", "Search"))
                .placeholder_color(|| color(theme().muted_foreground))
                .label(tr!("Dastur qidirish", "Поиск программ", "Search apps"))
                .submit_behavior(SubmitBehavior::Submit)
                .auto_correct(false)
                .auto_focus(true)
                .element_ref(&field)
                .flex_1()
                .min_w(px(0.0))
                .text_sm()
                .text_color(move || theme().foreground),
        )
        .child(when(
            move || !store.query().is_empty(),
            move || {
                quiet(
                    tr!("Tozalash", "Очистить", "Clear"),
                    icon(Icon::Close, 14.0).text_color(move || theme().muted_foreground),
                    move || {
                        store.set_query("");
                        field.focus();
                    },
                )
                .h(px(24.0))
                .min_w(px(24.0))
                .px_1()
            },
        ))
}

fn item(store: Store, symbol: Icon, label: &'static str, route: Route) -> impl IntoElement {
    let route = stored(route);
    let current = move || route.with(|route| store.route() == *route);
    button()
        .on_press(move || store.show(route.get()))
        .accessibility_label(label)
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .h(px(34.0))
        .px(px(10.0))
        .rounded(move || theme().radius)
        .hover(move |s| {
            s.bg(move || {
                if current() {
                    token("selected")
                } else {
                    theme().accent
                }
            })
        })
        .style_when(current, |s| s.bg(|| token("selected")))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(icon(symbol, 18.0).text_color(move || theme().primary))
        .child(text(label).text_sm().text_color(move || theme().foreground))
}
