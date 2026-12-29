//! Bitta dasturning sahifasi.

use nsh_base::{link, theme};
use nsh_core::{LineHeight, prelude::*};

use crate::{
    catalog::{Details, Key, Package, Source},
    install::{Done, Stage},
    store::{Info, Job, Phase, Store},
    ui::{Icon, Tone, app_icon, confirm_removal, get, icon, quiet, token},
};

pub(super) fn app(store: Store, package: Package) -> impl IntoElement {
    let key = stored(package.key.clone());
    let info = computed(move || key.with(|key| store.info(key)));
    let source = package.key.source;
    let id = package.key.id.clone();
    let version = package.version.clone();
    scroll().flex_1().child(
        view()
            .px_8()
            .pt_5()
            .pb_8()
            .gap_6()
            .child(header(store, &package))
            .child(dynamic(move || match info.get() {
                Info::Loading => loading().into_element(),
                Info::Failed(error) => failed(store, error).into_element(),
                Info::Ready(details) => about(details, &version, id.clone(), source).into_element(),
            })),
    )
}

fn header(store: Store, package: &Package) -> impl IntoElement {
    let kept = stored(package.clone());
    let about = if package.tagline.is_empty() {
        &package.publisher
    } else {
        &package.tagline
    };
    let update = move || {
        kept.with(|p| {
            matches!(store.phase(p), Phase::Installed(Some(_))) && store.job(&p.key).is_none()
        })
    };
    let present = move || kept.with(|p| matches!(store.phase(p), Phase::Installed(_)));
    view()
        .flex_row()
        .gap_5()
        .child(app_icon(package, 116.0))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .gap_1()
                        .child(
                            text(package.name.clone())
                                .role(AccessibilityRole::Header)
                                .number_of_lines(2)
                                .text_2xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(about.clone())
                                .number_of_lines(2)
                                .text_sm()
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(get(store, package, Tone::Strong))
                        .child(when(update, move || {
                            quiet(
                                tr!("Yangilash", "Обновить", "Update"),
                                text(tr!("Yangilash", "Обновить", "Update"))
                                    .text_sm()
                                    .text_color(move || theme().primary),
                                move || store.install(kept.get()),
                            )
                        }))
                        .child(when(present, move || {
                            quiet(
                                tr!("O'chirish", "Удалить", "Uninstall"),
                                text(tr!("O'chirish", "Удалить", "Uninstall"))
                                    .text_sm()
                                    .text_color(move || theme().destructive),
                                move || confirm_removal(store, kept.get()),
                            )
                        }))
                        .child(status(store, package.key.clone())),
                ),
        )
}

/// Tugma yonidagi qator: jarayon, natija yoki o'rnatishdan oldingi eslatma.
fn status(store: Store, key: Key) -> impl IntoElement {
    let source = key.source;
    let key = stored(key);
    let job = computed(move || key.with(|key| store.job(key)));
    let message = move || -> SharedString {
        match job.get() {
            None if source == Source::GitHub => tr!(
                "Muallif e'lon qilgan fayl. Loyihaga ishonsangizgina o'rnating",
                "Файл опубликован автором. Устанавливайте, только если доверяете проекту",
                "Published by its author. Install it only if you trust the project"
            )
            .into(),
            None => tr!(
                "O'rnatish dastur litsenziyasini qabul qilishni bildiradi",
                "Устанавливая, вы принимаете лицензию программы",
                "By installing, you accept the app's license"
            )
            .into(),
            Some(Job::Queued) => tr!("Navbatda", "В очереди", "Waiting").into(),
            Some(Job::Running(None)) => tr!(
                "Fayl manzili aniqlanmoqda",
                "Определяется адрес файла",
                "Finding the file"
            )
            .into(),
            Some(Job::Running(Some(Stage::Preparing))) => tr!(
                "Kerakli qism o'rnatilmoqda",
                "Устанавливается нужный компонент",
                "Installing a required component"
            )
            .into(),
            Some(Job::Running(Some(Stage::Downloading { done, total }))) => match total {
                Some(total) => trf!(
                    "Yuklanmoqda: {} / {}",
                    "Загрузка: {} / {}",
                    "Downloading: {} / {}",
                    size(done),
                    size(total)
                )
                .into(),
                None => trf!(
                    "Yuklanmoqda: {}",
                    "Загрузка: {}",
                    "Downloading: {}",
                    size(done)
                )
                .into(),
            },
            Some(Job::Running(Some(Stage::Installing))) => tr!(
                "O'rnatilmoqda. Windows ruxsat so'rasa, \"Ha\" ni bosing",
                "Установка. Если Windows запросит разрешение, нажмите «Да»",
                "Installing. If Windows asks for permission, choose Yes"
            )
            .into(),
            Some(Job::Finished(Done::Installed)) => tr!("Tayyor", "Готово", "Done").into(),
            Some(Job::Finished(Done::RestartNeeded)) => tr!(
                "Yakunlash uchun kompyuterni qayta yoqing",
                "Для завершения перезагрузите компьютер",
                "Restart the computer to finish"
            )
            .into(),
            Some(Job::Removing) => tr!(
                "O'chirilmoqda. Windows ruxsat so'rasa, \"Ha\" ni bosing",
                "Удаление. Если Windows запросит разрешение, нажмите «Да»",
                "Uninstalling. If Windows asks for permission, choose Yes",
            )
            .into(),
            Some(Job::NotRemoved(error)) => trf!(
                "O'chirilmadi: {error}",
                "Не удалено: {error}",
                "Not uninstalled: {error}"
            )
            .into(),
            Some(Job::Failed(error)) => trf!(
                "O'rnatilmadi: {error}",
                "Не установлено: {error}",
                "Not installed: {error}"
            )
            .into(),
        }
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_2()
        .child(dynamic(move || {
            match job.get() {
                Some(Job::Finished(_)) => {
                    Some(icon(Icon::Check, 16.0).text_color(|| token("success")))
                }
                Some(Job::Failed(_) | Job::NotRemoved(_)) => {
                    Some(icon(Icon::Alert, 16.0).text_color(move || theme().destructive))
                }
                _ => None,
            }
            .map(IntoElement::into_element)
        }))
        .child(
            text(message)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(3)
                .text_xs()
                .text_color(move || match job.get() {
                    Some(Job::Failed(_) | Job::NotRemoved(_)) => theme().destructive,
                    _ => theme().muted_foreground,
                }),
        )
}

/// `12,3 MB`.
fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else if mb >= 100.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB").replace('.', ",")
    }
}

fn loading() -> impl IntoElement {
    let line = |share: f32| {
        view()
            .h(px(14.0))
            .w(percentage(share))
            .rounded_sm()
            .bg(move || theme().muted)
    };
    view()
        .gap_3()
        .animate_pulse()
        .label(tr!(
            "Ma'lumot yuklanmoqda",
            "Сведения загружаются",
            "Loading details"
        ))
        .child([line(1.0), line(0.9), line(0.55)])
}

fn failed(store: Store, error: SharedString) -> impl IntoElement {
    view()
        .items_start()
        .gap_2()
        .child(
            text(trf!(
                "Ma'lumot yuklanmadi: {error}.",
                "Сведения не загрузились: {error}.",
                "Details did not load: {error}."
            ))
            .text_sm()
            .text_color(move || theme().muted_foreground),
        )
        .child(
            quiet(
                tr!(
                    "Ma'lumotni qayta yuklash",
                    "Загрузить сведения снова",
                    "Reload details"
                ),
                text(tr!("Qayta yuklash", "Загрузить снова", "Reload"))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().primary),
                move || store.retry(),
            )
            .ml(px(-8.0)),
        )
}

fn heading(title: &'static str) -> impl IntoElement {
    text(title)
        .role(AccessibilityRole::Header)
        .text_lg()
        .font_weight(FontWeight::BOLD)
        .text_color(move || theme().foreground)
}

fn about(details: Details, version: &str, id: String, source: Source) -> impl IntoElement {
    let version = if details.version.is_empty() {
        version
    } else {
        &details.version
    }
    .to_owned();
    let description = if details.description.trim().is_empty() {
        tr!(
            "Manbada tavsif berilmagan.",
            "В источнике нет описания.",
            "The source has no description."
        )
        .to_owned()
    } else {
        details.description
    };
    view()
        .gap_6()
        .child(strip([
            (tr!("VERSIYA", "ВЕРСИЯ", "VERSION"), version),
            (
                tr!("HAJMI", "РАЗМЕР", "SIZE"),
                details.size.map(size).unwrap_or_default(),
            ),
            (tr!("LITSENZIYA", "ЛИЦЕНЗИЯ", "LICENSE"), details.license),
            (
                tr!("MANBA", "ИСТОЧНИК", "SOURCE"),
                source.label().to_owned(),
            ),
        ]))
        .child((!details.screenshots.is_empty()).then(|| screenshots(details.screenshots)))
        .child(
            view()
                .gap_2()
                .child(heading(tr!("Tavsif", "Описание", "Description")))
                .child(
                    text(description)
                        .selectable(true)
                        .text_sm()
                        .line_height(LineHeight::Multiple(1.6))
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            view()
                .child(heading(tr!("Ma'lumot", "Информация", "Information")))
                .child(
                    details
                        .facts
                        .into_iter()
                        .map(|(name, value)| fact(name, value)),
                )
                .child(fact(tr!("Paket ID", "ID пакета", "Package ID"), id)),
        )
        .child(
            view()
                .flex_row()
                .gap_6()
                .child(
                    details
                        .homepage
                        .map(|url| web(tr!("Rasmiy sayt", "Официальный сайт", "Website"), url)),
                )
                .child(details.license_url.map(|url| {
                    web(
                        tr!("Litsenziya matni", "Текст лицензии", "License text"),
                        url,
                    )
                })),
        )
}

/// Asosiy ko'rsatkichlar bir qatorda; bo'shi ko'rinmaydi.
fn strip(items: [(&'static str, String); 4]) -> impl IntoElement {
    view()
        .flex_row()
        .py_4()
        .border_t_1()
        .border_b_1()
        .border_color(move || theme().border)
        .children(
            items
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .map(|(name, value)| {
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .px_3()
                        .gap_1()
                        .items_center()
                        .child(
                            text(name)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            text(value)
                                .number_of_lines(1)
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                }),
        )
}

fn screenshots(urls: Vec<String>) -> impl IntoElement {
    scroll()
        .horizontal()
        .h(px(280.0))
        .child(
            view()
                .flex_row()
                .gap_4()
                .children(urls.into_iter().take(8).map(|url| {
                    image(url)
                        .w(px(448.0))
                        .h(px(280.0))
                        .flex_shrink_0()
                        .object_fit(ResizeMode::Contain)
                        .rounded(move || theme().radius)
                        .bg(move || theme().muted)
                })),
        )
}

fn fact(name: &'static str, value: String) -> impl IntoElement {
    view()
        .flex_row()
        .gap_4()
        .py(px(10.0))
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            text(name)
                .w(px(150.0))
                .flex_shrink_0()
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(value)
                .flex_1()
                .min_w(px(0.0))
                .selectable(true)
                .text_sm()
                .text_color(move || theme().foreground),
        )
}

fn web(label: &'static str, url: String) -> impl IntoElement {
    link()
        .href(url)
        .accessibility_label(label)
        .flex_row()
        .items_center()
        .gap_1()
        .rounded_sm()
        .hover(|s| s.opacity(0.8))
        .focus_visible(|s| {
            s.outline(px(2.0))
                .outline_offset(px(2.0))
                .outline_color(move || theme().ring)
        })
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary),
        )
        .child(icon(Icon::External, 14.0).text_color(move || theme().primary))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes_are_short() {
        assert_eq!(super::size(1_677_721), "1,6 MB");
        assert_eq!(super::size(126_000_000), "120 MB");
        assert_eq!(super::size(2_000_000_000), "1,9 GB");
    }
}
