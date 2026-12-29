//! Do'kon tugmasi: o'rnatish, jarayon halqasi, ochish. Bir joyda turadi va
//! dastur holatiga qarab o'zgaradi.

use std::f32::consts::{FRAC_PI_2, TAU};

use nsh_base::{button, theme};
use nsh_core::{canvas::LineCap, prelude::*};

use super::tokens::token;
use crate::{
    catalog::Package,
    store::{Phase, Store},
};

/// Tugma qanday fon ustida turadi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Ro'yxatda: kulrang.
    Plain,
    /// Dastur sahifasida: asosiy amal.
    Strong,
    /// Rangli karta ustida.
    OnColor,
}

const RING: f32 = 28.0;

pub(crate) fn get(store: Store, package: &Package, tone: Tone) -> impl IntoElement {
    let package = stored(package.clone());
    let phase = computed(move || package.with(|p| store.phase(p)));
    let working = move || phase.with(|p| matches!(p, Phase::Queued | Phase::Working(_)));
    view()
        .w(px(104.0))
        .h(px(32.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(when(working, move || ring(store, package, phase, tone)))
        .child(when(
            move || !working(),
            move || pill(store, package, phase, tone),
        ))
}

fn pill(
    store: Store,
    package: Stored<Package>,
    phase: Memo<Phase>,
    tone: Tone,
) -> impl IntoElement {
    let label = move || {
        phase.with(|phase| match phase {
            Phase::Installed(Some(_)) => tr!("Ochish", "Открыть", "Open"),
            Phase::Installed(None) => tr!("Yangilash", "Обновить", "Update"),
            Phase::Failed => tr!("Qayta", "Повтор", "Retry"),
            _ => tr!("O'rnatish", "Установить", "Install"),
        })
    };
    button()
        .on_press(move || match phase.get_untracked() {
            Phase::Installed(Some(app)) => store.launch(app),
            _ => store.install(package.get()),
        })
        .accessibility_label(move || {
            Some(package.with(|p| format!("{}: {}", p.name, label())).into())
        })
        .h(px(30.0))
        .w_full()
        .items_center()
        .justify_center()
        .rounded_full()
        .transition_colors()
        .bg(move || match tone {
            Tone::Plain => theme().secondary,
            Tone::Strong => theme().primary,
            Tone::OnColor => token("hero-button"),
        })
        .hover(move |s| {
            s.bg(move || match tone {
                Tone::Plain => theme().input,
                Tone::Strong => token("primary-hover"),
                Tone::OnColor => token("hero-button-hover"),
            })
        })
        .active(|s| s.scale(0.96))
        .focus_visible(|s| {
            s.outline(px(2.0))
                .outline_offset(px(2.0))
                .outline_color(move || theme().ring)
        })
        .child(
            text(label)
                .text_sm()
                .number_of_lines(1)
                .font_weight(FontWeight::BOLD)
                .text_color(move || match tone {
                    Tone::Plain => theme().primary,
                    Tone::Strong => theme().primary_foreground,
                    Tone::OnColor => token("hero-foreground"),
                }),
        )
}

/// Yuklash halqasi: ichidagi kvadrat bosilsa, to'xtaydi. Foiz noma'lum
/// bo'lganda halqaning bir qismi aylanadi.
fn ring(
    store: Store,
    package: Stored<Package>,
    phase: Memo<Phase>,
    tone: Tone,
) -> impl IntoElement {
    let share = move || match phase.get() {
        Phase::Working(share) => share,
        _ => None,
    };
    let track = move || match tone {
        Tone::OnColor => token("hero-button"),
        _ => theme().input,
    };
    let line = move || match tone {
        Tone::OnColor => token("hero-foreground"),
        _ => theme().primary,
    };
    let center = RING / 2.0;
    let radius = center - 2.0;
    let arc = move |line: AdaptiveColor, from: f32, to: f32| {
        Painter::new()
            .line_width(2.5)
            .line_cap(LineCap::Round)
            .stroke_color(color(line))
            .begin_path()
            .arc(center, center, radius, from, to)
            .stroke()
    };
    button()
        .on_press(move || package.with(|p| store.cancel(&p.key)))
        .accessibility_label(move || {
            let done = share().map_or_else(String::new, |s| format!(" {}%", (s * 100.0) as u32));
            Some(
                package
                    .with(|p| {
                        trf!(
                            "{}: to'xtatish{done}",
                            "{}: остановить{done}",
                            "{}: stop{done}",
                            p.name
                        )
                    })
                    .into(),
            )
        })
        .size(px(RING))
        .items_center()
        .justify_center()
        .rounded_full()
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            canvas(move || arc(track(), 0.0, TAU))
                .absolute()
                .size(px(RING)),
        )
        .child(when(
            move || share().is_some(),
            move || {
                canvas(move || {
                    let share = share().unwrap_or(0.0).max(0.02);
                    arc(line(), -FRAC_PI_2, -FRAC_PI_2 + share * TAU)
                })
                .absolute()
                .size(px(RING))
            },
        ))
        .child(when(
            move || share().is_none(),
            move || {
                canvas(move || arc(line(), -FRAC_PI_2, 0.0))
                    .absolute()
                    .size(px(RING))
                    .animate_spin()
            },
        ))
        .child(view().size(px(8.0)).rounded(px(2.0)).bg(line))
}
