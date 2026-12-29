//! Haqiqiy manbalar bilan sinov (internet kerak):
//! `cargo test --test live -- --ignored --nocapture`

use nsh_app_appspace::{
    backend::{Backend, Live},
    catalog::{Query, Source, choco, msstore, picks::PICKS, sort, unique, winget},
    install::plan::{Arch, Machine},
};

const PC: Machine = Machine {
    arch: Arch::X64,
    windows: [10, 0, 19045, 0],
};
const ARM: Machine = Machine {
    arch: Arch::Arm64,
    windows: [10, 0, 26100, 0],
};

#[test]
#[ignore = "internet kerak"]
fn real_sources_find_well_known_programs() {
    let dir = std::env::temp_dir().join("appspace-live");
    Live.prepare(&dir).unwrap();

    let picks = Live.picks();
    let missing: Vec<_> = PICKS
        .iter()
        .filter(|pick| !picks.iter().any(|p| p.key.id == pick.id))
        .map(|pick| pick.id)
        .collect();
    assert!(missing.is_empty(), "tanlovdagi ID eskirgan: {missing:?}");
    let plain: Vec<_> = picks
        .iter()
        .filter(|p| p.icon.is_none())
        .map(|p| &p.name)
        .collect();
    println!("ikonkasiz: {plain:?}");

    // Tanlovdagi har bir dasturni o'rnatib bo'lishi kerak.
    let mut broken = Vec::new();
    for package in &picks {
        for machine in [PC, ARM] {
            let plan = match package.key.source {
                Source::Winget => winget::plan(package, machine, "C:\\P"),
                _ => msstore::plan(&package.key.id, machine, "C:\\P"),
            };
            match plan {
                Ok(plan) if machine.arch == Arch::X64 => println!(
                    "{:<40} {:?} admin:{} {:?}\n      {}",
                    package.key.id, plan.action, plan.elevate, plan.dependencies, plan.url
                ),
                Ok(_) => {}
                Err(error) => {
                    broken.push(format!("{} {:?}: {error}", package.key.id, machine.arch))
                }
            }
        }
    }
    println!("REJASIZ: {broken:#?}");

    for (text, expected) in [
        ("vlc", "VideoLAN.VLC"),
        ("telegram", "Telegram.TelegramDesktop"),
        ("crome", "Google.Chrome"),
        ("vs code", "Microsoft.VisualStudioCode"),
        ("whatsapp", "9NKSQGP7F2NH"),
        ("sharex", "ShareX.ShareX"),
    ] {
        let query = Query::new(text).unwrap();
        let lists = Source::ALL.map(|source| {
            Live.search(source, &query).unwrap_or_else(|error| {
                println!("{source:?}: {error}");
                Vec::new()
            })
        });
        let sizes = lists.each_ref().map(Vec::len);
        let found = unique(&sort(&query, lists.into()));
        println!("{text} {sizes:?} -> {}", found.len());
        for package in found.iter().take(6) {
            println!(
                "   {:?} {} | {}",
                package.key.source, package.key.id, package.name
            );
        }
        let top: Vec<_> = found.iter().take(3).map(|p| p.key.id.as_str()).collect();
        assert!(top.contains(&expected), "{text}: {top:?}");
    }
}

/// Mashhur Chocolatey paketlarining qanchasi o'qiladi.
#[test]
#[ignore = "internet kerak"]
fn real_chocolatey_packages_are_understood() {
    let mut refused = 0;
    let ids = [
        "vlc",
        "googlechrome",
        "7zip",
        "notepadplusplus",
        "firefox",
        "winrar",
        "zoom",
        "steam",
        "sharex",
        "gimp",
        "libreoffice-fresh",
        "putty",
        "teamviewer",
        "git",
        "greenshot",
        "k-litecodecpackfull",
        "paint.net",
        "audacity",
        "rufus",
        "keepass",
    ];
    for id in ids {
        let archive = choco::archive(id).unwrap();
        let archive = archive
            .real(id)
            .map(|real| choco::archive(real).unwrap())
            .unwrap_or(archive);
        let bytes = ureq::get(&archive.url)
            .call()
            .unwrap()
            .body_mut()
            .with_config()
            .limit(1 << 30)
            .read_to_vec()
            .unwrap();
        match choco::resolve(&archive, std::io::Cursor::new(bytes), id, PC) {
            Ok(choco::Resolved::Remote(plan)) => println!("{id}: {:?} {}", plan.action, plan.url),
            Ok(choco::Resolved::Inside(plan)) => println!("{id}: ichida {:?}", plan.action),
            Err(error) => {
                refused += 1;
                println!("{id}: RAD: {error}");
            }
        }
    }
    println!("rad etilgan: {refused} / {}", ids.len());
}
