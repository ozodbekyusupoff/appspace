//! Chocolatey hamjamiyat manbasi. Chocolatey'ning o'zi kerak emas: paket
//! (`.nupkg`, aslida zip) ochiladi va o'rnatish skriptidan fayl manzili,
//! xeshi va jim rejim kaliti o'qib olinadi. Skriptning o'zi hech qachon
//! ishga tushirilmaydi.

use std::{
    collections::HashMap,
    io::{Read, Seek},
};

use quick_xml::{Reader, events::Event};

use super::{Details, Package, Query, Source, grouped, http, web_url};
use crate::install::plan::{self, Action, Arch, Format, Hash, Machine, Plan, main_program};

const API: &str = "https://community.chocolatey.org/api/v2";

pub fn search(query: &Query) -> Result<Vec<Package>, String> {
    // OData matnida apostrof ikkilanadi.
    let term = http::encode(&query.text().replace('\'', "''"));
    let entries = parse(&http::get(&format!(
        "{API}/Search()?searchTerm=%27{term}%27&targetFramework=%27%27&includePrerelease=false\
         &$filter=IsLatestVersion&$top=25"
    ))?)?;
    Ok(entries
        .into_iter()
        .filter(|e| !e.hidden())
        .map(package)
        .collect())
}

/// Yuklab olinadigan paket.
pub struct Archive {
    pub url: String,
    pub hash: Hash,
    dependencies: Vec<String>,
}

impl Archive {
    /// Bo'sh "umumiy" paketning asl paketi: `vlc` -> `vlc.install`.
    pub fn real(&self, id: &str) -> Option<&str> {
        ["install", "portable"].iter().find_map(|kind| {
            let real = format!("{}.{kind}", id.to_lowercase());
            self.dependencies
                .iter()
                .map(String::as_str)
                .find(|d| d.to_lowercase() == real)
        })
    }

    /// Kerakli umumiy qismlarning winget'dagi ID'lari.
    fn runtimes(&self) -> Vec<String> {
        self.dependencies
            .iter()
            .filter_map(|id| {
                let id = id.to_lowercase();
                if id == "vcredist140" || id == "vcredist2015" || id == "vcredist2017" {
                    return Some("Microsoft.VCRedist.2015+.x64".to_owned());
                }
                let version = id
                    .strip_prefix("dotnet-")?
                    .strip_suffix(".0-desktopruntime")?;
                version
                    .bytes()
                    .all(|b| b.is_ascii_digit())
                    .then(|| format!("Microsoft.DotNet.DesktopRuntime.{version}"))
            })
            .collect()
    }
}

/// Paketning oxirgi versiyasi.
pub fn archive(id: &str) -> Result<Archive, String> {
    // Solishtirish harf kattaligiga sezgir: `GoogleChrome`.
    let id = http::encode(&id.to_lowercase().replace('\'', "''"));
    let entry = parse(&http::get(&format!(
        "{API}/Packages()?$filter=(tolower(Id)%20eq%20%27{id}%27)%20and%20IsLatestVersion"
    ))?)?
    .into_iter()
    .next()
    .ok_or(tr!(
        "paket Chocolatey'da topilmadi",
        "пакет не найден в Chocolatey",
        "the package was not found on Chocolatey"
    ))?;
    if !entry.algorithm.eq_ignore_ascii_case("SHA512") {
        return Err(tr!(
            "Chocolatey paketining ishonchli xeshi yo'q",
            "у пакета Chocolatey нет надёжного хеша",
            "the Chocolatey package has no strong hash"
        )
        .to_owned());
    }
    Ok(Archive {
        hash: base64_hex(&entry.hash)
            .and_then(|hex| Hash::from_hex(&hex))
            .ok_or(tr!(
                "Chocolatey paketining xeshi buzilgan",
                "хеш пакета Chocolatey повреждён",
                "the Chocolatey package hash is damaged"
            ))?,
        url: format!(
            "{API}/package/{}/{}",
            http::encode(&entry.id),
            http::encode(&entry.version)
        ),
        // `id:versiya:framework|...`
        dependencies: entry
            .dependencies
            .split('|')
            .filter_map(|d| d.split(':').next())
            .filter(|d| !d.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}

fn base64_hex(text: &str) -> Option<String> {
    use std::fmt::Write;
    let mut out = String::new();
    let (mut bits, mut count) = (0_u32, 0);
    for byte in text.trim().trim_end_matches('=').bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            let _ = write!(out, "{:02x}", (bits >> count) & 0xff);
        }
    }
    Some(out)
}

// --- Paketdan reja ----------------------------------------------------------

/// O'rnatiladigan fayl qayerda.
#[derive(Debug)]
pub enum Resolved {
    /// Shu paketning ichida.
    Inside(Plan),
    /// Nashriyotning saytida.
    Remote(Plan),
}

/// Yuklangan paketni ochib, reja tuzadi.
pub fn resolve(
    archive: &Archive,
    file: impl Read + Seek,
    name: &str,
    machine: Machine,
) -> Result<Resolved, String> {
    let fail = |e: zip::result::ZipError| {
        trf!(
            "Chocolatey paketini ochib bo'lmadi: {e}",
            "не удалось открыть пакет Chocolatey: {e}",
            "could not open the Chocolatey package: {e}"
        )
    };
    let mut package = zip::ZipArchive::new(file).map_err(fail)?;
    let files: Vec<String> = package.file_names().map(str::to_owned).collect();
    let script = files
        .iter()
        .find(|f| f.to_lowercase().ends_with("tools/chocolateyinstall.ps1"));
    let mut text = String::new();
    if let Some(script) = script {
        let mut bytes = Vec::new();
        package
            .by_name(script)
            .map_err(fail)?
            .read_to_end(&mut bytes)
            .map_err(|e| {
                trf!(
                    "Chocolatey paketini o'qib bo'lmadi: {e}",
                    "не удалось прочитать пакет Chocolatey: {e}",
                    "could not read the Chocolatey package: {e}"
                )
            })?;
        text = String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{feff}')
            .to_owned();
    }
    let mut resolved = plan(&text, &files, name, machine)?;
    let (Resolved::Inside(plan) | Resolved::Remote(plan)) = &mut resolved;
    plan.dependencies = archive.runtimes();
    Ok(resolved)
}

fn special() -> &'static str {
    tr!(
        "bu Chocolatey paketi maxsus skript talab qiladi. Dasturni boshqa manbadan tanlang",
        "этому пакету Chocolatey нужен особый скрипт. Выберите программу из другого источника",
        "this Chocolatey package needs a custom script. Choose the app from another source"
    )
}

fn plan(script: &str, files: &[String], name: &str, machine: Machine) -> Result<Resolved, String> {
    let fields = Fields::read(script);
    if fields.dynamic {
        return Err(special().to_owned());
    }
    let wide = machine.arch != Arch::X86;
    let pick = |wide_name: &[&str], name: &[&str]| {
        wide.then(|| fields.get(wide_name))
            .flatten()
            .or_else(|| fields.get(name))
    };
    let codes: Vec<u32> = fields
        .get(&["validexitcodes"])
        .unwrap_or_default()
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|code| code.parse().ok())
        // Skriptlar "bekor qilindi" kodini ham joiz deb yozadi.
        .filter(|code| *code != 1223)
        .collect();
    let unzip = script.to_lowercase();
    let unzip =
        unzip.contains("install-chocolateyzippackage") || unzip.contains("get-chocolateyunzip");
    let silent = quiet_only(fields.get(&["silentargs"]).unwrap_or_default());
    let action = |file: &str| -> Result<Action, String> {
        let kind = fields
            .get(&["filetype", "installertype"])
            .unwrap_or_default()
            .to_lowercase();
        let file = file.split('?').next().unwrap_or_default().to_lowercase();
        if unzip || file.ends_with(".zip") {
            let format = if file.ends_with(".7z") {
                Format::SevenZip
            } else {
                Format::Zip
            };
            return Ok(Action::Archive {
                format,
                file: String::new(),
                action: Box::new(Action::Portable),
            });
        }
        if kind == "msi" || (kind.is_empty() && file.ends_with(".msi")) {
            let arguments = if silent.is_empty() {
                plan::MSI.to_owned()
            } else {
                silent.clone()
            };
            return Ok(Action::Msi { arguments });
        }
        if kind == "msu" || (!file.ends_with(".exe") && kind != "exe") {
            return Err(special().to_owned());
        }
        Ok(if silent.is_empty() {
            Action::Detect {
                name: file.rsplit('/').next().unwrap_or_default().to_owned(),
            }
        } else {
            Action::Run {
                arguments: silent.clone(),
            }
        })
    };

    if let Some(url) = pick(&["url64bit", "url64"], &["url", "url32"]) {
        let own = fields
            .get(&["url64bit", "url64"])
            .is_some_and(|wide| wide == url);
        let checksum = if own {
            fields.get(&["checksum64"])
        } else {
            fields.get(&["checksum", "checksum32"])
        };
        let url = web_url(url)
            .filter(|url| !url.contains(['$', '{', '`']))
            .ok_or_else(special)?;
        let hash = checksum.and_then(Hash::from_hex).ok_or(tr!(
            "Chocolatey paketida ishonchli xesh yo'q. Dasturni boshqa manbadan tanlang",
            "в пакете Chocolatey нет надёжного хеша. Выберите программу из другого источника",
            "the Chocolatey package has no strong hash. Choose the app from another source"
        ))?;
        let mut plan = Plan::simple(&url, hash, action(&url)?);
        plan.success = codes;
        return Ok(Resolved::Remote(plan));
    }

    // Manzil yo'q: o'rnatuvchi paketning ichida.
    let embedded: Vec<String> = files
        .iter()
        .filter(|f| {
            let f = f.to_lowercase();
            f.starts_with("tools/")
                && [".exe", ".msi", ".zip", ".7z"]
                    .iter()
                    .any(|end| f.ends_with(end))
        })
        .cloned()
        .collect();
    if embedded.is_empty() {
        return Err(special().to_owned());
    }
    let named = pick(&["file64"], &["file", "file32", "filefullpath"])
        .and_then(|path| path.rsplit(['\\', '/']).next())
        .and_then(|name| {
            embedded.iter().find(|f| {
                f.rsplit('/')
                    .next()
                    .is_some_and(|f| f.eq_ignore_ascii_case(name))
            })
        });
    let installs = script.to_lowercase().contains("install-chocolatey");
    let (inside, inner) = if installs {
        let file = named.or_else(|| {
            embedded.iter().min_by_key(|f| {
                let f = f.to_lowercase();
                let is_wide = f.contains("64");
                (is_wide != wide, f.contains("arm"))
            })
        });
        let file = file.ok_or_else(special)?.clone();
        match action(&file)? {
            // Arxiv ichida arxiv: kam uchraydi, qo'llanmaydi.
            Action::Archive { .. } => return Err(special().to_owned()),
            action => (file, action),
        }
    } else {
        // Portativ paket: dasturning o'zi `tools` ichida yotadi.
        (
            main_program(&embedded, name).ok_or_else(special)?,
            Action::Portable,
        )
    };
    let mut plan = Plan::simple(
        "",
        Hash::None,
        Action::Archive {
            format: Format::Zip,
            file: inside,
            action: Box::new(inner.clone()),
        },
    );
    plan.elevate = matches!(inner, Action::Msi { .. });
    plan.success = codes;
    Ok(Resolved::Inside(plan))
}

/// Log fayli kabi hisoblanadigan qismlarni olib tashlaydi: ular Chocolatey
/// muhitidagi o'zgaruvchilarga tayanadi, o'rnatishga ta'sir qilmaydi.
fn quiet_only(arguments: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in arguments.chars().chain([' ']) {
        if c == '"' {
            quoted = !quoted;
        }
        if c.is_whitespace() && !quoted {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        } else {
            word.push(c);
        }
    }
    let mut kept: Vec<String> = Vec::new();
    for word in words {
        if word.contains(['$', '{', '`']) {
            let log = |w: &String| w.to_lowercase().starts_with("/l") && !w.contains('=');
            if kept.last().is_some_and(log) {
                kept.pop();
            }
        } else {
            kept.push(word);
        }
    }
    kept.join(" ")
}

/// Skriptdagi `nom = qiymat` yozuvlari. PowerShell bajarilmaydi: faqat oddiy
/// matnlar va ular orasidagi havolalar tushuniladi.
struct Fields {
    values: HashMap<String, String>,
    /// Jim rejim kaliti bo'laklardan yig'iladi: uni taxmin qilib bo'lmaydi.
    dynamic: bool,
}

impl Fields {
    fn read(script: &str) -> Self {
        let mut fields = Self {
            values: HashMap::new(),
            dynamic: false,
        };
        for line in script.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let name = name.trim().trim_start_matches('$').to_lowercase();
            let value = value.trim();
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                continue;
            }
            if name == "silentargs" && value.to_lowercase().starts_with("$silentargs +") {
                fields.dynamic = true;
            }
            // Birinchisi olinadi: keyingilari odatda o'chirish uchun.
            if fields
                .values
                .get(&name)
                .is_none_or(|known| known.trim().is_empty())
                && let Some(value) = fields.value(value)
            {
                fields.values.insert(name, value);
            }
        }
        fields
    }

    fn get(&self, names: &[&str]) -> Option<&str> {
        names
            .iter()
            .filter_map(|name| self.values.get(*name))
            .map(|value| value.trim())
            .find(|value| !value.is_empty())
    }

    fn value(&self, text: &str) -> Option<String> {
        let mut chars = text.chars();
        match chars.next()? {
            '\'' => {
                let rest = chars.as_str();
                Some(rest[..rest.find('\'')?].to_owned())
            }
            '"' => {
                let mut raw = String::new();
                let mut depth = 0;
                while let Some(c) = chars.next() {
                    match c {
                        '`' => raw.extend(chars.next()),
                        '(' => {
                            depth += 1;
                            raw.push(c);
                        }
                        ')' => {
                            depth -= 1;
                            raw.push(c);
                        }
                        '"' if depth <= 0 => return Some(self.expand(&raw)),
                        c => raw.push(c),
                    }
                }
                None
            }
            '@' => text
                .strip_prefix("@(")
                .map(|rest| rest.split(')').next().unwrap_or("").to_owned()),
            '$' => {
                let name = text[1..]
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .next()?
                    .to_lowercase();
                self.values.get(&name).cloned()
            }
            // `Join-Path $toolsDir 'x.exe'`, `(Join-Path ...)`.
            _ if text.to_lowercase().contains("join-path") => {
                let quoted = text.split(['\'', '"']).nth(1)?;
                Some(quoted.to_owned())
            }
            _ => None,
        }
    }

    /// `$nom`, `${nom}` va `$($nom)` o'rniga ma'lum qiymatni qo'yadi.
    fn expand(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find('$') {
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let (open, close) = if after.starts_with("($") {
                (2, ")")
            } else if after.starts_with('{') {
                (1, "}")
            } else {
                (0, "")
            };
            let name: String = after[open..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let end = open + name.len();
            match self.values.get(&name.to_lowercase()) {
                Some(value) if after[end..].starts_with(close) => {
                    out.push_str(value);
                    rest = &after[end + close.len()..];
                }
                _ => {
                    out.push('$');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }
}

// --- Javobni o'qish ---------------------------------------------------------

#[derive(Default)]
struct Entry {
    id: String,
    author: String,
    title: String,
    version: String,
    summary: String,
    description: String,
    downloads: String,
    published: String,
    project_url: String,
    license_url: String,
    icon_url: String,
    hash: String,
    algorithm: String,
    dependencies: String,
}

impl Entry {
    /// Tashlab ketilgan paketlar va dastur bo'lmagan kengaytmalar.
    fn hidden(&self) -> bool {
        self.title.to_uppercase().contains("[DEPRECATED]") || self.id.ends_with(".extension")
    }
}

fn parse(xml: &[u8]) -> Result<Vec<Entry>, String> {
    let fail = |e: &dyn std::fmt::Display| {
        trf!(
            "Chocolatey javobini o'qib bo'lmadi: {e}",
            "не удалось прочитать ответ Chocolatey: {e}",
            "could not read the Chocolatey reply: {e}"
        )
    };
    let mut reader = Reader::from_reader(xml);
    let mut entries = Vec::new();
    let mut entry: Option<Entry> = None;
    let mut tag = Vec::new();
    loop {
        match reader.read_event().map_err(|e| fail(&e))? {
            Event::Start(start) => {
                tag = start.name().as_ref().to_vec();
                if tag == b"entry" {
                    entry = Some(Entry::default());
                }
            }
            Event::End(end) => {
                if end.name().as_ref() == b"entry" {
                    entries.extend(entry.take().filter(|e| !e.id.is_empty()));
                }
                tag.clear();
            }
            Event::Text(text) => {
                if let Some(field) = entry.as_mut().and_then(|e| field(e, &tag)) {
                    field.push_str(&text.decode().map_err(|e| fail(&e))?);
                }
            }
            // `&amp;` kabi belgilar alohida hodisa bo'lib keladi.
            Event::GeneralRef(name) => {
                if let Some(field) = entry.as_mut().and_then(|e| field(e, &tag)) {
                    if let Some(c) = name.resolve_char_ref().map_err(|e| fail(&e))? {
                        field.push(c);
                    } else {
                        let name = name.decode().map_err(|e| fail(&e))?;
                        field.push_str(
                            quick_xml::escape::resolve_predefined_entity(&name).unwrap_or_default(),
                        );
                    }
                }
            }
            Event::Eof => return Ok(entries),
            _ => {}
        }
    }
}

fn field<'a>(entry: &'a mut Entry, tag: &[u8]) -> Option<&'a mut String> {
    Some(match tag {
        b"title" => &mut entry.id,
        b"name" => &mut entry.author,
        b"summary" => &mut entry.summary,
        b"d:Title" => &mut entry.title,
        b"d:Version" => &mut entry.version,
        b"d:Description" => &mut entry.description,
        b"d:DownloadCount" => &mut entry.downloads,
        b"d:Published" => &mut entry.published,
        b"d:ProjectUrl" => &mut entry.project_url,
        b"d:LicenseUrl" => &mut entry.license_url,
        b"d:IconUrl" => &mut entry.icon_url,
        b"d:PackageHash" => &mut entry.hash,
        b"d:PackageHashAlgorithm" => &mut entry.algorithm,
        b"d:Dependencies" => &mut entry.dependencies,
        _ => return None,
    })
}

fn package(entry: Entry) -> Package {
    let description = if entry.description.trim().is_empty() {
        entry.summary
    } else {
        plain_text(&entry.description)
    };
    let mut details = Details {
        description,
        version: entry.version.clone(),
        homepage: web_url(&entry.project_url),
        license_url: web_url(&entry.license_url),
        ..Details::default()
    };
    let downloads: Option<u64> = entry.downloads.parse().ok();
    details.fact(
        tr!("Yuklab olingan", "Загрузок", "Downloads"),
        &downloads
            .map(|n| trf!("{} marta", "{}", "{}", grouped(n)))
            .unwrap_or_default(),
    );
    details.fact(
        tr!("Chiqarilgan", "Дата выпуска", "Released"),
        entry.published.get(..10).unwrap_or_default(),
    );
    let title = entry.title.trim();
    let name = if title.is_empty() {
        entry.id.clone()
    } else {
        title.to_owned()
    };
    Package {
        publisher: entry.author,
        version: entry.version,
        icon: super::image_url(&entry.icon_url),
        details: Some(Box::new(details)),
        ..Package::new(Source::Choco, entry.id, name)
    }
}

/// Tavsifdagi Markdown belgilarini olib tashlaydi: rasm butunlay ketadi,
/// havolaning matni qoladi.
fn plain_text(markdown: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in markdown.lines() {
        let line = without_links(line.trim().trim_start_matches('#').trim());
        let line = line.replace("**", "").replace('`', "");
        let line = line
            .strip_prefix("* ")
            .or_else(|| line.strip_prefix("- "))
            .map_or(line.clone(), |item| format!("• {item}"));
        // Ketma-ket bo'sh qatorlar bittaga tushadi.
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_owned()
}

fn without_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let image = rest[..open].ends_with('!');
        let link = rest[open + 1..].find("](").and_then(|middle| {
            let middle = open + 1 + middle;
            let close = rest[middle + 2..].find(')')?;
            Some((&rest[open + 1..middle], middle + 2 + close + 1))
        });
        let Some((label, end)) = link else {
            out.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
            continue;
        };
        out.push_str(&rest[..if image { open - 1 } else { open }]);
        if !image {
            out.push_str(label);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PC: Machine = Machine {
        arch: Arch::X64,
        windows: [10, 0, 26100, 0],
    };

    macro_rules! real {
        ($name:literal, $files:expr) => {
            plan(
                &String::from_utf8_lossy(include_bytes!(concat!(
                    "../../tests/data/ps1/",
                    $name,
                    ".ps1"
                )))
                .trim_start_matches('\u{feff}'),
                &$files.map(str::to_owned),
                $name,
                PC,
            )
        };
    }

    fn remote(resolved: Result<Resolved, String>) -> Plan {
        match resolved.unwrap() {
            Resolved::Remote(plan) => plan,
            Resolved::Inside(plan) => panic!("{plan:?}"),
        }
    }

    #[test]
    fn real_scripts_give_the_address_hash_and_switches() {
        let sharex = remote(real!("sharex", [""; 0]));
        assert!(sharex.url.ends_with("-setup-x64.exe"), "{}", sharex.url);
        assert!(matches!(&sharex.hash, Hash::Sha256(h) if h.starts_with("0ac699fd")));
        assert_eq!(
            sharex.action,
            Action::Run {
                arguments: "/sp /silent /norestart".into()
            }
        );

        let codecs = remote(real!("k-litecodecpackfull", [""; 0]));
        assert!(codecs.url.ends_with("_Full.exe"));
        assert_eq!(
            codecs.action,
            Action::Run {
                arguments: "/VERYSILENT /NORESTART".into()
            }
        );

        let chrome = remote(real!("googlechrome", [""; 0]));
        assert!(chrome.url.ends_with("enterprise64.msi"));
        assert_eq!(
            chrome.action,
            Action::Msi {
                arguments: "/quiet /norestart".into()
            }
        );
        assert!(chrome.elevate);

        let office = remote(real!("libreoffice-fresh", [""; 0]));
        assert_eq!(
            office.action,
            Action::Msi {
                arguments: "/qn /passive /norestart".into()
            }
        );
        assert_eq!(office.success, [0, 3010]);

        let zoom = remote(real!("zoom", [""; 0]));
        assert_eq!(
            zoom.action,
            Action::Msi {
                arguments: "/quiet /qn /norestart".into()
            }
        );
    }

    #[test]
    fn an_installer_inside_the_package_is_found() {
        for (resolved, expected) in [
            (
                real!(
                    "notepadplusplus.install",
                    [
                        "tools/npp.8.9.9.1.Installer.exe",
                        "tools/npp.8.9.9.1.Installer.x64.exe"
                    ]
                ),
                "tools/npp.8.9.9.1.Installer.x64.exe",
            ),
            (
                real!("7zip.install", ["tools/7zip_x32.exe", "tools/7zip_x64.exe"]),
                "tools/7zip_x64.exe",
            ),
        ] {
            let Ok(Resolved::Inside(plan)) = resolved else {
                panic!("{resolved:?}")
            };
            assert_eq!(
                plan.action,
                Action::Archive {
                    format: Format::Zip,
                    file: expected.to_owned(),
                    action: Box::new(Action::Run {
                        arguments: "/S".into()
                    }),
                }
            );
        }
    }

    #[test]
    fn a_script_that_builds_its_switches_is_refused() {
        assert_eq!(real!("anydesk.install", [""; 0]).unwrap_err(), special());
    }

    #[test]
    fn a_real_answer_is_read() {
        let entries = parse(include_bytes!("../../tests/data/choco-vlc.xml")).unwrap();
        assert_eq!(entries[0].dependencies, "vlc.install:[3.0.24]:");
        assert_eq!(base64_hex(&entries[0].hash).unwrap().len(), 128);
        let vlc = package(entries.into_iter().next().unwrap());
        assert_eq!(
            (vlc.key.id.as_str(), vlc.name.as_str()),
            ("vlc", "VLC media player")
        );
        assert!(vlc.icon.is_some());
        assert!(
            vlc.details
                .unwrap()
                .description
                .contains("• Plays Files, Discs")
        );
    }

    #[test]
    fn markdown_becomes_plain_text() {
        assert_eq!(
            plain_text("## Bosh\n\n\n\nBu [sayt](http://a.b) **zo'r**"),
            "Bosh\n\nBu sayt zo'r"
        );
        assert_eq!(
            without_links("![rasm](http://a) [ochiq qavs"),
            "[ochiq qavs"
        );
    }
}
