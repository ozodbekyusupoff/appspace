//! Foydalanuvchi yo'li: qidirish, ochish, o'rnatish. Manbalar soxta,
//! interfeys va holat haqiqiy.

use std::{
    collections::HashSet,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use nsh_app_appspace::{
    backend::{Backend, Installed, set_backend},
    catalog::{Details, Key, Package, Query, Source},
    i18n,
    install::{Done, Outcome, Stage, StartApp, plan::STOPPED},
};
use nsh_engine::{EngineConfig, Points, Size};
use nsh_testing::{DialogAnswer, Headless};

struct Fake;

fn package(source: Source, id: &str, name: &str) -> Package {
    Package {
        key: Key {
            source,
            id: id.to_owned(),
        },
        name: name.to_owned(),
        publisher: "Acme".to_owned(),
        tagline: String::new(),
        moniker: String::new(),
        version: "1.0".to_owned(),
        hash: String::new(),
        icon: None,
        details: None,
    }
}

impl Backend for Fake {
    fn prepare(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }

    fn picks(&self) -> Vec<Package> {
        vec![
            package(Source::Winget, "Google.Chrome", "Chrome"),
            package(Source::Winget, "7zip.7zip", "7-Zip"),
        ]
    }

    fn search(&self, source: Source, query: &Query) -> Result<Vec<Package>, String> {
        match (source, query.text()) {
            (Source::Winget, "vlc") => Ok(vec![
                package(Source::Winget, "Acme.VlcSkins", "VLC Skins"),
                package(Source::Winget, "VideoLAN.VLC", "VLC"),
            ]),
            (Source::Choco, "vlc") => Ok(vec![package(Source::Choco, "vlc", "VLC")]),
            (Source::GitHub, "vlc") => Err("so'rovlar soni oshib ketdi".to_owned()),
            (Source::Winget, "buzuq") => Ok(vec![package(Source::Winget, "Acme.Broken", "Buzuq")]),
            (Source::Winget, "sekin") => Ok(vec![package(Source::Winget, "Acme.Slow", "Sekin")]),
            _ => Ok(Vec::new()),
        }
    }

    fn details(&self, package: &Package) -> Result<Details, String> {
        Ok(Details {
            description: format!("Tavsif: {}", package.name),
            size: Some(1_677_721),
            ..Details::default()
        })
    }

    fn installed(&self) -> Installed {
        Installed {
            keys: HashSet::from([Key {
                source: Source::Winget,
                id: "7zip.7zip".to_owned(),
            }]),
            apps: vec![
                StartApp {
                    name: "7-Zip File Manager".to_owned(),
                    id: "7z".to_owned(),
                },
                StartApp {
                    name: "VLC media player".to_owned(),
                    id: "vlc".to_owned(),
                },
            ],
            packages: vec![package(Source::Winget, "Acme.Extra", "Qo'shimcha")],
        }
    }

    fn install(&self, package: &Package, stage: &dyn Fn(Stage), cancel: &AtomicBool) -> Outcome {
        stage(Stage::Downloading {
            done: 1_048_576,
            total: Some(4_194_304),
        });
        let wait = if package.key.id == "Acme.Slow" {
            200
        } else {
            2
        };
        for _ in 0..wait {
            std::thread::sleep(Duration::from_millis(100));
            if cancel.load(Ordering::Relaxed) {
                return Err(STOPPED.to_owned());
            }
        }
        if package.key.id == "Acme.Broken" {
            return Err("diskda joy yetarli emas".to_owned());
        }
        stage(Stage::Installing);
        std::thread::sleep(Duration::from_millis(200));
        Ok(Done::Installed)
    }

    fn uninstall(&self, package: &Package) -> Outcome {
        std::thread::sleep(Duration::from_millis(200));
        if package.key.id == "7zip.7zip" {
            return Err("dasturni yoping".to_owned());
        }
        Ok(Done::Installed)
    }

    fn open(&self, _: &str) {}
}

fn start() -> Headless {
    set_backend(Arc::new(Fake));
    i18n::set(i18n::Lang::Uz);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1180.0), Points(780.0)),
        ..EngineConfig::new(nsh_app_appspace::root())
    })
    .unwrap();
    app.wait_for("Eng mashhurlari").unwrap();
    app
}

fn search(app: &mut Headless, text: &str) {
    app.type_text("text:Qidirish", text).unwrap();
}

#[test]
fn finds_opens_and_installs_a_program() {
    let mut app = start();
    search(&mut app, "vlc");
    // Bir dastur ikki manbada: "Hammasi"da bir marta.
    app.wait_for("2 ta dastur topildi").unwrap();
    // Bitta manba ishlamasa ham qolganlari ko'rinadi.
    assert!(app.shows("GitHub: so'rovlar soni oshib ketdi"));

    app.press("label:VLC").unwrap();
    app.wait_for("Tavsif: VLC").unwrap();
    assert!(app.shows("1,6 MB"));
    app.press("label:VLC: O'rnatish").unwrap();
    app.wait_for("Yuklanmoqda: 1,0 MB / 4,0 MB").unwrap();
    app.wait_for("Tayyor").unwrap();
    app.wait_for("label:VLC: Ochish").unwrap();

    app.press("label:Orqaga").unwrap();
    app.wait_for("2 ta dastur topildi").unwrap();
}

#[test]
fn a_source_filter_shows_everything_that_source_has() {
    let mut app = start();
    search(&mut app, "vlc");
    app.wait_for("2 ta dastur topildi").unwrap();
    app.press("role:tab[Chocolatey]").unwrap();
    app.wait_for("1 ta dastur topildi").unwrap();
}

#[test]
fn an_installed_program_can_be_opened() {
    let mut app = start();
    app.wait_for("label:7-Zip: Ochish").unwrap();
    app.press("label:O'rnatilganlar").unwrap();
    app.wait_for("label:7-Zip: Ochish").unwrap();
    assert!(!app.shows("Chrome"));
}

#[test]
fn a_failure_says_why_and_can_be_retried() {
    let mut app = start();
    search(&mut app, "buzuq");
    app.wait_for("label:Buzuq").unwrap();
    app.press("label:Buzuq").unwrap();
    app.wait_for("label:Buzuq: O'rnatish").unwrap();
    app.press("label:Buzuq: O'rnatish").unwrap();
    app.wait_for("O'rnatilmadi: diskda joy yetarli emas")
        .unwrap();
    app.wait_for("label:Buzuq: Qayta").unwrap();
}

#[test]
fn a_download_can_be_stopped() {
    let mut app = start();
    search(&mut app, "sekin");
    app.wait_for("label:Sekin: O'rnatish").unwrap();
    app.press("label:Sekin: O'rnatish").unwrap();
    app.wait_for("label:Sekin: to'xtatish 25%").unwrap();
    app.press("label:Sekin: to'xtatish 25%").unwrap();
    app.wait_for("label:Sekin: O'rnatish").unwrap();
}

#[test]
fn nothing_found_says_so_and_clearing_returns_home() {
    let mut app = start();
    search(&mut app, "zzzz");
    app.wait_for("Hech narsa topilmadi. Nomni boshqacha yozib ko'ring.")
        .unwrap();
    app.press("label:Tozalash").unwrap();
    app.wait_for("Eng mashhurlari").unwrap();
}

#[test]
fn a_program_is_removed_only_after_a_yes() {
    let mut app = start();
    search(&mut app, "vlc");
    app.wait_for("label:VLC: O'rnatish").unwrap();
    app.press("label:VLC").unwrap();
    app.press("label:VLC: O'rnatish").unwrap();
    app.wait_for("label:O'chirish").unwrap();

    // Javob berilmasa, "Bekor qilish" bosiladi: dastur joyida qoladi.
    app.press("label:O'chirish").unwrap();
    app.wait_for("label:VLC: Ochish").unwrap();

    app.on_dialog(|_| DialogAnswer::Press("O'chirish".to_owned()));
    app.press("label:O'chirish").unwrap();
    app.wait_for("label:VLC: O'rnatish").unwrap();
    assert!(!app.shows("label:O'chirish"));
}

#[test]
fn a_failed_removal_keeps_the_program_and_says_why() {
    let mut app = start();
    app.press("label:O'rnatilganlar").unwrap();
    // Katalogdagi boshqa dastur ham ro'yxatda.
    app.wait_for("Qo'shimcha").unwrap();
    app.press("label:7-Zip").unwrap();
    app.wait_for("label:O'chirish").unwrap();
    app.on_dialog(|_| DialogAnswer::Press("O'chirish".to_owned()));
    app.press("label:O'chirish").unwrap();
    app.wait_for("O'chirilmadi: dasturni yoping").unwrap();
    app.wait_for("label:7-Zip: Ochish").unwrap();
}
