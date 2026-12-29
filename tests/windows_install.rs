//! Haqiqiy dasturlarni haqiqatan o'rnatadi. Faqat sinov kompyuterida:
//! `cargo test --test windows_install -- --ignored --nocapture`
#![cfg(windows)]

use std::{cell::Cell, sync::atomic::AtomicBool};

use nsh_app_appspace::{
    backend::{Backend, Live},
    catalog::{Query, Source},
    install::Stage,
};

#[test]
#[ignore = "kompyuterga dastur o'rnatadi"]
fn programs_of_every_source_are_installed() {
    let _ = env_logger::builder()
        .is_test(true)
        .filter_level(log::LevelFilter::Info)
        .try_init();
    Live.prepare(&std::env::temp_dir().join("appspace-test"))
        .unwrap();
    let chosen = std::env::var("APPSPACE_ONLY").unwrap_or_default();
    let mut failed = Vec::new();
    for (source, text, id) in [
        (Source::Winget, "7zip", "7zip.7zip"),
        (Source::Winget, "putty", "PuTTY.PuTTY"),
        (Source::Winget, "rufus", "Rufus.Rufus"),
        (Source::Store, "vlc", "XPDM1ZW6815MQM"),
        (Source::Choco, "notepadplusplus", "notepadplusplus"),
        (Source::Choco, "sumatrapdf", "sumatrapdf"),
        (Source::Scoop, "cpu-z", "cpu-z"),
        (Source::Scoop, "vlc", "vlc"),
        (Source::GitHub, "rustdesk", "rustdesk/rustdesk"),
    ] {
        if !chosen.is_empty() && !chosen.split(',').any(|c| c == id) {
            continue;
        }
        let found = Live.search(source, &Query::new(text).unwrap());
        let outcome = found.and_then(|list| {
            let package = list
                .into_iter()
                .find(|p| p.key.id == id)
                .ok_or("topilmadi")?;
            let last = Cell::new(0);
            Live.install(
                &package,
                &|stage| match stage {
                    Stage::Downloading { done, .. } => last.set(done),
                    stage => println!("   {stage:?} ({} bayt)", last.get()),
                },
                &AtomicBool::new(false),
            )
        });
        println!("### {source:?} {id}: {outcome:?}");
        if std::env::var_os("APPSPACE_REMOVE").is_some() {
            let list = Live.search(source, &Query::new(text).unwrap()).unwrap();
            let package = list.into_iter().find(|p| p.key.id == id).unwrap();
            let removed = Live.uninstall(&package);
            println!("### o'chirish {id}: {removed:?}");
            if removed.is_err() {
                failed.push(id);
            }
        }
        if outcome.is_err() {
            failed.push(id);
        }
    }
    let installed = Live.installed();
    println!(
        "o'rnatilgan: {:?}\nStart: {:?}",
        installed.keys, installed.apps
    );
    assert!(failed.is_empty(), "{failed:?}");
}
