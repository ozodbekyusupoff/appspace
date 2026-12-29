//! Dasturlar katalogi: manbalar, umumiy turlar va qidiruv tartibi.
//! Bu modul interfeysni bilmaydi, shuning uchun alohida sinaladi.

pub mod choco;
pub mod github;
pub(crate) mod http;
pub mod icons;
pub mod installed;
pub mod manifest;
pub mod msstore;
pub mod picks;
mod rank;
pub mod scoop;
pub mod winget;

pub use rank::{Query, sort, unique};

/// Dastur topiladigan manba. Hech biri o'z dasturini talab qilmaydi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Winget,
    Store,
    Choco,
    Scoop,
    GitHub,
}

impl Source {
    pub const ALL: [Self; 5] = [
        Self::Winget,
        Self::Store,
        Self::Choco,
        Self::Scoop,
        Self::GitHub,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::Store => "Microsoft Store",
            Self::Choco => "Chocolatey",
            Self::Scoop => "Scoop",
            Self::GitHub => "GitHub",
        }
    }
}

/// Dasturning yagona kaliti: bir ID ikki manbada uchrashi mumkin.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub source: Source,
    pub id: String,
}

/// Qidiruv natijasidagi bitta dastur.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub key: Key,
    pub name: String,
    pub publisher: String,
    /// Nom ostidagi qisqa izoh; bo'sh bo'lsa nashriyot ko'rsatiladi.
    pub tagline: String,
    /// winget'dagi qisqa nom (`vlc`, `vscode`): asosiy dasturni ajratadi.
    pub moniker: String,
    /// Bo'sh bo'lsa, manba versiyani qidiruvda aytmaydi.
    pub version: String,
    /// Manbaga xos xesh: winget'da manifestniki, Chocolatey'da paketniki.
    pub hash: String,
    pub icon: Option<String>,
    /// Qidiruv bilan birga kelgan to'liq ma'lumot.
    pub details: Option<Box<Details>>,
}

impl Package {
    pub(crate) fn new(source: Source, id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: Key {
                source,
                id: id.into(),
            },
            name: name.into(),
            publisher: String::new(),
            tagline: String::new(),
            moniker: String::new(),
            version: String::new(),
            hash: String::new(),
            icon: None,
            details: None,
        }
    }
}

/// Dastur haqida to'liq ma'lumot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Details {
    pub description: String,
    pub version: String,
    /// Yuklanadigan faylning hajmi, bayt.
    pub size: Option<u64>,
    pub license: String,
    pub screenshots: Vec<String>,
    /// `(nomi, qiymati)`: bo'sh qiymatlar qo'shilmaydi.
    pub facts: Vec<(&'static str, String)>,
    pub homepage: Option<String>,
    pub license_url: Option<String>,
}

impl Details {
    pub(crate) fn fact(&mut self, name: &'static str, value: &str) {
        let value = value.trim();
        if !value.is_empty() {
            self.facts.push((name, value.to_owned()));
        }
    }
}

/// Faqat veb manzillarni o'tkazadi: manifestdagi boshqa sxema (masalan
/// `file:`) brauzerga yuborilmaydi.
pub(crate) fn web_url(url: &str) -> Option<String> {
    let url = url.trim();
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_owned())
}

/// Ikonka manzilini tuzatadi: Wikimedia ixtiyoriy o'lchamdagi nusxani endi
/// bermaydi, RawGit esa yopilgan.
pub(crate) fn image_url(url: &str) -> Option<String> {
    let url = web_url(url)?;
    if url.contains("upload.wikimedia.org/") && url.contains("/thumb/") {
        let original = url.rsplit_once('/')?.0;
        return Some(original.replacen("/thumb/", "/", 1));
    }
    for host in ["https://cdn.rawgit.com/", "https://rawgit.com/"] {
        if let Some((owner, rest)) = url.strip_prefix(host).and_then(|r| r.split_once('/')) {
            let (repository, rest) = rest.split_once('/')?;
            let (branch, path) = rest.split_once('/')?;
            return Some(format!(
                "https://cdn.jsdelivr.net/gh/{owner}/{repository}@{branch}/{path}"
            ));
        }
    }
    Some(url)
}

pub(crate) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    rest.split(['/', ':', '?']).next().unwrap_or_default()
}

/// `22558095` -> `22 558 095`.
pub(crate) fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::image_url;

    #[test]
    fn dead_icon_hosts_are_replaced() {
        assert_eq!(
            image_url(
                "https://upload.wikimedia.org/wikipedia/commons/thumb/9/9a/A.svg/800px-A.svg.png"
            )
            .as_deref(),
            Some("https://upload.wikimedia.org/wikipedia/commons/9/9a/A.svg")
        );
        assert_eq!(
            image_url("https://cdn.rawgit.com/o/r/abc/icons/vlc.png").as_deref(),
            Some("https://cdn.jsdelivr.net/gh/o/r@abc/icons/vlc.png")
        );
        assert_eq!(image_url("file:///c:/x.png"), None);
    }
}
