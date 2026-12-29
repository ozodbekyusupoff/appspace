//! Chiziqli belgilar: 24 birlikli maydon, 2 birlik qalinlik.

use nsh_core::{element::ImageSrc, prelude::*};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Icon {
    Search,
    Close,
    Check,
    Alert,
    External,
    Back,
    Star,
    Globe,
    Chat,
    Document,
    Play,
    Brush,
    Gamepad,
    Code,
    Wrench,
    Installed,
    Trash,
}

impl Icon {
    fn paths(self) -> &'static str {
        match self {
            Self::Search => r#"<circle cx="11" cy="11" r="7"/><path d="M16.2 16.2 21 21"/>"#,
            Self::Close => r#"<path d="M6 6 18 18M18 6 6 18"/>"#,
            Self::Check => r#"<path d="M5 12.5 10 17.5 19.5 7"/>"#,
            Self::Alert => r#"<circle cx="12" cy="12" r="9"/><path d="M12 7.5V13M12 16.4V16.5"/>"#,
            Self::External => r#"<path d="M9 6H18V15M18 6 6 18"/>"#,
            Self::Back => r#"<path d="M15 5 8 12 15 19"/>"#,
            Self::Star => {
                r#"<path d="M12 3.5 14.6 9 20.5 9.7 16.1 13.8 17.3 19.7 12 16.8 6.7 19.7 7.9 13.8 3.5 9.7 9.4 9Z"/>"#
            }
            Self::Globe => {
                r#"<circle cx="12" cy="12" r="9"/><path d="M3 12H21M12 3C15 6 15 18 12 21M12 3C9 6 9 18 12 21"/>"#
            }
            Self::Chat => r#"<path d="M4 5H20V16H11L6.5 20V16H4Z"/>"#,
            Self::Document => r#"<path d="M6 3H14L18 7V21H6ZM9.5 11.5H14.5M9.5 15.5H14.5"/>"#,
            Self::Play => r#"<circle cx="12" cy="12" r="9"/><path d="M10 8.5 15.5 12 10 15.5Z"/>"#,
            Self::Brush => {
                r#"<path d="M19.5 4.5 11 13M9 13C6 13 6.5 17 3.5 18.5 7 20.5 12 19.5 11.5 15.5Z"/>"#
            }
            Self::Gamepad => {
                r#"<path d="M7 7H17C20 7 21.5 17.5 19 18 17 18.4 16 15 14.5 15H9.5C8 15 7 18.4 5 18 2.5 17.5 4 7 7 7ZM8.5 9.7V12.3M7.2 11H9.8M15.5 11H15.6"/>"#
            }
            Self::Code => r#"<path d="M8.5 7 3.5 12 8.5 17M15.5 7 20.5 12 15.5 17"/>"#,
            Self::Wrench => {
                r#"<path d="M20 7.5A5 5 0 0 1 13.5 13L7 19.5A1.8 1.8 0 0 1 4.5 17L11 10.5A5 5 0 0 1 16.5 4L13.8 6.7 14.4 9.6 17.3 10.2Z"/>"#
            }
            Self::Trash => r#"<path d="M4 7H20M9 7V4H15V7M6 7 7 20H17L18 7M10 11V16M14 11V16"/>"#,
            Self::Installed => {
                r#"<path d="M4 5H20V16H4ZM9 20H15M12 16V20M8.8 10.6 11 12.8 15.2 8.4"/>"#
            }
        }
    }
}

/// Rangi `text_color` dan olinadi.
pub(crate) fn icon(icon: Icon, size: f32) -> Svg {
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        icon.paths()
    );
    svg(ImageSrc::svg_markup(&markup))
        .size(px(size))
        .flex_shrink_0()
}
