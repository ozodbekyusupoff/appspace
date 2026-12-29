//! winget manbasi: Microsoft'ning ochiq indeksi (SQLite, `.msix` ichida) va
//! har bir dasturning manifesti. Qidiruv kompyuterning o'zida bajariladi.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{
    Details, Package, Query, Source, http,
    manifest::{Manifest, Text},
    web_url,
};
use crate::install::plan::{Machine, Plan, choose};

const CACHE: &str = "https://cdn.winget.microsoft.com/cache";
/// Indeks shu vaqtdan eski bo'lsa, yangisi yuklab olinadi.
const MAX_AGE: Duration = Duration::from_secs(6 * 60 * 60);
const LIMIT: usize = 60;

struct Entry {
    id: String,
    name: String,
    moniker: String,
    version: String,
    hash: String,
    /// Teglar va buyruqlar, kichik harfda.
    extra: String,
}

/// Xotiraga o'qilgan indeks.
pub struct Index {
    entries: Vec<Entry>,
    database: PathBuf,
}

impl Index {
    /// Indeksni `dir` papkasidan ochadi, eskirgan bo'lsa yangilaydi.
    /// Internet bo'lmasa, oldin yuklangani ishlatiladi.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let database = dir.join("winget-index.db");
        let fresh = fs::metadata(&database)
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| SystemTime::now().duration_since(at).unwrap_or_default() < MAX_AGE);
        if !fresh && let Err(error) = download(dir, &database) {
            if !database.exists() {
                return Err(error);
            }
            log::warn!("winget indeksi yangilanmadi, eskisi ishlatiladi: {error}");
        }
        Self::read(&database).inspect_err(|_| {
            // Buzilgan fayl keyingi safar qayta yuklansin.
            let _ = fs::remove_file(&database);
        })
    }

    fn read(database: &Path) -> Result<Self, String> {
        let load = || -> rusqlite::Result<Vec<Entry>> {
            let db = connect(database)?;
            // Jadvallar bir martadan o'qiladi: bog'lovchi jadvalda dastur
            // bo'yicha indeks yo'q, har biriga alohida so'rov juda sekin.
            let mut extras: HashMap<i64, String> = HashMap::new();
            for sql in [
                "SELECT m.package, t.tag FROM tags2_map m JOIN tags2 t ON t.rowid = m.tag",
                "SELECT m.package, c.command FROM commands2_map m
                 JOIN commands2 c ON c.rowid = m.command",
            ] {
                let mut query = db.prepare(sql)?;
                let mut rows = query.query([])?;
                while let Some(row) = rows.next()? {
                    let extra = extras.entry(row.get(0)?).or_default();
                    extra.push_str(&row.get::<_, String>(1)?.to_lowercase());
                    extra.push(' ');
                }
            }
            let mut query = db.prepare(
                "SELECT rowid, id, name, coalesce(moniker, ''), latest_version, hash
                 FROM packages",
            )?;
            query
                .query_map([], |row| {
                    Ok(Entry {
                        extra: extras.remove(&row.get(0)?).unwrap_or_default(),
                        id: row.get(1)?,
                        name: row.get(2)?,
                        moniker: row.get(3)?,
                        version: row.get(4)?,
                        hash: hex(&row.get::<_, Option<Vec<u8>>>(5)?.unwrap_or_default()),
                    })
                })?
                .collect()
        };
        let entries = load().map_err(|e| {
            trf!(
                "winget indeksini o'qib bo'lmadi: {e}",
                "не удалось прочитать индекс winget: {e}",
                "could not read the winget index: {e}"
            )
        })?;
        Ok(Self {
            entries,
            database: database.to_owned(),
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn search(&self, query: &Query) -> Vec<Package> {
        let mut hits: Vec<(i32, &Entry)> = self
            .entries
            .iter()
            .map(|e| (query.score(&e.name, &e.id, &e.moniker, &e.extra), e))
            .filter(|(score, _)| *score > 0)
            .collect();
        // Nomi mos dastur topilmasa, xato yozilgan deb qaraladi.
        if !hits.iter().any(|(score, _)| *score > 300) {
            let typos: Vec<_> = self
                .entries
                .iter()
                .map(|e| (query.fuzzy_score(&e.name, &e.moniker), e))
                .filter(|(score, _)| *score > 0)
                .collect();
            let found: HashSet<&str> = typos.iter().map(|(_, e)| e.id.as_str()).collect();
            hits.retain(|(_, e)| !found.contains(e.id.as_str()));
            hits.extend(typos);
        }
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        hits.into_iter()
            .take(LIMIT)
            .map(|(_, e)| package(e))
            .collect()
    }

    /// Berilgan ID'lar, shu tartibda. Indeksda yo'g'i tushib qoladi.
    pub fn by_ids(&self, ids: &[&str]) -> Vec<Package> {
        ids.iter()
            .filter_map(|id| self.entries.iter().find(|e| e.id == *id))
            .map(package)
            .collect()
    }

    /// Dasturning Windows ro'yxatidagi mumkin bo'lgan kalitlari va paket
    /// oilalari.
    pub fn identities(&self, id: &str) -> (Vec<String>, Vec<String>) {
        let read = |table: &str, column: &str| -> rusqlite::Result<Vec<String>> {
            connect(&self.database)?
                .prepare(&format!(
                    "SELECT m.{column} FROM {table} m JOIN packages p ON p.rowid = m.package
                     WHERE p.id = ?1"
                ))?
                .query_map([id], |row| row.get(0))?
                .collect()
        };
        let list = |table, column| {
            read(table, column).unwrap_or_else(|error| {
                log::warn!("{id}: {error}");
                Vec::new()
            })
        };
        (list("productcodes2", "productcode"), list("pfns2", "pfn"))
    }

    /// O'rnatilgan dasturlarning mahsulot kodlari va paket oilalaridan
    /// winget ID'larini topadi.
    /// Har bir kodga bitta ro'yxat: unga bir nechta nashr mos kelishi mumkin.
    pub fn installed_ids(&self, codes: &[String], families: &[String]) -> Vec<Vec<String>> {
        let find = || -> rusqlite::Result<Vec<Vec<String>>> {
            let db = connect(&self.database)?;
            let mut ids = Vec::new();
            for (table, column, values) in [
                ("productcodes2", "productcode", codes),
                ("pfns2", "pfn", families),
            ] {
                let mut query = db.prepare(&format!(
                    "SELECT p.id FROM {table} m JOIN packages p ON p.rowid = m.package
                     WHERE m.{column} = ?1"
                ))?;
                for value in values {
                    let found: Vec<String> = query
                        .query_map([value.to_lowercase()], |row| row.get(0))?
                        .collect::<Result<_, _>>()?;
                    if !found.is_empty() {
                        ids.push(found);
                    }
                }
            }
            Ok(ids)
        };
        find().unwrap_or_else(|error| {
            log::warn!("o'rnatilganlarni indeksdan topib bo'lmadi: {error}");
            Vec::new()
        })
    }
}

fn package(entry: &Entry) -> Package {
    Package {
        publisher: entry.id.split('.').next().unwrap_or_default().to_owned(),
        moniker: entry.moniker.clone(),
        version: entry.version.clone(),
        hash: entry.hash.clone(),
        ..Package::new(Source::Winget, &entry.id, &entry.name)
    }
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn download(dir: &Path, database: &Path) -> Result<(), String> {
    let msix = http::get(&format!("{CACHE}/source2.msix"))?;
    let fail = |e: &dyn std::fmt::Display| {
        trf!(
            "winget indeksini saqlab bo'lmadi: {e}",
            "не удалось сохранить индекс winget: {e}",
            "could not save the winget index: {e}"
        )
    };
    let mut archive = zip::ZipArchive::new(Cursor::new(msix)).map_err(|e| fail(&e))?;
    let mut file = archive.by_name("Public/index.db").map_err(|e| fail(&e))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| fail(&e))?;
    fs::create_dir_all(dir).map_err(|e| fail(&e))?;
    // Avval yoniga yoziladi: uzilib qolsa, eski indeks butun qoladi.
    let part = database.with_extension("part");
    fs::write(&part, bytes).map_err(|e| fail(&e))?;
    fs::rename(&part, database).map_err(|e| fail(&e))
}

// --- Manifest ---------------------------------------------------------------

#[derive(Deserialize)]
struct Versions {
    #[serde(rename = "vD")]
    versions: Vec<Version>,
}

#[derive(Deserialize)]
struct Version {
    v: Text,
    #[serde(rename = "rP")]
    path: String,
    #[serde(rename = "s256H")]
    sha256: String,
}

/// Dasturning oxirgi manifestini yuklaydi.
fn manifest(package: &Package) -> Result<Manifest, String> {
    let hash = package.hash.get(..8).ok_or(tr!(
        "indeksda manifest manzili yo'q",
        "в индексе нет адреса манифеста",
        "the index has no manifest address"
    ))?;
    let id = http::encode(&package.key.id);
    let packed = http::get(&format!("{CACHE}/packages/{id}/{hash}/versionData.mszyml"))?;
    let list = parse_versions(&packed)?;
    let version = list
        .versions
        .iter()
        .find(|v| v.v.0 == package.version)
        .or_else(|| list.versions.first())
        .ok_or(tr!(
            "manifestda versiya yo'q",
            "в манифесте нет версии",
            "the manifest has no version"
        ))?;
    let bytes = http::get(&format!("{CACHE}/{}", version.path))?;
    if !hex(&Sha256::digest(&bytes)).eq_ignore_ascii_case(&version.sha256) {
        return Err(tr!(
            "manifest xeshi mos kelmadi",
            "хеш манифеста не совпал",
            "the manifest hash does not match"
        )
        .to_owned());
    }
    super::manifest::parse(&bytes)
}

fn parse_versions(packed: &[u8]) -> Result<Versions, String> {
    serde_yaml_ng::from_slice(&unpack_mszip(packed)?).map_err(|e| {
        trf!(
            "manifestni o'qib bo'lmadi: {e}",
            "не удалось прочитать манифест: {e}",
            "could not read the manifest: {e}"
        )
    })
}

/// Shu kompyuterga mos o'rnatish rejasi.
pub fn plan(package: &Package, machine: Machine, folder: &str) -> Result<Plan, String> {
    choose(&manifest(package)?.installers, machine, folder)
}

pub fn details(package: &Package, machine: Machine) -> Result<Details, String> {
    let manifest = manifest(package)?;
    let mut details = describe(&manifest, machine);
    details.version.clone_from(&package.version);
    details.size = choose(&manifest.installers, machine, "")
        .ok()
        .and_then(|p| http::size(&p.url));
    Ok(details)
}

fn describe(m: &Manifest, machine: Machine) -> Details {
    let description = if m.description.is_empty() {
        &m.short_description
    } else {
        &m.description
    };
    let mut details = Details {
        description: description.trim().to_owned(),
        license: m.license.trim().to_owned(),
        homepage: web_url(&m.package_url).or_else(|| web_url(&m.publisher_url)),
        license_url: web_url(&m.license_url),
        ..Details::default()
    };
    details.fact(tr!("Nashriyot", "Издатель", "Publisher"), &m.publisher);
    details.fact(
        tr!("Chiqarilgan", "Дата выпуска", "Released"),
        &m.release_date,
    );
    if let Ok(plan) = choose(&m.installers, machine, "") {
        details.fact(
            tr!("Yuklanadigan sayt", "Сайт загрузки", "Download site"),
            super::host(&plan.url),
        );
        details.fact(
            tr!("Tekshiruv", "Проверка", "Verification"),
            tr!("SHA-256 bilan", "По SHA-256", "By SHA-256"),
        );
    }
    details
}

/// Windows'ning MSZIP qisishini ochadi: `CK` bilan boshlanuvchi deflate
/// bo'laklari, har biri oldingisining matniga murojaat qilishi mumkin.
fn unpack_mszip(data: &[u8]) -> Result<Vec<u8>, String> {
    use miniz_oxide::inflate::{
        TINFLStatus,
        core::{
            DecompressorOxide, decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
        },
    };
    const HEADER: [u8; 4] = [0x0a, 0x51, 0xe5, 0xc0];
    const BLOCK: usize = 32 * 1024;
    const MAX: usize = 16 * 1024 * 1024;
    let bad = || {
        tr!(
            "siqilgan manifest buzilgan",
            "сжатый манифест повреждён",
            "the packed manifest is damaged"
        )
        .to_owned()
    };

    let size = data
        .get(8..16)
        .filter(|_| data.starts_with(&HEADER))
        .ok_or_else(bad)?;
    let size = usize::try_from(u64::from_le_bytes(size.try_into().map_err(|_| bad())?))
        .ok()
        .filter(|size| *size <= MAX)
        .ok_or_else(bad)?;
    let mut rest = data.get(24..).ok_or_else(bad)?;
    let mut out = vec![0; size];
    let mut done = 0;
    while done < size {
        // Bo'lak: 4 bayt uzunlik, keyin `CK` va deflate.
        let length = rest.get(..4).ok_or_else(bad)?;
        let length = u32::from_le_bytes(length.try_into().map_err(|_| bad())?) as usize;
        let block = rest
            .get(4..)
            .and_then(|r| r.get(..length))
            .ok_or_else(bad)?;
        let block = block.strip_prefix(b"CK").ok_or_else(bad)?;
        let end = (done + BLOCK).min(size);
        let (status, _, written) = decompress(
            &mut DecompressorOxide::new(),
            block,
            &mut out[..end],
            done,
            TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
        );
        if status != TINFLStatus::Done || written == 0 {
            return Err(bad());
        }
        done += written;
        rest = &rest[4 + length..];
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_a_real_version_list() {
        let packed = include_bytes!("../../tests/data/vlc-versionData.mszyml");
        let list = parse_versions(packed).unwrap();
        assert_eq!(&*list.versions[0].v, "3.0.24");
        assert_eq!(
            list.versions[0].path,
            "manifests/v/VideoLAN/VLC/3.0.24/16cd"
        );
    }

    #[test]
    fn a_damaged_file_is_an_error_not_a_panic() {
        let packed = include_bytes!("../../tests/data/vlc-versionData.mszyml");
        for cut in [0, 10, 27, 40, packed.len() - 9] {
            assert!(unpack_mszip(&packed[..cut]).is_err());
        }
    }

    #[test]
    fn reads_a_real_manifest() {
        let manifest =
            crate::catalog::manifest::parse(include_bytes!("../../tests/data/vlc.yaml")).unwrap();
        let machine = Machine {
            arch: crate::install::plan::Arch::X64,
            windows: [10, 0, 26100, 0],
        };
        let details = describe(&manifest, machine);
        assert!(details.description.starts_with("VLC is a free"));
        assert!(
            details
                .facts
                .contains(&("Yuklanadigan sayt", "download.videolan.org".to_owned()))
        );
        assert!(details.homepage.is_some());
    }
}
