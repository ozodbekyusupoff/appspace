//! Til almashtirish. Til butun jarayon uchun bitta, shuning uchun bu test
//! boshqalaridan alohida faylda.

use std::{path::Path, sync::Arc, sync::atomic::AtomicBool};

use nsh_app_appspace::{
    backend::{Backend, Installed, set_backend},
    catalog::{Details, Key, Package, Query, Source},
    i18n,
    install::{Outcome, Stage},
};
use nsh_engine::{EngineConfig, Points, Size};
use nsh_testing::Headless;

struct Empty;

impl Backend for Empty {
    fn prepare(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }
    fn picks(&self) -> Vec<Package> {
        let tagline = match i18n::current() {
            i18n::Lang::Uz => "Arxivlash",
            i18n::Lang::Ru => "Архиватор",
            i18n::Lang::En => "File archiver",
        };
        vec![Package {
            key: Key {
                source: Source::Winget,
                id: "7zip.7zip".to_owned(),
            },
            name: "7-Zip".to_owned(),
            publisher: String::new(),
            tagline: tagline.to_owned(),
            moniker: String::new(),
            version: String::new(),
            hash: String::new(),
            icon: None,
            details: None,
        }]
    }
    fn search(&self, _: Source, _: &Query) -> Result<Vec<Package>, String> {
        Ok(Vec::new())
    }
    fn details(&self, _: &Package) -> Result<Details, String> {
        Ok(Details::default())
    }
    fn installed(&self) -> Installed {
        Installed::default()
    }
    fn install(&self, _: &Package, _: &dyn Fn(Stage), _: &AtomicBool) -> Outcome {
        Err(String::new())
    }
    fn uninstall(&self, _: &Package) -> Outcome {
        Err(String::new())
    }
    fn open(&self, _: &str) {}
}

#[test]
fn the_whole_window_changes_language() {
    set_backend(Arc::new(Empty));
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1180.0), Points(780.0)),
        ..EngineConfig::new(nsh_app_appspace::root())
    })
    .unwrap();
    // Boshlang'ich til.
    app.wait_for("Utilities").unwrap();
    app.wait_for("File archiver").unwrap();
    app.press("role:tab[Русский]").unwrap();
    app.wait_for("Утилиты").unwrap();
    app.wait_for("Архиватор").unwrap();
    assert!(app.shows("Обзор") && !app.shows("Utilities"));
    app.press("role:tab[English]").unwrap();
    app.wait_for("Utilities").unwrap();
    app.press("role:tab[O'zbek]").unwrap();
    app.wait_for("Vositalar").unwrap();
}
