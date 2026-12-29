//! Ikonka va skrinshotlar: UniGetUI jamoasining ochiq bazasi.

use std::{collections::HashMap, path::Path};

use serde::Deserialize;

use super::{http, rank::compact};

const URL: &str = "https://raw.githubusercontent.com/marticliment/UniGetUI/main/WebBasedData/screenshot-database-v2.json";

#[derive(Deserialize, Default)]
struct Entry {
    #[serde(default)]
    icon: String,
    #[serde(default)]
    images: Vec<String>,
}

#[derive(Deserialize)]
struct Database {
    icons_and_screenshots: HashMap<String, Entry>,
}

#[derive(Default)]
pub struct Icons(HashMap<String, Entry>);

impl Icons {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let bytes = http::cached(dir, "icons.json", URL)?;
        let database: Database = serde_json::from_slice(&bytes).map_err(|e| {
            trf!(
                "ikonkalar bazasini o'qib bo'lmadi: {e}",
                "не удалось прочитать базу значков: {e}",
                "could not read the icon database: {e}"
            )
        })?;
        Ok(Self(database.icons_and_screenshots))
    }

    fn find(&self, id: &str, name: &str) -> Option<&Entry> {
        let short = id.split_once('.').map_or(id, |(_, rest)| rest);
        [
            format!("Winget.{id}"),
            short.to_lowercase().replace(['.', '_', ' '], "-"),
            compact(name),
        ]
        .iter()
        .filter_map(|key| self.0.get(key))
        .find(|entry| !entry.icon.is_empty())
    }

    pub fn icon(&self, id: &str, name: &str) -> Option<String> {
        super::image_url(&self.find(id, name)?.icon)
    }

    pub fn screenshots(&self, id: &str, name: &str) -> Vec<String> {
        self.find(id, name)
            .map(|entry| {
                entry
                    .images
                    .iter()
                    .filter_map(|url| super::image_url(url))
                    .collect()
            })
            .unwrap_or_default()
    }
}
