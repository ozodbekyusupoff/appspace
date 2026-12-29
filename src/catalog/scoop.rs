//! Scoop manbasi: "Extras" to'plamining manifestlari. Scoop'ning o'zi kerak
//! emas: fayl manzili va xeshi manifestda yozilgan.

use std::{
    io::{Cursor, Read},
    path::Path,
};

use serde_json::Value;

use super::{Details, Package, Query, Source, http, web_url};
use crate::install::plan::{self, Action, Arch, Format, Hash, Machine, Plan};

const URL: &str = "https://codeload.github.com/ScoopInstaller/Extras/zip/refs/heads/master";

pub struct Scoop(Vec<(String, Value)>);

impl Scoop {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let bytes = http::cached(dir, "scoop-extras.zip", URL)?;
        let fail = |e: &dyn std::fmt::Display| {
            trf!(
                "Scoop ro'yxatini o'qib bo'lmadi: {e}",
                "не удалось прочитать список Scoop: {e}",
                "could not read the Scoop list: {e}"
            )
        };
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| fail(&e))?;
        let mut apps = Vec::new();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).map_err(|e| fail(&e))?;
            let Some((folder, name)) = file.name().rsplit_once('/') else {
                continue;
            };
            let Some(name) = name
                .strip_suffix(".json")
                .filter(|_| folder.ends_with("/bucket"))
            else {
                continue;
            };
            let name = name.to_owned();
            let mut text = String::new();
            // Bitta buzuq manifest qolganlarini to'smaydi.
            if file.read_to_string(&mut text).is_err() {
                continue;
            }
            if let Ok(manifest) = serde_json::from_str(text.trim_start_matches('\u{feff}')) {
                apps.push((name, manifest));
            }
        }
        Ok(Self(apps))
    }

    pub fn search(&self, query: &Query, machine: Machine) -> Vec<Package> {
        let mut hits: Vec<(i32, Package)> = self
            .0
            .iter()
            .filter_map(|(id, manifest)| {
                let title = title(id, manifest);
                let score = query.score(&title, id, "", "");
                // O'rnatib bo'lmaydigani ro'yxatga chiqmaydi.
                (score > 0 && plan(id, manifest, machine).is_ok())
                    .then(|| (score, package(id, title, manifest)))
            })
            .collect();
        hits.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        hits.into_iter()
            .take(25)
            .map(|(_, package)| package)
            .collect()
    }

    pub fn plan(&self, id: &str, machine: Machine) -> Result<Plan, String> {
        let (id, manifest) = self.0.iter().find(|(known, _)| known == id).ok_or(tr!(
            "dastur Scoop'da topilmadi",
            "программа не найдена в Scoop",
            "the app was not found on Scoop"
        ))?;
        plan(id, manifest, machine)
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// Yorliqning nomi: `obs-studio` emas, "OBS Studio".
fn title(id: &str, manifest: &Value) -> String {
    shortcut(manifest, &Value::Null)
        .and_then(|link| link.get(1)?.as_str())
        .map(|name| name.rsplit(['/', '\\']).next().unwrap_or(name).to_owned())
        .unwrap_or_else(|| id.to_owned())
}

/// Birinchi yorliq: `[dastur, nomi, ...]`.
fn shortcut<'a>(manifest: &'a Value, build: &'a Value) -> Option<&'a Value> {
    let links = |value: &'a Value| value.get("shortcuts")?.get(0);
    links(build).or_else(|| links(manifest)).or_else(|| {
        manifest
            .get("architecture")?
            .as_object()?
            .values()
            .find_map(links)
    })
}

fn package(id: &str, title: String, manifest: &Value) -> Package {
    let homepage = text(manifest, "homepage");
    let license = manifest
        .get("license")
        .map_or("", |l| l.as_str().unwrap_or(text(l, "identifier")));
    let mut details = Details {
        description: text(manifest, "description").to_owned(),
        version: text(manifest, "version").to_owned(),
        license: license.to_owned(),
        homepage: web_url(homepage),
        license_url: manifest
            .get("license")
            .and_then(|l| web_url(text(l, "url"))),
        ..Details::default()
    };
    details.fact(tr!("Sayt", "Сайт", "Website"), super::host(homepage));
    Package {
        publisher: super::host(homepage).trim_start_matches("www.").to_owned(),
        version: details.version.clone(),
        details: Some(Box::new(details)),
        ..Package::new(Source::Scoop, id, title)
    }
}

fn plan(id: &str, manifest: &Value, machine: Machine) -> Result<Plan, String> {
    let null = Value::Null;
    let builds = manifest.get("architecture").unwrap_or(&null);
    let order: &[(&str, &str)] = match machine.arch {
        Arch::Arm64 => &[("arm64", "arm64"), ("64bit", "x64"), ("32bit", "x86")],
        Arch::X64 => &[("64bit", "x64"), ("32bit", "x86")],
        Arch::X86 => &[("32bit", "x86")],
    };
    let build = order
        .iter()
        .filter(|(_, arch)| plan::arch_rank(arch, machine).is_some())
        .find_map(|(name, _)| builds.get(name))
        .unwrap_or(&null);
    let field = |name: &str| {
        build
            .get(name)
            .or_else(|| manifest.get(name))
            .unwrap_or(&null)
    };
    let special = || {
        tr!(
            "bu Scoop paketi maxsus o'rnatishni talab qiladi",
            "этому пакету Scoop нужна особая установка",
            "this Scoop package needs a custom install"
        )
        .to_owned()
    };

    // Bir nechta fayldan yig'iladigan paketlar qo'llanmaydi.
    let url = field("url").as_str().ok_or_else(special)?;
    if !field("installer").is_null() {
        return Err(special());
    }
    let hash = field("hash").as_str().unwrap_or_default();
    let hash = Hash::from_hex(hash.rsplit(':').next().unwrap_or_default()).ok_or(tr!(
        "manifestda ishonchli xesh yo'q",
        "в манифесте нет надёжного хеша",
        "the manifest has no strong hash"
    ))?;
    // `...exe#/dl.7z`: Scoop o'rnatuvchini arxiv kabi ochadi, biz esa uni
    // o'rnatuvchining o'zi sifatida ishga tushiramiz.
    let (address, renamed) = url.split_once('#').unwrap_or((url, ""));
    let file = address.split('?').next().unwrap_or_default().to_lowercase();
    let file = file.rsplit('/').next().unwrap_or_default();
    let program = || -> Result<String, String> {
        let link = shortcut(manifest, build)
            .and_then(|l| l.get(0)?.as_str())
            .ok_or_else(special)?;
        let folder = field("extract_dir").as_str().unwrap_or_default();
        let path = format!("{folder}/{link}").replace('\\', "/");
        Ok(path.trim_start_matches('/').to_owned())
    };
    let archive = |format| {
        Ok::<_, String>(Action::Archive {
            format,
            file: program()?,
            action: Box::new(Action::Portable),
        })
    };
    let action = if manifest.get("innosetup").and_then(Value::as_bool) == Some(true) {
        Action::Run {
            arguments: plan::INNO.to_owned(),
        }
    } else if file.ends_with(".zip") {
        archive(Format::Zip)?
    } else if file.ends_with(".7z") {
        archive(Format::SevenZip)?
    } else if file.ends_with(".msi") {
        Action::Msi {
            arguments: plan::MSI.to_owned(),
        }
    } else if file.ends_with(".exe") && renamed.ends_with(".7z") {
        Action::Detect {
            name: format!("{id}-setup.exe"),
        }
    } else if file.ends_with(".exe") {
        program()?;
        Action::Portable
    } else {
        return Err(special());
    };
    Ok(Plan::simple(address, hash, action))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PC: Machine = Machine {
        arch: Arch::X64,
        windows: [10, 0, 26100, 0],
    };

    #[test]
    fn a_real_manifest_gives_a_plan() {
        let vlc: Value =
            serde_json::from_slice(include_bytes!("../../tests/data/scoop-vlc.json")).unwrap();
        let plan = plan("vlc", &vlc, PC).unwrap();
        assert!(plan.url.ends_with("vlc-3.0.24-win64.7z"));
        assert_eq!(
            plan.action,
            Action::Archive {
                format: Format::SevenZip,
                file: "vlc-3.0.24/vlc.exe".to_owned(),
                action: Box::new(Action::Portable),
            }
        );
        assert_eq!(title("vlc", &vlc), "VLC media player");
    }

    #[test]
    fn packages_with_their_own_script_are_refused() {
        let app = serde_json::json!({
            "url": "https://a.b/x.exe", "hash": "a".repeat(64),
            "installer": { "script": "..." }, "shortcuts": [["x.exe", "X"]],
        });
        assert!(plan("x", &app, PC).is_err());
    }
}
