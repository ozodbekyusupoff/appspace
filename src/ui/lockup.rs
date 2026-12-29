//! Ro'yxatdagi dastur: ikonka, nomi, qisqa izoh va do'kon tugmasi.

use nsh_base::{alert_dialog, button, theme};
use nsh_core::prelude::*;

use super::{Icon, Tone, app_icon, get, icon, quiet};
use crate::{catalog::Package, store::Store};

/// Qatorda yana nima ko'rinadi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extra {
    None,
    /// Izoh yonida manbaning nomi.
    Source,
    /// O'chirish tugmasi.
    Remove,
}

fn lockup(store: Store, package: Package, extra: Extra) -> impl IntoElement {
    let source = extra == Extra::Source;
    let about = if package.tagline.is_empty() {
        &package.publisher
    } else {
        &package.tagline
    };
    let about = match (source, about.is_empty()) {
        (true, false) => format!("{} · {about}", package.key.source.label()),
        (true, true) => package.key.source.label().to_owned(),
        _ => about.clone(),
    };
    let opened = stored(package.clone());
    let removed = opened;
    let label = package.name.clone();
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w(px(0.0))
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            button()
                .on_press(move || store.open(opened.get()))
                .accessibility_label(label)
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_3()
                .py_3()
                .rounded(move || theme().radius)
                .active(|s| s.opacity(0.6))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(app_icon(&package, 56.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(
                            text(package.name.clone())
                                .number_of_lines(1)
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(about)
                                .number_of_lines(1)
                                .text_sm()
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        )
        .child((extra == Extra::Remove).then(|| {
            quiet(
                tr!("O'chirish", "Удалить", "Uninstall"),
                icon(Icon::Trash, 18.0).text_color(move || theme().destructive),
                move || confirm_removal(store, removed.get()),
            )
        }))
        .child(get(store, &package, Tone::Plain))
}

/// O'chirishdan oldin so'raydi: bu amal qaytarilmaydi.
pub(crate) fn confirm_removal(store: Store, package: Package) {
    spawn(async move {
        let name = &package.name;
        let choice = alert_dialog()
            .title(trf!(
                "{name} o'chirilsinmi?",
                "Удалить {name}?",
                "Uninstall {name}?"
            ))
            .description(tr!(
                "Dastur kompyuterdan olib tashlanadi. Windows ruxsat so'rashi mumkin.",
                "Программа будет удалена с компьютера. Windows может запросить разрешение.",
                "The app will be removed from this computer. Windows may ask for permission.",
            ))
            .cancel("cancel", tr!("Bekor qilish", "Отмена", "Cancel"))
            .destructive("remove", tr!("O'chirish", "Удалить", "Uninstall"))
            .show()
            .await;
        if choice.is_ok_and(|r| r.action.as_deref() == Some("remove")) {
            store.uninstall(package);
        }
    });
}

/// Dasturlar to'ri: oyna kengaysa, ustunlar ko'payadi.
pub(crate) fn grid(store: Store, packages: Vec<Package>, extra: Extra) -> impl IntoElement {
    view()
        .grid()
        .grid_template_columns("repeat(auto-fill, minmax(320px, 1fr))")
        .gap_x(px(32.0))
        .children(
            packages
                .into_iter()
                .map(move |package| lockup(store, package, extra)),
        )
}
