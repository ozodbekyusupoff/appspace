//! Dasturni o'rnatish. winget ham, Chocolatey ham kerak emas: fayl
//! nashriyotning o'z saytidan yuklanadi, xeshi tekshiriladi va jim rejimda
//! ishga tushiriladi.

#[cfg_attr(not(windows), allow(dead_code))]
mod archive;
mod download;
pub mod plan;
#[cfg_attr(not(windows), allow(dead_code))]
mod remove;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::PORTABLE_SUFFIX;

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub use plan::{Done, Hash, Machine, Plan};

/// O'rnatish qaysi bosqichda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Dasturga kerakli boshqa qism (masalan, Visual C++) o'rnatilmoqda.
    Preparing,
    Downloading {
        done: u64,
        total: Option<u64>,
    },
    Installing,
}

pub type Outcome = Result<Done, String>;

/// O'rnatiladigan dastur haqida tizimga kerakli ma'lumot.
pub struct Target<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub publisher: &'a str,
    pub version: &'a str,
}

/// Fayl nomiga yaraydigan ko'rinish.
fn safe_name(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('.')
        .to_owned()
}

/// Bitta o'rnatishning vaqtinchalik papkasi: tugagach o'chiriladi.
pub struct Workspace(PathBuf);

impl Workspace {
    pub fn create(dir: &Path, id: &str) -> Result<Self, String> {
        let dir = dir.join(safe_name(id));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| {
            trf!(
                "papka yaratib bo'lmadi: {e}",
                "не удалось создать папку: {e}",
                "could not create a folder: {e}"
            )
        })?;
        Ok(Self(dir))
    }

    /// Faylni shu papkaga yuklaydi va xeshini tekshiradi.
    pub fn download(
        &self,
        name: &str,
        url: &str,
        hash: &Hash,
        stage: &dyn Fn(Stage),
        cancel: &AtomicBool,
    ) -> Result<PathBuf, String> {
        let file = self.0.join(name);
        download::download(url, hash, &file, stage, cancel)?;
        Ok(file)
    }

    /// Rejadagi faylni yuklab, o'rnatadi.
    pub fn run(
        &self,
        target: &Target<'_>,
        plan: &Plan,
        stage: &dyn Fn(Stage),
        cancel: &AtomicBool,
    ) -> Outcome {
        let file = self.download(
            &file_name(target, plan),
            &plan.url,
            &plan.hash,
            stage,
            cancel,
        )?;
        self.finish(target, plan, &file, stage)
    }

    /// Yuklab bo'lingan fayl bilan rejani bajaradi.
    pub fn finish(
        &self,
        target: &Target<'_>,
        plan: &Plan,
        file: &Path,
        stage: &dyn Fn(Stage),
    ) -> Outcome {
        stage(Stage::Installing);
        execute(target, plan, file)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn file_name(target: &Target<'_>, plan: &Plan) -> String {
    let extension = match &plan.action {
        plan::Action::Run { .. } | plan::Action::Portable | plan::Action::Detect { .. } => "exe",
        plan::Action::Msi { .. } => "msi",
        plan::Action::Archive {
            format: plan::Format::Zip,
            ..
        } => "zip",
        plan::Action::Archive {
            format: plan::Format::SevenZip,
            ..
        } => "7z",
        plan::Action::Msix => {
            let path = plan
                .url
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .to_lowercase();
            ["msixbundle", "appxbundle", "appx"]
                .into_iter()
                .find(|known| path.ends_with(known))
                .unwrap_or("msix")
        }
    };
    format!(
        "{}-{}.{extension}",
        safe_name(target.id),
        safe_name(target.version)
    )
}

#[cfg(windows)]
fn execute(target: &Target<'_>, plan: &Plan, file: &Path) -> Outcome {
    windows::execute(target, plan, file)
}

#[cfg(not(windows))]
fn execute(_: &Target<'_>, _: &Plan, _: &Path) -> Outcome {
    Err(tr!(
        "dasturlarni faqat Windows'da o'rnatish mumkin",
        "программы можно устанавливать только в Windows",
        "apps can only be installed on Windows"
    )
    .to_owned())
}

/// Dasturni o'chiradi va haqiqatan yo'qolganini kutadi. `codes`: Windows
/// ro'yxatidagi mumkin bo'lgan kalitlari, `families`: Store paket oilalari.
pub fn uninstall(target: &Target<'_>, codes: &[String], families: &[String]) -> Outcome {
    #[cfg(windows)]
    return windows::uninstall(target, codes, families);
    #[cfg(not(windows))]
    {
        let _ = (target, codes, families);
        Err(tr!(
            "dasturlarni faqat Windows'da o'chirish mumkin",
            "программы можно удалять только в Windows",
            "apps can only be removed on Windows",
        )
        .to_owned())
    }
}

/// Shu kompyuter: protsessor va Windows versiyasi.
pub fn machine() -> Machine {
    #[cfg(windows)]
    return windows::machine();
    // Ishlab chiqish uchun: rejani ko'rish mumkin, o'rnatib bo'lmaydi.
    #[cfg(not(windows))]
    Machine {
        arch: plan::Arch::X64,
        windows: [10, 0, 26100, 0],
    }
}

/// Portativ dasturlar papkasi (`%LOCALAPPDATA%\Programs\<id>`).
pub fn program_folder(id: &str) -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("Programs")
        .join(safe_name(id))
}

/// Start menyusidagi dastur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartApp {
    pub name: String,
    pub id: String,
}

/// Start menyusidagi barcha dasturlar.
pub fn start_apps() -> Vec<StartApp> {
    #[cfg(windows)]
    return windows::start_apps();
    #[cfg(not(windows))]
    Vec::new()
}

/// Start menyusidagi dasturni ochadi.
pub fn open(id: &str) {
    #[cfg(windows)]
    windows::open(id);
    #[cfg(not(windows))]
    log::info!("ochish: {id}");
}
