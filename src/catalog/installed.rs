//! Kompyuterda allaqachon o'rnatilgan dasturlar.

use std::collections::HashSet;

use super::{Key, Source, winget::Index};

/// Kompyuterdan topilgan dasturlar.
#[derive(Default)]
pub struct Scan {
    pub keys: HashSet<Key>,
    /// Har bir dastur uchun bitta winget ID'si, takrorsiz.
    pub winget: Vec<String>,
}

pub fn scan(index: Option<&Index>) -> Scan {
    let found = system::read();
    let mut scan = Scan::default();
    if let Some(index) = index {
        for ids in index.installed_ids(&found.product_codes, &found.families) {
            // Asosiy nashrning ID'si eng qisqa: `Google.Chrome`.
            if let Some(main) = ids.iter().min_by_key(|id| id.len())
                && !scan.winget.contains(main)
            {
                scan.winget.push(main.clone());
            }
            scan.keys.extend(ids.into_iter().map(|id| Key {
                source: Source::Winget,
                id,
            }));
        }
    }
    // Ilovaning o'zi joylagan portativ dasturlar: qaysi manbadanligi
    // yozilmagan, ID'lar esa manbalar orasida takrorlanmaydi.
    for id in found.portable {
        scan.keys.extend(Source::ALL.map(|source| Key {
            source,
            id: id.clone(),
        }));
        scan.winget.push(id);
    }
    scan
}

#[derive(Default)]
struct Found {
    /// `Uninstall` bo'limidagi kalitlar: winget'ning mahsulot kodlari.
    product_codes: Vec<String>,
    /// Store ilovalarining paket oilalari (`Nom_nashriyotxeshi`).
    families: Vec<String>,
    portable: Vec<String>,
}

/// `Nom_1.2.3.0_x64__8wekyb3d8bbwe` -> `Nom_8wekyb3d8bbwe`.
#[cfg_attr(not(windows), allow(dead_code))]
fn family(full_name: &str) -> Option<String> {
    let (name, _) = full_name.split_once('_')?;
    let (_, publisher) = full_name.rsplit_once('_')?;
    Some(format!("{name}_{publisher}"))
}

#[cfg(windows)]
mod system {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

    use super::{Found, family};

    pub(super) fn read() -> Found {
        const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
        const UNINSTALL_32: &str =
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
        const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        let keys = |root: &windows_registry::Key, path: &str| -> Vec<String> {
            root.open(path)
                .and_then(|key| Ok(key.keys()?.collect()))
                .unwrap_or_default()
        };
        let mut product_codes = keys(LOCAL_MACHINE, UNINSTALL);
        product_codes.extend(keys(LOCAL_MACHINE, UNINSTALL_32));
        product_codes.extend(keys(CURRENT_USER, UNINSTALL));
        let families = keys(CURRENT_USER, PACKAGES)
            .iter()
            .filter_map(|name| family(name))
            .collect();
        let portable = product_codes
            .iter()
            .filter_map(|key| key.strip_suffix(crate::install::PORTABLE_SUFFIX))
            .map(str::to_owned)
            .collect();
        Found {
            product_codes,
            families,
            portable,
        }
    }
}

#[cfg(not(windows))]
mod system {
    pub(super) fn read() -> super::Found {
        super::Found::default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_full_package_name_gives_its_family() {
        assert_eq!(
            super::family("5319275A.WhatsAppDesktop_2.1.0.0_x64__cv1g1gvanyjgm").as_deref(),
            Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm")
        );
        assert_eq!(super::family("nomalum"), None);
    }
}
