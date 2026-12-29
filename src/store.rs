//! Ilovaning holati. Signallar yopiq: sahifalar ularni shu yerdagi
//! funksiyalar orqali o'qiydi va o'zgartiradi.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use nsh_core::prelude::*;
use tokio::sync::mpsc;

use crate::{
    backend::{Installed, backend},
    catalog::{
        Details, Key, Package, Query, Source,
        picks::{Category, PICKS},
        sort, unique,
    },
    i18n::{self, Lang},
    install::{Done, Stage, plan::STOPPED},
};

const DEBOUNCE: Duration = Duration::from_millis(350);
/// Shu vaqtgacha barcha manbalar kutiladi va natija bir marta tartiblanadi.
/// Kechikkani ro'yxat oxiriga qo'shiladi: qatorlar bosayotganda siljimaydi.
const GATHER: Duration = Duration::from_millis(3000);

/// Oynaning o'ng qismida nima ochiq.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Route {
    Home,
    Category(Category),
    Search,
    Installed,
    App(Box<Package>),
}

/// Bitta dasturni o'rnatish ishi.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Job {
    Queued,
    Running(Option<Stage>),
    Finished(Done),
    Failed(SharedString),
    Removing,
    /// O'chirilmadi: dastur joyida turibdi.
    NotRemoved(SharedString),
}

/// Dasturning hozirgi holati: tugma shunga qarab ko'rinadi.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Phase {
    Available,
    Queued,
    /// Ish ketyapti. Foiz ma'lum bo'lsa, 0 dan 1 gacha.
    Working(Option<f32>),
    /// O'rnatilgan; Start menyusidagi ID'si topilgan bo'lsa, ochsa bo'ladi.
    Installed(Option<String>),
    Failed,
}

/// Ochilgan dasturning ma'lumoti.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Info {
    Loading,
    Ready(Details),
    Failed(SharedString),
}

#[derive(Debug, Clone, PartialEq)]
enum Catalog {
    Loading,
    Ready,
    Failed(SharedString),
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Results {
    packages: Vec<Package>,
    loading: bool,
    failed: Vec<(Source, String)>,
}

struct Task {
    package: Package,
    remove: bool,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone, Copy)]
pub(crate) struct Store {
    /// Ochilgan sahifalar; oxirgisi ko'rinib turadi.
    history: Signal<Vec<Route>>,
    query: Signal<String>,
    filter: Signal<Option<Source>>,
    results: Signal<Results>,
    picks: Signal<Vec<Package>>,
    info: Signal<HashMap<Key, Info>>,
    jobs: Signal<HashMap<Key, Job>>,
    cancels: Stored<HashMap<Key, Arc<AtomicBool>>>,
    installed: Signal<Installed>,
    catalog: Signal<Catalog>,
    lang: Signal<Lang>,
    /// O'sganda katalog qaytadan yuklanadi.
    reload: Signal<u32>,
    /// O'sganda qidiruv va ochiq sahifaning ma'lumoti qayta yuklanadi.
    attempt: Signal<u32>,
    queue: Stored<mpsc::UnboundedSender<Task>>,
}

impl Store {
    /// Holatni yaratadi va fon ishlarini boshlaydi. Ildiz komponentda bir
    /// marta chaqiriladi: ishlar uning umri davomida yashaydi.
    pub(crate) fn start() -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        if let Some(lang) = saved_lang() {
            i18n::set(lang);
        }
        let store = Self {
            lang: signal(i18n::current()),
            reload: signal(0),
            history: signal(vec![Route::Home]),
            query: signal(String::new()),
            filter: signal(None),
            results: signal(Results::default()),
            picks: signal(Vec::new()),
            info: signal(HashMap::new()),
            jobs: signal(HashMap::new()),
            cancels: stored(HashMap::new()),
            installed: signal(Installed::default()),
            catalog: signal(Catalog::Loading),
            attempt: signal(0),
            queue: stored(sender),
        };
        store.load_catalog_on_change();
        store.translate_picks();
        store.search_on_change();
        store.load_info_on_open();
        spawn(store.run_queue(receiver));
        store
    }

    // --- Til ----------------------------------------------------------------

    pub(crate) fn lang(self) -> Lang {
        self.lang.get()
    }

    /// Tilni almashtiradi va eslab qoladi. Yuklab bo'lingan matnlar yangi
    /// tilda qaytadan olinadi.
    pub(crate) fn set_lang(self, lang: Lang) {
        if self.lang.get_untracked() == lang {
            return;
        }
        i18n::set(lang);
        batch(|| {
            self.info.set(HashMap::new());
            self.query.set(String::new());
            self.history.set(vec![Route::Home]);
            self.lang.set(lang);
        });
        if let Some(file) = lang_file() {
            let saved = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&file, lang.code()));
            if let Err(error) = saved {
                log::warn!("til saqlanmadi: {error}");
            }
        }
    }

    // --- Sahifalar ----------------------------------------------------------

    pub(crate) fn route(self) -> Route {
        self.history
            .with(|h| h.last().cloned())
            .unwrap_or(Route::Home)
    }

    pub(crate) fn can_go_back(self) -> bool {
        self.history.with(|h| h.len() > 1)
    }

    pub(crate) fn back(self) {
        self.history.update(|h| {
            if h.len() > 1 {
                h.pop();
            }
        });
    }

    /// Yon paneldan ochiladi: tarix yangidan boshlanadi.
    pub(crate) fn show(self, route: Route) {
        batch(|| {
            if route != Route::Search {
                self.query.set(String::new());
            }
            self.history.set(vec![route]);
        });
    }

    pub(crate) fn open(self, package: Package) {
        self.history
            .update(|h| h.push(Route::App(Box::new(package))));
    }

    // --- Katalog ------------------------------------------------------------

    pub(crate) fn loading_catalog(self) -> bool {
        self.catalog.with(|c| *c == Catalog::Loading)
    }

    pub(crate) fn catalog_problem(self) -> Option<SharedString> {
        self.catalog.with(|c| match c {
            Catalog::Failed(error) => Some(error.clone()),
            _ => None,
        })
    }

    pub(crate) fn category(self, category: Category) -> Vec<Package> {
        let ids: Vec<&str> = PICKS
            .iter()
            .filter(|p| p.category == category)
            .map(|p| p.id)
            .collect();
        self.chosen(&ids)
    }

    /// Tanlovdagi dasturlar, berilgan tartibda.
    pub(crate) fn chosen(self, ids: &[&str]) -> Vec<Package> {
        self.picks.with(|picks| {
            ids.iter()
                .filter_map(|id| picks.iter().find(|p| p.key.id == *id))
                .cloned()
                .collect()
        })
    }

    /// Kompyuterdagi dasturlar: tanlovdagilar izohi bilan, qolganlari
    /// katalogdagi nomi bilan.
    pub(crate) fn installed_packages(self) -> Vec<Package> {
        let mut list: Vec<Package> = self
            .picks
            .with(|picks| picks.iter().filter(|p| self.has(p)).cloned().collect());
        self.installed.with(|installed| {
            for package in &installed.packages {
                if !list.iter().any(|p| p.key.id == package.key.id) {
                    list.push(package.clone());
                }
            }
        });
        list
    }

    /// Dastur kompyuterda bor (hozir o'chirilayotgan bo'lsa ham).
    fn has(self, package: &Package) -> bool {
        self.installed.with(|installed| {
            installed.keys.contains(&package.key)
                || launcher(&package.name, installed, true).is_some()
        })
    }

    pub(crate) fn retry(self) {
        if self
            .catalog
            .with_untracked(|c| matches!(c, Catalog::Failed(_)))
        {
            self.reload.update(|n| *n += 1);
        }
        self.attempt.update(|n| *n += 1);
    }

    /// Fon ishlari ildizdagi effektlardan boshlanadi: tugmadan boshlansa,
    /// tugma ekrandan ketishi bilan ish ham bekor bo'lardi.
    fn load_catalog_on_change(self) {
        effect(move || {
            self.reload.get();
            self.load_catalog();
        });
    }

    /// Tanlovdagi izohlarni yangi tilda qayta oladi.
    fn translate_picks(self) {
        effect(move || {
            self.lang.get();
            if self.catalog.with_untracked(|c| *c == Catalog::Loading) {
                return;
            }
            spawn(async move {
                if let Ok(picks) = blocking(|| backend().picks()).await {
                    self.picks.set(picks);
                }
            });
        });
    }

    fn load_catalog(self) {
        self.catalog.set(Catalog::Loading);
        let dir = nsh_core::cache_dir().unwrap_or_else(|| std::env::temp_dir().join("appspace"));
        spawn(async move {
            let load = blocking(move || (backend().prepare(&dir), backend().picks()));
            let state = match load.await {
                Ok((prepared, picks)) => {
                    self.picks.set(picks);
                    prepared.map_or_else(|e| Catalog::Failed(e.into()), |()| Catalog::Ready)
                }
                Err(error) => Catalog::Failed(error.to_string().into()),
            };
            self.catalog.set(state);
            if let Ok(installed) = blocking(|| backend().installed()).await {
                self.installed.set(installed);
            }
        });
    }

    // --- Qidiruv ------------------------------------------------------------

    pub(crate) fn query(self) -> String {
        self.query.get()
    }

    pub(crate) fn set_query(self, text: &str) {
        batch(|| {
            self.query.set(text.to_owned());
            let searching = self
                .history
                .with_untracked(|h| h.first() == Some(&Route::Search));
            if text.trim().is_empty() {
                if searching {
                    self.history.set(vec![Route::Home]);
                }
            } else {
                self.history.set(vec![Route::Search]);
            }
        });
    }

    pub(crate) fn filter(self) -> Option<Source> {
        self.filter.get()
    }

    pub(crate) fn set_filter(self, filter: Option<Source>) {
        self.filter.set(filter);
    }

    /// Filtrdan o'tgan natijalar. "Hammasi"da bir dastur bir marta chiqadi,
    /// manba tanlansa, undagi hammasi.
    pub(crate) fn found(self) -> Vec<Package> {
        let filter = self.filter.get();
        self.results.with(|r| match filter {
            None => unique(&r.packages),
            Some(source) => r
                .packages
                .iter()
                .filter(|p| p.key.source == source)
                .cloned()
                .collect(),
        })
    }

    pub(crate) fn searching(self) -> bool {
        self.results.with(|r| r.loading)
    }

    /// Tanlangan filtrga tegishli manbalardan qaysi biri javob bermadi.
    pub(crate) fn search_problem(self) -> Option<String> {
        let filter = self.filter.get();
        self.results.with(|r| {
            let (source, error) = r
                .failed
                .iter()
                .find(|(source, _)| filter.is_none_or(|f| f == *source))?;
            Some(format!("{}: {error}", source.label()))
        })
    }

    fn search_on_change(self) {
        // Yangi harf yozilsa, effekt qayta ishlaydi va oldingi qidiruv
        // vazifasi o'zi bekor bo'ladi.
        effect(move || {
            let text = self.query.get();
            self.attempt.get();
            if self.catalog.with(|c| *c == Catalog::Loading) {
                return;
            }
            match Query::new(&text) {
                Some(query) => {
                    spawn(self.search(query));
                }
                None => self.results.set(Results::default()),
            }
        });
    }

    async fn search(self, query: Query) {
        self.results.update(|r| r.loading = true);
        timer(DEBOUNCE).await;
        let (sender, mut answers) = mpsc::unbounded_channel();
        for source in Source::ALL {
            let (sender, query) = (sender.clone(), query.clone());
            // Bekor qilingan qidiruvning javobi hech kimga bormaydi.
            blocking(move || {
                let _ = sender.send((source, backend().search(source, &query)));
            });
        }
        drop(sender);

        let mut results = Results::default();
        let mut lists = Vec::new();
        let mut waiting = Source::ALL.len();
        let mut deadline = std::pin::pin!(timer(GATHER));
        while waiting > 0 {
            tokio::select! {
                answer = answers.recv() => match answer {
                    Some((_, Ok(list))) => { lists.push(list); waiting -= 1; }
                    Some((source, Err(error))) => { results.failed.push((source, error)); waiting -= 1; }
                    None => waiting = 0,
                },
                () = &mut deadline => break,
            }
        }
        results.packages = sort(&query, lists);
        results.loading = waiting > 0;
        self.results.set(results);

        while let Some((source, answer)) = answers.recv().await {
            self.results.update(|r| match answer {
                Ok(list) => r.packages.extend(sort(&query, vec![list])),
                Err(error) => r.failed.push((source, error)),
            });
        }
        self.results.update(|r| r.loading = false);
    }

    // --- Dastur sahifasi ----------------------------------------------------

    pub(crate) fn info(self, key: &Key) -> Info {
        self.info
            .with(|info| info.get(key).cloned())
            .unwrap_or(Info::Loading)
    }

    fn load_info_on_open(self) {
        effect(move || {
            let Route::App(package) = self.route() else {
                return;
            };
            self.attempt.get();
            let key = package.key.clone();
            if self
                .info
                .with_untracked(|i| matches!(i.get(&key), Some(Info::Ready(_))))
            {
                return;
            }
            spawn(async move {
                self.info.update(|i| {
                    i.insert(key.clone(), Info::Loading);
                });
                let loaded = blocking(move || backend().details(&package)).await;
                let info = match loaded {
                    Ok(Ok(details)) => Info::Ready(details),
                    Ok(Err(error)) => Info::Failed(error.into()),
                    Err(error) => Info::Failed(error.to_string().into()),
                };
                self.info.update(|i| {
                    i.insert(key, info);
                });
            });
        });
    }

    // --- O'rnatish ----------------------------------------------------------

    pub(crate) fn job(self, key: &Key) -> Option<Job> {
        self.jobs.with(|jobs| jobs.get(key).cloned())
    }

    pub(crate) fn phase(self, package: &Package) -> Phase {
        match self.job(&package.key) {
            Some(Job::Queued) => return Phase::Queued,
            Some(Job::Running(stage)) => {
                return Phase::Working(match stage {
                    Some(Stage::Downloading {
                        done,
                        total: Some(total),
                    }) if total > 0 => Some((done as f32 / total as f32).min(1.0)),
                    _ => None,
                });
            }
            Some(Job::Removing) => return Phase::Working(None),
            Some(Job::Failed(_)) => return Phase::Failed,
            Some(Job::Finished(_) | Job::NotRemoved(_)) | None => {}
        }
        self.installed.with(|installed| {
            if installed.keys.contains(&package.key) {
                Phase::Installed(launcher(&package.name, installed, false))
            } else {
                // Boshqa yo'l bilan o'rnatilgan bo'lsa, aynan nomidan bilinadi.
                launcher(&package.name, installed, true)
                    .map_or(Phase::Available, |app| Phase::Installed(Some(app)))
            }
        })
    }

    /// Dasturni navbatga qo'yadi. Navbatda turgani ikkinchi marta qo'shilmaydi.
    pub(crate) fn install(self, package: Package) {
        self.enqueue(package, false);
    }

    /// Dasturni o'chirish uchun navbatga qo'yadi. Tasdiqni sahifa so'raydi.
    pub(crate) fn uninstall(self, package: Package) {
        self.enqueue(package, true);
    }

    fn enqueue(self, package: Package, remove: bool) {
        let active = |job: &Job| matches!(job, Job::Queued | Job::Running(_) | Job::Removing);
        if self
            .jobs
            .with_untracked(|jobs| jobs.get(&package.key).is_some_and(active))
        {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancels.with(|c| {
            c.insert(package.key.clone(), cancel.clone());
        });
        self.set_job(&package.key, Some(Job::Queued));
        let _ = self.queue.with(|queue| {
            queue.send(Task {
                package,
                remove,
                cancel,
            })
        });
    }

    /// Navbatdagi yoki yuklanayotgan dasturni to'xtatadi. O'rnatuvchi ishga
    /// tushgach to'xtatilmaydi: dastur chala qolishi mumkin.
    pub(crate) fn cancel(self, key: &Key) {
        self.cancels.with(|c| {
            if let Some(cancel) = c.get(key) {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        if self
            .jobs
            .with_untracked(|jobs| jobs.get(key) == Some(&Job::Queued))
        {
            self.set_job(key, None);
        }
    }

    pub(crate) fn launch(self, app: String) {
        blocking(move || backend().open(&app));
    }

    fn set_job(self, key: &Key, job: Option<Job>) {
        self.jobs.update(|jobs| {
            match job {
                Some(job) => jobs.insert(key.clone(), job),
                None => jobs.remove(key),
            };
        });
    }

    /// Navbatni bittadan bajaradi: Windows Installer parallel o'rnatmaydi.
    async fn run_queue(self, mut queue: mpsc::UnboundedReceiver<Task>) {
        while let Some(Task {
            package,
            remove,
            cancel,
        }) = queue.recv().await
        {
            if cancel.load(Ordering::Relaxed) {
                continue;
            }
            if remove {
                self.remove(package).await;
                continue;
            }
            let key = package.key.clone();
            self.set_job(&key, Some(Job::Running(None)));
            let (sender, mut stages) = mpsc::unbounded_channel();
            let work = blocking(move || {
                let outcome = backend().install(
                    &package,
                    &|stage| {
                        let _ = sender.send(stage);
                    },
                    &cancel,
                );
                let installed = outcome.is_ok().then(|| {
                    let mut installed = backend().installed();
                    // Start menyusi yangi yorliqni biroz kechikib ko'radi.
                    if launcher(&package.name, &installed, false).is_none() {
                        std::thread::sleep(Duration::from_secs(2));
                        installed = backend().installed();
                    }
                    // Ayrim o'rnatuvchilar o'zini reyestrga boshqacha yozadi.
                    installed.keys.insert(package.key.clone());
                    installed
                });
                (outcome, installed)
            });
            while let Some(stage) = stages.recv().await {
                self.set_job(&key, Some(Job::Running(Some(stage))));
            }
            let job = match work.await {
                Ok((outcome, installed)) => {
                    if let Some(new) = installed {
                        self.installed.update(|known| {
                            known.keys.extend(new.keys);
                            known.apps = new.apps;
                            known.packages = new.packages;
                        });
                    }
                    match outcome {
                        Ok(done) => Some(Job::Finished(done)),
                        Err(error) if error.ends_with(STOPPED) => None,
                        Err(error) => {
                            log::error!("{}: {error}", key.id);
                            Some(Job::Failed(error.into()))
                        }
                    }
                }
                Err(error) => Some(Job::Failed(error.to_string().into())),
            };
            self.set_job(&key, job);
        }
    }

    async fn remove(self, package: Package) {
        let key = package.key.clone();
        self.set_job(&key, Some(Job::Removing));
        let work = blocking(move || {
            let before = backend().installed();
            let outcome = backend().uninstall(&package);
            let mut after = backend().installed();
            // Start menyusi yo'qolgan yorliqni biroz kechikib ko'radi.
            if outcome.is_ok() && launcher(&package.name, &after, true).is_some() {
                std::thread::sleep(Duration::from_secs(2));
                after = backend().installed();
            }
            (outcome, before, after)
        });
        let job = match work.await {
            Ok((outcome, before, after)) => {
                self.installed.update(|known| {
                    // Reyestrda ko'rinmaydigan, shu seansda o'rnatilganlar
                    // ro'yxatda qoladi.
                    known
                        .keys
                        .retain(|k| after.keys.contains(k) || !before.keys.contains(k));
                    known.apps = after.apps;
                    known.packages = after.packages;
                    if outcome.is_ok() {
                        known.keys.remove(&key);
                    }
                });
                outcome.err().map(|error| {
                    log::error!("{}: {error}", key.id);
                    Job::NotRemoved(error.into())
                })
            }
            Err(error) => Some(Job::NotRemoved(error.to_string().into())),
        };
        self.set_job(&key, job);
    }
}

/// Ilova ma'lumotlari papkasidagi til fayli.
fn lang_file() -> Option<std::path::PathBuf> {
    Some(nsh_core::data_dir()?.join("language.txt"))
}

fn saved_lang() -> Option<Lang> {
    Lang::from_code(&std::fs::read_to_string(lang_file()?).ok()?)
}

/// Dasturning Start menyusidagi ID'si. `exact`: nomi to'liq mos bo'lsagina.
fn launcher(name: &str, installed: &Installed, exact: bool) -> Option<String> {
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric() && c != '+')
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let wanted = words(name);
    installed
        .apps
        .iter()
        .filter_map(|app| {
            let have = words(&app.name);
            if have == wanted {
                return Some((usize::MAX, app));
            }
            let helper = have
                .iter()
                .any(|w| matches!(w.as_str(), "uninstall" | "help" | "readme"));
            let within = have.iter().all(|word| wanted.contains(word))
                || wanted.iter().all(|word| have.contains(word));
            let shared = have.iter().filter(|word| wanted.contains(word)).count();
            (!exact && !helper && within && shared > 0).then_some((shared, app))
        })
        .max_by_key(|(shared, app)| (*shared, std::cmp::Reverse(app.name.len())))
        .map(|(_, app)| app.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::StartApp;

    fn find(name: &str, exact: bool) -> Option<String> {
        let apps = [
            "7-Zip File Manager",
            "7-Zip Help",
            "Firefox",
            "Telegram",
            "Google Chrome",
        ]
        .map(|name| StartApp {
            name: name.to_owned(),
            id: name.to_owned(),
        });
        launcher(
            name,
            &Installed {
                apps: apps.to_vec(),
                ..Installed::default()
            },
            exact,
        )
    }

    #[test]
    fn a_program_is_found_in_the_start_menu() {
        assert_eq!(find("7-Zip", false).as_deref(), Some("7-Zip File Manager"));
        assert_eq!(
            find("Mozilla Firefox (en-US)", false).as_deref(),
            Some("Firefox")
        );
        assert_eq!(find("Telegram Desktop", false).as_deref(), Some("Telegram"));
        assert_eq!(
            find("Google Chrome", true).as_deref(),
            Some("Google Chrome")
        );
        assert_eq!(find("Telegram Desktop", true), None);
        assert_eq!(find("GIMP", false), None);
    }
}
