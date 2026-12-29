//! Interfeys bilan tizim orasidagi chegara. Ilova [`Live`] bilan ishlaydi,
//! interfeys testlari o'z nusxasini qo'yadi.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, OnceLock, RwLock, atomic::AtomicBool},
};

use crate::{
    catalog::{
        self, Details, Key, Package, Query, Source, choco::Resolved, icons::Icons, picks::PICKS,
        scoop::Scoop, winget::Index,
    },
    install::{self, Outcome, Stage, StartApp, Target, Workspace},
};

/// Kompyuterda nimalar bor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Installed {
    pub keys: HashSet<Key>,
    pub apps: Vec<StartApp>,
    /// "O'rnatilganlar" ro'yxati uchun: katalogda bor dasturlar.
    pub packages: Vec<Package>,
}

/// Chaqiruvlar bloklaydi: ular interfeys oqimidan tashqarida bajariladi.
pub trait Backend: Send + Sync {
    /// Katalogni tayyorlaydi (`dir`: kesh papkasi).
    fn prepare(&self, dir: &Path) -> Result<(), String>;
    /// Bosh sahifa va bo'limlarning dasturlari.
    fn picks(&self) -> Vec<Package>;
    fn search(&self, source: Source, query: &Query) -> Result<Vec<Package>, String>;
    fn details(&self, package: &Package) -> Result<Details, String>;
    fn installed(&self) -> Installed;
    fn install(&self, package: &Package, stage: &dyn Fn(Stage), cancel: &AtomicBool) -> Outcome;
    fn uninstall(&self, package: &Package) -> Outcome;
    fn open(&self, app: &str);
}

static BACKEND: OnceLock<Arc<dyn Backend>> = OnceLock::new();

/// Ilova ochilishidan oldin boshqa backend qo'yadi (testlar uchun).
/// Allaqachon qo'yilgan bo'lsa, hech narsa o'zgarmaydi.
pub fn set_backend(backend: Arc<dyn Backend>) {
    let _ = BACKEND.set(backend);
}

pub(crate) fn backend() -> Arc<dyn Backend> {
    BACKEND.get_or_init(|| Arc::new(Live)).clone()
}

#[derive(Default, Clone)]
struct Catalog {
    dir: PathBuf,
    index: Option<Arc<Index>>,
    scoop: Option<Arc<Scoop>>,
    icons: Option<Arc<Icons>>,
}

static CATALOG: LazyLock<RwLock<Catalog>> = LazyLock::new(RwLock::default);

fn catalog() -> Catalog {
    CATALOG
        .read()
        .map(|catalog| catalog.clone())
        .unwrap_or_default()
}

/// Haqiqiy manbalar va haqiqiy o'rnatish.
pub struct Live;

/// Bir-birini talab qiladigan paketlar cheksiz aylanib qolmasin.
const DEPTH: u8 = 3;

impl Backend for Live {
    fn prepare(&self, dir: &Path) -> Result<(), String> {
        let (index, scoop, icons) = std::thread::scope(|scope| {
            let scoop = scope.spawn(|| Scoop::open(dir));
            let icons = scope.spawn(|| Icons::open(dir));
            (Index::open(dir), scoop.join(), icons.join())
        });
        // Bu ikkisisiz ham ilova ishlaydi.
        let index = index.map(Arc::new);
        let scoop = scoop
            .map_err(|_| tr!("ichki xato", "внутренняя ошибка", "internal error").to_owned())
            .and_then(|scoop| scoop);
        let icons = icons
            .map_err(|_| tr!("ichki xato", "внутренняя ошибка", "internal error").to_owned())
            .and_then(|icons| icons);
        for error in [scoop.as_ref().err(), icons.as_ref().err()]
            .into_iter()
            .flatten()
        {
            log::warn!("{error}");
        }
        if let Ok(mut catalog) = CATALOG.write() {
            *catalog = Catalog {
                dir: dir.to_owned(),
                index: index.as_ref().ok().cloned(),
                scoop: scoop.ok().map(Arc::new),
                icons: icons.ok().map(Arc::new),
            };
        }
        index.map(|index| log::info!("winget indeksi: {} ta dastur", index.len()))
    }

    fn picks(&self) -> Vec<Package> {
        let catalog = catalog();
        PICKS
            .iter()
            .filter_map(|pick| {
                let mut package = match pick.source {
                    Source::Winget => catalog.index.as_ref()?.by_ids(&[pick.id]).pop()?,
                    source => Package::new(source, pick.id, pick.name),
                };
                pick.tagline[crate::i18n::current() as usize].clone_into(&mut package.tagline);
                Some(with_icon(&catalog, package))
            })
            .collect()
    }

    fn search(&self, source: Source, query: &Query) -> Result<Vec<Package>, String> {
        let catalog = catalog();
        let found = match source {
            Source::Winget => catalog
                .index
                .as_ref()
                .ok_or(tr!(
                    "winget ro'yxati yuklanmagan",
                    "список winget не загружен",
                    "the winget list is not loaded"
                ))?
                .search(query),
            Source::Store => catalog::msstore::search(query)?,
            Source::Choco => catalog::choco::search(query)?,
            Source::Scoop => catalog
                .scoop
                .as_ref()
                .ok_or(tr!(
                    "Scoop ro'yxati yuklanmagan",
                    "список Scoop не загружен",
                    "the Scoop list is not loaded"
                ))?
                .search(query, install::machine()),
            Source::GitHub => catalog::github::search(query)?,
        };
        Ok(found
            .into_iter()
            .map(|package| with_icon(&catalog, package))
            .collect())
    }

    fn details(&self, package: &Package) -> Result<Details, String> {
        let machine = install::machine();
        let mut details = match package.key.source {
            Source::Winget => catalog::winget::details(package, machine)?,
            Source::Store => catalog::msstore::details(package)?,
            Source::GitHub => catalog::github::details(package, machine)?,
            Source::Choco | Source::Scoop => package.details.as_deref().cloned().ok_or(tr!(
                "manba ma'lumot bermadi",
                "источник не дал сведений",
                "the source gave no details"
            ))?,
        };
        if details.screenshots.is_empty()
            && package.key.source != Source::GitHub
            && let Some(icons) = catalog().icons
        {
            details.screenshots = icons.screenshots(&package.key.id, &package.name);
        }
        Ok(details)
    }

    fn installed(&self) -> Installed {
        let catalog = catalog();
        let scan = catalog::installed::scan(catalog.index.as_deref());
        let ids: Vec<&str> = scan.winget.iter().map(String::as_str).collect();
        let mut packages: Vec<Package> = catalog
            .index
            .as_ref()
            .map(|index| index.by_ids(&ids))
            .unwrap_or_default()
            .into_iter()
            .map(|package| with_icon(&catalog, package))
            .collect();
        packages.sort_by_key(|package| package.name.to_lowercase());
        Installed {
            keys: scan.keys,
            apps: install::start_apps(),
            packages,
        }
    }

    fn install(&self, package: &Package, stage: &dyn Fn(Stage), cancel: &AtomicBool) -> Outcome {
        install_package(&catalog(), package, stage, cancel, DEPTH)
    }

    fn uninstall(&self, package: &Package) -> Outcome {
        let id = package.key.id.as_str();
        let (codes, families) = match package.key.source {
            Source::Winget => catalog()
                .index
                .map(|index| index.identities(id))
                .unwrap_or_default(),
            // Paket oilasi topilmasa ham, nomi bo'yicha qidirib ko'riladi.
            Source::Store => (
                Vec::new(),
                catalog::msstore::families(id).unwrap_or_default(),
            ),
            Source::Choco | Source::Scoop | Source::GitHub => (Vec::new(), Vec::new()),
        };
        let target = Target {
            id,
            name: &package.name,
            publisher: &package.publisher,
            version: &package.version,
        };
        install::uninstall(&target, &codes, &families)
    }

    fn open(&self, app: &str) {
        install::open(app);
    }
}

fn with_icon(catalog: &Catalog, mut package: Package) -> Package {
    // GitHub'da egasining rasmi turadi: nomi o'xshash begona dasturning
    // ikonkasi adashtirmasin.
    if package.icon.is_none()
        && package.key.source != Source::GitHub
        && let Some(icons) = &catalog.icons
    {
        package.icon = icons.icon(&package.key.id, &package.name);
    }
    package
}

fn install_package(
    catalog: &Catalog,
    package: &Package,
    stage: &dyn Fn(Stage),
    cancel: &AtomicBool,
    depth: u8,
) -> Outcome {
    let machine = install::machine();
    let id = package.key.id.as_str();
    let target = Target {
        id,
        name: &package.name,
        publisher: &package.publisher,
        version: &package.version,
    };
    let folder = install::program_folder(id).to_string_lossy().into_owned();
    let workspace = Workspace::create(&catalog.dir.join("downloads"), id)?;
    let needs =
        |dependencies: &[String]| install_dependencies(catalog, dependencies, stage, cancel, depth);
    let plan = match package.key.source {
        Source::Winget => catalog::winget::plan(package, machine, &folder)?,
        Source::Store => catalog::msstore::plan(id, machine, &folder)?,
        Source::GitHub => catalog::github::plan(id, machine)?,
        Source::Scoop => catalog
            .scoop
            .as_ref()
            .ok_or(tr!(
                "Scoop ro'yxati yuklanmagan",
                "список Scoop не загружен",
                "the Scoop list is not loaded"
            ))?
            .plan(id, machine)?,
        Source::Choco => {
            let mut archive = catalog::choco::archive(id)?;
            if let Some(real) = archive.real(id) {
                archive = catalog::choco::archive(real)?;
            }
            let file =
                workspace.download("package.nupkg", &archive.url, &archive.hash, stage, cancel)?;
            let opened = std::fs::File::open(&file).map_err(|e| e.to_string())?;
            match catalog::choco::resolve(&archive, opened, &package.name, machine)? {
                Resolved::Inside(plan) => {
                    needs(&plan.dependencies)?;
                    return workspace.finish(&target, &plan, &file, stage);
                }
                Resolved::Remote(plan) => plan,
            }
        }
    };
    needs(&plan.dependencies)?;
    workspace.run(&target, &plan, stage, cancel)
}

/// Dasturga kerakli umumiy qismlarni (masalan, Visual C++) o'rnatadi.
fn install_dependencies(
    catalog: &Catalog,
    ids: &[String],
    stage: &dyn Fn(Stage),
    cancel: &AtomicBool,
    depth: u8,
) -> Result<(), String> {
    let (Some(index), false) = (&catalog.index, ids.is_empty()) else {
        return Ok(());
    };
    let present = catalog::installed::scan(Some(index));
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    for package in index.by_ids(&ids) {
        if present.keys.contains(&package.key) {
            continue;
        }
        if depth == 0 {
            return Err(tr!(
                "dasturga kerakli qismlar juda ko'p",
                "у программы слишком много зависимостей",
                "the app has too many dependencies"
            )
            .to_owned());
        }
        stage(Stage::Preparing);
        install_package(catalog, &package, &|_| {}, cancel, depth - 1).map_err(|e| {
            trf!(
                "avval {} kerak edi, lekin {e}",
                "сначала нужен {}, но {e}",
                "{} is needed first, but {e}",
                package.name
            )
        })?;
    }
    Ok(())
}
