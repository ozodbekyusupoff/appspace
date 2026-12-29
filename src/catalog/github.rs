//! GitHub: loyihalarni qidirish va oxirgi relizidan Windows faylini tanlash.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

use serde::Deserialize;

use super::{Details, Package, Query, Source, grouped, http, web_url};
use crate::install::plan::{Action, Format, Hash, Machine, Plan, arch_rank};

const API: &str = "https://api.github.com";

#[derive(Deserialize)]
struct Found {
    items: Vec<Repository>,
}

#[derive(Deserialize)]
struct Repository {
    full_name: String,
    name: String,
    description: Option<String>,
    html_url: String,
    homepage: Option<String>,
    stargazers_count: u64,
    owner: Owner,
    license: Option<License>,
    #[serde(default)]
    archived: bool,
}

#[derive(Deserialize)]
struct Owner {
    login: String,
    avatar_url: String,
}

#[derive(Deserialize)]
struct License {
    name: String,
}

#[derive(Deserialize, Clone)]
struct Release {
    tag_name: String,
    #[serde(default)]
    published_at: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    /// `sha256:...`; eski relizlarda yo'q.
    #[serde(default)]
    digest: Option<String>,
}

pub fn search(query: &Query) -> Result<Vec<Package>, String> {
    let words = http::encode(query.text());
    // Kam ma'lum loyihalar chiqmaydi: bu yerda fayllarni hech kim tekshirmaydi.
    let url = format!(
        "{API}/search/repositories?q={words}+in:name,description+stars:%3E=100+archived:false&per_page=20"
    );
    parse_search(&http::get(&url).map_err(limit)?)
}

fn parse_search(json: &[u8]) -> Result<Vec<Package>, String> {
    let found: Found = serde_json::from_slice(json).map_err(|e| {
        trf!(
            "GitHub javobini o'qib bo'lmadi: {e}",
            "не удалось прочитать ответ GitHub: {e}",
            "could not read the GitHub reply: {e}"
        )
    })?;
    Ok(found
        .items
        .into_iter()
        .filter(|r| !r.archived)
        .map(package)
        .collect())
}

fn package(repository: Repository) -> Package {
    let description = repository.description.unwrap_or_default();
    let mut details = Details {
        description,
        license: repository.license.map(|l| l.name).unwrap_or_default(),
        homepage: repository
            .homepage
            .as_deref()
            .and_then(web_url)
            .or_else(|| web_url(&repository.html_url)),
        ..Details::default()
    };
    let stars = grouped(repository.stargazers_count);
    details.fact(tr!("Yulduzlar", "Звёзды", "Stars"), &stars);
    Package {
        publisher: repository.owner.login,
        tagline: details.description.clone(),
        icon: web_url(&repository.owner.avatar_url),
        details: Some(Box::new(details)),
        ..Package::new(Source::GitHub, repository.full_name, repository.name)
    }
}

/// GitHub ro'yxatdan o'tmaganlarga soatiga cheklangan so'rov beradi.
fn limit(error: String) -> String {
    if error.contains("403") || error.contains("429") {
        tr!(
            "so'rovlar soni oshib ketdi, birozdan so'ng qayta urining",
            "слишком много запросов, повторите чуть позже",
            "too many requests, try again in a while"
        )
        .to_owned()
    } else {
        error
    }
}

fn release(id: &str) -> Result<Release, String> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Release>>> = LazyLock::new(Mutex::default);
    if let Some(known) = KNOWN.lock().ok().and_then(|known| known.get(id).cloned()) {
        return Ok(known);
    }
    let bytes = http::get(&format!("{API}/repos/{id}/releases/latest")).map_err(|error| {
        if error.contains("404") {
            tr!(
                "bu loyihaning tayyor relizi yo'q",
                "у проекта нет готового релиза",
                "this project has no release"
            )
            .to_owned()
        } else {
            limit(error)
        }
    })?;
    let release: Release = serde_json::from_slice(&bytes).map_err(|e| {
        trf!(
            "GitHub javobini o'qib bo'lmadi: {e}",
            "не удалось прочитать ответ GitHub: {e}",
            "could not read the GitHub reply: {e}"
        )
    })?;
    if let Ok(mut known) = KNOWN.lock() {
        known.insert(id.to_owned(), release.clone());
    }
    Ok(release)
}

pub fn details(package: &Package, machine: Machine) -> Result<Details, String> {
    let release = release(&package.key.id)?;
    let asset = choose(&release.assets, machine).ok_or_else(no_file)?;
    let mut details = package.details.as_deref().cloned().unwrap_or_default();
    details.version = release.tag_name.trim_start_matches(['v', 'V']).to_owned();
    details.size = Some(asset.size);
    details.fact(tr!("Fayl", "Файл", "File"), &asset.name);
    let date = release.published_at.unwrap_or_default();
    details.fact(
        tr!("Chiqarilgan", "Дата выпуска", "Released"),
        date.get(..10).unwrap_or_default(),
    );
    let checked = if hash(asset) == Hash::None {
        tr!(
            "GitHub xesh bermagan",
            "GitHub не дал хеш",
            "GitHub gave no hash"
        )
    } else {
        tr!("SHA-256 bilan", "По SHA-256", "By SHA-256")
    };
    details.fact(tr!("Tekshiruv", "Проверка", "Verification"), checked);
    Ok(details)
}

fn no_file() -> &'static str {
    tr!(
        "bu loyihada Windows uchun tayyor fayl yo'q",
        "в проекте нет готового файла для Windows",
        "this project has no file for Windows"
    )
}

pub fn plan(id: &str, machine: Machine) -> Result<Plan, String> {
    let release = release(id)?;
    let asset = choose(&release.assets, machine).ok_or_else(no_file)?;
    let name = asset.name.to_lowercase();
    let action = if name.ends_with(".msi") {
        Action::Msi {
            arguments: crate::install::plan::MSI.to_owned(),
        }
    } else if name.ends_with(".exe") {
        Action::Detect {
            name: asset.name.clone(),
        }
    } else if name.ends_with(".zip") || name.ends_with(".7z") {
        let format = if name.ends_with(".zip") {
            Format::Zip
        } else {
            Format::SevenZip
        };
        Action::Archive {
            format,
            file: String::new(),
            action: Box::new(Action::Portable),
        }
    } else {
        Action::Msix
    };
    Ok(Plan::simple(
        &asset.browser_download_url,
        hash(asset),
        action,
    ))
}

fn hash(asset: &Asset) -> Hash {
    asset
        .digest
        .as_deref()
        .and_then(|digest| Hash::from_hex(digest.strip_prefix("sha256:")?))
        .unwrap_or(Hash::None)
}

/// Relizdagi fayllardan shu kompyuterga eng mosi.
fn choose(assets: &[Asset], machine: Machine) -> Option<&Asset> {
    assets
        .iter()
        .filter_map(|asset| Some((rank(&asset.name, machine)?, asset)))
        .min_by_key(|(rank, asset)| (*rank, asset.name.len()))
        .map(|(_, asset)| asset)
}

/// Kichigi yaxshiroq; `None`: bu fayl kerak emas.
fn rank(name: &str, machine: Machine) -> Option<(u8, u8)> {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let kind = match name.rsplit('.').next()? {
        "exe" if name.contains("setup") || name.contains("install") => 0,
        "exe" if name.contains("portable") => 3,
        "exe" => 1,
        "msi" => 1,
        "msixbundle" | "msix" => 2,
        // Arxiv nomida Windows aytilmasa, bu boshqa tizim yoki manba kodi.
        "zip" | "7z" if name.contains("win") && !name.contains("darwin") => 4,
        _ => return None,
    };
    if has(&[
        "linux", "macos", "mac", "osx", "darwin", "android", "symbols", "pdb", "debug", "src",
        "source",
    ]) {
        return None;
    }
    let arch = if has(&["arm64", "aarch64", "winarm64"]) {
        "arm64"
    } else if name.contains("x86_64") || has(&["x64", "amd64", "win64", "64bit", "64", "w64"]) {
        "x64"
    } else if has(&["x86", "i686", "i386", "ia32", "win32", "32bit", "32", "w32"]) {
        "x86"
    } else if has(&["arm", "armv7"]) {
        return None;
    } else {
        "neutral"
    };
    Some((4 - arch_rank(arch, machine)?, kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::plan::Arch;

    const PC: Machine = Machine {
        arch: Arch::X64,
        windows: [10, 0, 26100, 0],
    };

    fn pick(names: &[&str], arch: Arch) -> Option<String> {
        let assets: Vec<Asset> = names
            .iter()
            .map(|name| Asset {
                name: (*name).to_owned(),
                size: 1,
                browser_download_url: String::new(),
                digest: None,
            })
            .collect();
        choose(&assets, Machine { arch, ..PC }).map(|a| a.name.clone())
    }

    #[test]
    fn the_right_file_of_real_releases_is_chosen() {
        let sharex = [
            "ShareX-18.0.1-portable.zip",
            "ShareX-18.0.1-setup.exe",
            "ShareX-18.0.1-setup-arm64.exe",
            "ShareX-18.0.1-setup-x64.exe.sha256",
        ];
        assert_eq!(
            pick(&sharex, Arch::X64).as_deref(),
            Some("ShareX-18.0.1-setup.exe")
        );
        assert_eq!(
            pick(&sharex, Arch::Arm64).as_deref(),
            Some("ShareX-18.0.1-setup-arm64.exe")
        );
        let rustdesk = [
            "rustdesk-1.4.4-aarch64.dmg",
            "rustdesk-1.4.4-x86_64.deb",
            "rustdesk-1.4.4-x86_64.exe",
            "rustdesk-1.4.4-x86_64.msi",
            "rustdesk-1.4.4-x86-sciter.exe",
        ];
        assert_eq!(
            pick(&rustdesk, Arch::X64).as_deref(),
            Some("rustdesk-1.4.4-x86_64.exe")
        );
        let cli = [
            "tool-darwin-amd64.zip",
            "tool-linux-amd64.zip",
            "tool-windows-amd64.zip",
        ];
        assert_eq!(
            pick(&cli, Arch::X64).as_deref(),
            Some("tool-windows-amd64.zip")
        );
    }

    #[test]
    fn a_project_without_windows_files_has_none() {
        assert_eq!(
            pick(&["app.AppImage", "app-macos.zip", "source.zip"], Arch::X64),
            None
        );
    }

    #[test]
    fn the_answer_is_read() {
        let json = br#"{"total_count":1,"items":[{"full_name":"a/b","name":"b","description":null,
            "html_url":"https://github.com/a/b","homepage":"","stargazers_count":12345,
            "owner":{"login":"a","avatar_url":"https://avatars.githubusercontent.com/u/1"},
            "license":{"name":"MIT License","spdx_id":"MIT"},"archived":false}]}"#;
        let found = parse_search(json).unwrap();
        assert_eq!(found[0].key.id, "a/b");
        let details = found[0].details.as_ref().unwrap();
        assert_eq!(details.facts[0].1, "12 345");
        assert_eq!(details.homepage.as_deref(), Some("https://github.com/a/b"));
    }
}
