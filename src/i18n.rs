//! Ilova tili. Matnlar ishlatiladigan joyida uch tilda yoziladi:
//! `tr!("Ochish", "Открыть", "Open")`. Til almashganda interfeys to'liq
//! qayta quriladi, shuning uchun matnlar signalga bog'lanmaydi.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Uz,
    Ru,
    En,
}

impl Lang {
    pub const ALL: [Self; 3] = [Self::Uz, Self::Ru, Self::En];

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Uz => "uz",
            Self::Ru => "ru",
            Self::En => "en",
        }
    }

    pub(crate) fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|lang| lang.code() == code.trim())
    }

    /// Almashtirgichdagi nomi: har doim o'z tilida.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Uz => "O'zbek",
            Self::Ru => "Русский",
            Self::En => "English",
        }
    }
}

/// Boshlang'ich til inglizcha. Yadro testlari matnlarni o'zbekcha tekshiradi.
static CURRENT: AtomicU8 = AtomicU8::new(if cfg!(test) { Lang::Uz } else { Lang::En } as u8);

pub fn current() -> Lang {
    Lang::ALL[usize::from(CURRENT.load(Ordering::Relaxed)) % Lang::ALL.len()]
}

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// O'zgarmas matn: `tr!(uz, ru, en)`.
macro_rules! tr {
    ($uz:expr, $ru:expr, $en:expr $(,)?) => {
        match $crate::i18n::current() {
            $crate::i18n::Lang::Uz => $uz,
            $crate::i18n::Lang::Ru => $ru,
            $crate::i18n::Lang::En => $en,
        }
    };
}

/// Qiymat qo'yiladigan matn: `trf!("{n} ta", "{n} шт.", "{n} items")`.
macro_rules! trf {
    ($uz:literal, $ru:literal, $en:literal $(, $value:expr)* $(,)?) => {
        match $crate::i18n::current() {
            $crate::i18n::Lang::Uz => format!($uz $(, $value)*),
            $crate::i18n::Lang::Ru => format!($ru $(, $value)*),
            $crate::i18n::Lang::En => format!($en $(, $value)*),
        }
    };
}
