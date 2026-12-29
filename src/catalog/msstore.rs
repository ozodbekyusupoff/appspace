//! Microsoft Store manbasi. Store ilovasi kerak emas: qidiruv ochiq
//! xizmatdan, o'rnatish esa Microsoft'ning rasmiy veb-o'rnatuvchisi bilan
//! (`get.microsoft.com`), jim rejimda.

use serde::Deserialize;

use super::{Details, Package, Query, Source, http, manifest::Installer, web_url};
use crate::install::plan::{self, Action, Hash, Machine, Plan};

const API: &str = "https://storeedgefd.dsx.mp.microsoft.com/v9.0";
const CATALOG: &str = "https://displaycatalog.mp.microsoft.com/v7.0/products";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Found {
    package_identifier: String,
    package_name: String,
    publisher: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Search {
    #[serde(default)]
    data: Vec<Found>,
}

pub fn search(query: &Query) -> Result<Vec<Package>, String> {
    let body = serde_json::json!({
        "MaximumResults": 25,
        "FetchAllManifests": false,
        "Query": { "KeyWord": query.text(), "MatchType": "Substring" },
    });
    let answer = http::post_json(&format!("{API}/manifestSearch"), &body.to_string())?;
    // Hech narsa topilmasa, xizmat bo'sh javob (204) qaytaradi.
    if answer.is_empty() {
        return Ok(Vec::new());
    }
    let mut packages = parse_search(&answer)?;
    // Ikonkalar alohida xizmatda; kelmasa ham natija ko'rinadi.
    let ids: Vec<&str> = packages.iter().map(|p| p.key.id.as_str()).collect();
    match products(&ids.join(",")) {
        Ok(products) => {
            for product in products {
                if let Some(package) = packages.iter_mut().find(|p| p.key.id == product.product_id)
                {
                    package.icon = product.icon();
                }
            }
        }
        Err(error) => log::warn!("Store ikonkalari: {error}"),
    }
    Ok(packages)
}

fn parse_search(json: &[u8]) -> Result<Vec<Package>, String> {
    let found: Search = serde_json::from_slice(json).map_err(unreadable)?;
    Ok(found
        .data
        .into_iter()
        .map(|item| Package {
            publisher: item.publisher.unwrap_or_default(),
            ..Package::new(Source::Store, item.package_identifier, item.package_name)
        })
        .collect())
}

fn unreadable(error: serde_json::Error) -> String {
    trf!(
        "Microsoft Store javobini o'qib bo'lmadi: {error}",
        "не удалось прочитать ответ Microsoft Store: {error}",
        "could not read the Microsoft Store reply: {error}"
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Products {
    products: Vec<Product>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Product {
    product_id: String,
    localized_properties: Vec<Localized>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Localized {
    publisher_name: Option<String>,
    publisher_website_uri: Option<String>,
    product_description: Option<String>,
    #[serde(default)]
    images: Vec<Picture>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Picture {
    image_purpose: String,
    uri: String,
    width: u32,
    height: u32,
}

impl Picture {
    fn url(&self) -> Option<String> {
        let uri = &self.uri;
        web_url(&if uri.starts_with("//") {
            format!("https:{uri}")
        } else {
            uri.clone()
        })
    }
}

impl Product {
    fn icon(&self) -> Option<String> {
        let images = &self.localized_properties.first()?.images;
        images
            .iter()
            .filter(|i| i.width == i.height && matches!(i.image_purpose.as_str(), "Logo" | "Tile"))
            .min_by_key(|i| i.width.abs_diff(150))?
            .url()
    }
}

fn products(ids: &str) -> Result<Vec<Product>, String> {
    // Tavsif shu tilda bo'lmasa, inglizchasi keladi.
    let languages = tr!("uz-latn-uz,en-us", "ru-ru,en-us", "en-us");
    let url = format!("{CATALOG}?bigIds={ids}&market=US&languages={languages}");
    let answer: Products = serde_json::from_slice(&http::get(&url)?).map_err(unreadable)?;
    Ok(answer.products)
}

pub fn details(package: &Package) -> Result<Details, String> {
    let product = products(&http::encode(&package.key.id))?.into_iter().next();
    let text = product
        .and_then(|p| p.localized_properties.into_iter().next())
        .ok_or(tr!(
            "Microsoft Store bu dastur haqida ma'lumot bermadi",
            "Microsoft Store не дал сведений об этой программе",
            "Microsoft Store gave no details for this app"
        ))?;
    let mut details = Details {
        description: text
            .product_description
            .unwrap_or_default()
            .replace("\r\n", "\n"),
        screenshots: text
            .images
            .iter()
            .filter(|i| i.image_purpose == "Screenshot")
            .filter_map(Picture::url)
            .collect(),
        homepage: text.publisher_website_uri.as_deref().and_then(web_url),
        license_url: Some("https://www.microsoft.com/servicesagreement".to_owned()),
        ..Details::default()
    };
    details.fact(
        tr!("Nashriyot", "Издатель", "Publisher"),
        text.publisher_name.as_deref().unwrap_or_default(),
    );
    Ok(details)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Data {
    versions: Vec<Version>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Version {
    #[serde(default)]
    installers: Vec<Installer>,
}

pub fn plan(id: &str, machine: Machine, folder: &str) -> Result<Plan, String> {
    let id = http::encode(id);
    parse_plan(
        &id,
        &http::get(&format!("{API}/packageManifests/{id}"))?,
        machine,
        folder,
    )
}

fn parse_plan(id: &str, json: &[u8], machine: Machine, folder: &str) -> Result<Plan, String> {
    let answer: Answer = serde_json::from_slice(json).map_err(unreadable)?;
    let installers = answer
        .data
        .versions
        .into_iter()
        .next()
        .map(|v| v.installers)
        .unwrap_or_default();
    let packaged = installers
        .iter()
        .any(|i| i.installer_type.as_deref() == Some("msstore"));
    if packaged {
        // Fayl Microsoft'ning o'z saytidan HTTPS bilan keladi.
        return Ok(Plan::simple(
            format!("https://get.microsoft.com/installer/download/{id}"),
            Hash::None,
            Action::Run {
                arguments: "--silent".to_owned(),
            },
        ));
    }
    plan::choose(&installers, machine, folder)
}

/// Dasturning paket oilalari: o'chirish uchun.
pub fn families(id: &str) -> Result<Vec<String>, String> {
    let bytes = http::get(&format!("{API}/packageManifests/{}", http::encode(id)))?;
    let answer: Answer = serde_json::from_slice(&bytes).map_err(unreadable)?;
    let mut families: Vec<String> = answer
        .data
        .versions
        .into_iter()
        .flat_map(|version| version.installers)
        .filter_map(|installer| installer.package_family_name)
        .map(|family| family.0)
        .filter(|family| !family.is_empty())
        .collect();
    families.sort();
    families.dedup();
    Ok(families)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::plan::Arch;

    const PC: Machine = Machine {
        arch: Arch::X64,
        windows: [10, 0, 26100, 0],
    };

    #[test]
    fn reads_real_answers() {
        let found = parse_search(include_bytes!("../../tests/data/store-search.json")).unwrap();
        assert_eq!(
            (found[0].name.as_str(), found[0].key.id.as_str()),
            ("WhatsApp", "9NKSQGP7F2NH")
        );
        let json = include_bytes!("../../tests/data/store-whatsapp.json");
        let plan = parse_plan("9NKSQGP7F2NH", json, PC, "").unwrap();
        assert_eq!(
            plan.url,
            "https://get.microsoft.com/installer/download/9NKSQGP7F2NH"
        );
        assert_eq!(
            plan.action,
            Action::Run {
                arguments: "--silent".into()
            }
        );
    }

    #[test]
    fn a_desktop_program_of_the_store_comes_from_its_publisher() {
        let json = include_bytes!("../../tests/data/store-vlc.json");
        let plan = parse_plan("XPDM1ZW6815MQM", json, PC, "").unwrap();
        assert!(
            plan.url.starts_with("https://download.videolan.org/"),
            "{}",
            plan.url
        );
        assert!(matches!(plan.hash, Hash::Sha256(_)));
        assert_eq!(
            plan.action,
            Action::Run {
                arguments: "/S".into()
            }
        );
    }
}
