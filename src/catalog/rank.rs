//! Natijalarni so'rovga yaqinligi bo'yicha tartiblash.

use std::collections::HashMap;

use super::{Package, Source};

/// Tayyorlangan so'rov: har bir dastur uchun qayta hisoblanmaydi.
#[derive(Debug, Clone)]
pub struct Query {
    lower: String,
    compact: String,
    words: Vec<String>,
}

/// Faqat harf va raqamlar: "7-Zip" va "7zip" bir xil bo'ladi.
pub(super) fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl Query {
    /// Harf yoki raqami yo'q so'rovga `None`.
    pub fn new(text: &str) -> Option<Self> {
        let lower = text.trim().to_lowercase();
        let compact = compact(&lower);
        if compact.is_empty() {
            return None;
        }
        let words = lower.split_whitespace().map(str::to_owned).collect();
        Some(Self {
            lower,
            compact,
            words,
        })
    }

    pub fn text(&self) -> &str {
        &self.lower
    }

    /// Dastur so'rovga qanchalik mos: 0 mos emas degani. `extra`: teglar va
    /// buyruqlar, kichik harfda.
    pub(super) fn score(&self, name: &str, id: &str, moniker: &str, extra: &str) -> i32 {
        let name_lower = name.to_lowercase();
        let id_lower = id.to_lowercase();
        let name_compact = compact(name);
        let id_name = id_lower
            .rsplit_once('.')
            .map_or(id_lower.as_str(), |(_, n)| n);
        let base = if !moniker.is_empty() && compact(moniker) == self.compact {
            1000
        } else if name_compact == self.compact || id_lower == self.lower {
            980
        } else if compact(id_name) == self.compact {
            900
        } else if name_compact.starts_with(&self.compact) {
            800
        } else if name_lower.contains(&format!(" {}", self.lower)) {
            650
        } else if name_compact.contains(&self.compact) || compact(&id_lower).contains(&self.compact)
        {
            450
        } else if self
            .words
            .iter()
            .all(|w| name_lower.contains(w) || id_lower.contains(w))
        {
            400
        } else if extra.split(' ').any(|tag| tag == self.lower) {
            250
        } else if self
            .words
            .iter()
            .all(|w| name_lower.contains(w) || id_lower.contains(w) || extra.contains(w))
        {
            150
        } else {
            return 0;
        };
        // Bir xil moslikda qisqa nom asosiy dasturning o'zi bo'ladi.
        base - (name.chars().count().min(90) as i32)
    }

    /// Xato yozilgan nom: "telegramm", "crome". 0 mos emas degani.
    pub(super) fn fuzzy_score(&self, name: &str, moniker: &str) -> i32 {
        let length = self.compact.chars().count();
        if length < 4 {
            return 0;
        }
        let allowed = if length < 8 { 1 } else { 2 };
        let distance = name
            .split(|c: char| !c.is_alphanumeric())
            .chain([moniker])
            .filter(|word| word.chars().count().abs_diff(length) <= allowed)
            .map(|word| strsim::damerau_levenshtein(&word.to_lowercase(), &self.compact))
            .min();
        match distance {
            Some(d) if d <= allowed => 350 - 60 * d as i32 - name.chars().count().min(90) as i32,
            _ => 0,
        }
    }
}

/// Manbalar natijasini bitta ro'yxatga yig'adi: avval eng mosi. Onlayn
/// manbalar o'zi topgan, lekin nomi mos kelmagan dasturlar oxirida qoladi.
pub fn sort(query: &Query, lists: Vec<Vec<Package>>) -> Vec<Package> {
    let mut scored: Vec<(i32, Package)> = lists
        .into_iter()
        .flat_map(|list| {
            list.into_iter().enumerate().map(|(index, package)| {
                let id = package.key.id.rsplit('/').next().unwrap_or_default();
                let score = query.score(&package.name, id, &package.moniker, "");
                let score = if score > 0 {
                    score
                } else {
                    60 - (index as i32).min(59)
                };
                // Teng bo'lsa, qat'iyroq tekshiriladigan manba birinchi.
                // GitHub'da bir xil nomli begona loyihalar ko'p: u pastroq.
                let source = match package.key.source {
                    Source::Winget => 4,
                    Source::Store => 3,
                    Source::Choco => 2,
                    Source::Scoop => 1,
                    Source::GitHub => -(score / 3),
                };
                (score + source, package)
            })
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, package)| package).collect()
}

/// Bir dastur bir necha manbada topilsa, birinchisini qoldiradi.
pub fn unique(packages: &[Package]) -> Vec<Package> {
    let mut known: HashMap<String, Source> = HashMap::new();
    let mut kept = Vec::new();
    for package in packages {
        let id = package.key.id.as_str();
        let id = id
            .strip_suffix(".install")
            .or_else(|| id.strip_suffix(".portable"))
            .unwrap_or(id);
        let id = id.rsplit(['.', '/']).next().unwrap_or(id);
        let names = [
            compact(&package.name),
            compact(id),
            compact(&package.moniker),
        ];
        // Bitta manbaning o'zidagi nashrlar (Stable, Beta) turlicha qoladi.
        let repeated = names.iter().any(|name| {
            known.get(name).is_some_and(|source| {
                *source != package.key.source || package.key.source == Source::Choco
            })
        });
        if repeated {
            continue;
        }
        for name in names {
            // Juda qisqa yoki umumiy bo'laklar bo'yicha solishtirilmaydi.
            if name.chars().count() > 2 && name != "app" && name != "desktop" {
                known.entry(name).or_insert(package.key.source);
            }
        }
        kept.push(package.clone());
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(query: &str, name: &str, id: &str, moniker: &str) -> i32 {
        Query::new(query).unwrap().score(name, id, moniker, "")
    }

    #[test]
    fn punctuation_and_spaces_do_not_matter() {
        assert!(score("7zip", "7-Zip", "7zip.7zip", "") > 900);
        assert!(
            score(
                "vs code",
                "Microsoft Visual Studio Code",
                "Microsoft.VisualStudioCode",
                "vscode"
            ) > 900
        );
    }

    #[test]
    fn the_program_itself_beats_its_addons() {
        assert!(
            score(
                "telegram",
                "Telegram Desktop",
                "Telegram.TelegramDesktop",
                ""
            ) > score("telegram", "Bot for Telegram", "Acme.Bot", "")
        );
    }

    #[test]
    fn typos_match_and_unrelated_names_do_not() {
        let query = Query::new("crome").unwrap();
        assert!(query.fuzzy_score("Google Chrome", "chrome") > 0);
        assert_eq!(query.fuzzy_score("Mozilla Firefox", "firefox"), 0);
    }

    #[test]
    fn an_empty_query_is_none() {
        assert!(Query::new("  .. ").is_none());
    }

    #[test]
    fn one_program_from_many_sources_is_shown_once() {
        let list = [
            Package::new(Source::Winget, "VideoLAN.VLC", "VLC media player"),
            Package::new(Source::Choco, "vlc.install", "VLC media player"),
            Package::new(Source::Scoop, "vlc", "VLC"),
            Package::new(Source::GitHub, "videolan/vlc", "vlc"),
            Package::new(Source::Winget, "VideoLAN.VLC.Nightly", "VLC media player"),
        ];
        let kept = unique(&list);
        assert_eq!(
            kept.iter().map(|p| p.key.source).collect::<Vec<_>>(),
            [Source::Winget; 2]
        );
    }
}
