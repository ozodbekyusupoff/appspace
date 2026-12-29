//! Manifestdagi o'rnatuvchilardan shu kompyuterga mosini tanlash va uni
//! qanday ishga tushirishni hal qilish. Tizimga tegmaydi, shuning uchun
//! istalgan joyda sinaladi.

use crate::catalog::manifest::{Installer, Text};

/// Kompyuterning haqiqiy protsessori.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    X64,
    Arm64,
}

#[derive(Debug, Clone, Copy)]
pub struct Machine {
    pub arch: Arch,
    /// Windows versiyasi: `[10, 0, 26100, 0]`.
    pub windows: [u32; 4],
}

/// Fayl bilan nima qilinadi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// O'rnatuvchi dastur berilgan argumentlar bilan ishga tushadi.
    Run { arguments: String },
    /// Windows Installer paketi.
    Msi { arguments: String },
    /// Windows ilova paketi.
    Msix,
    /// O'rnatuvchisi yo'q dastur: papkaga ko'chiriladi, Start'ga qo'shiladi.
    Portable,
    /// Turi noma'lum `.exe`: yuklangach ichiga qarab aniqlanadi. `name`:
    /// faylning asl nomi.
    Detect { name: String },
    /// Arxiv: ichidagi `file` bilan `action` bajariladi. `file` bo'sh
    /// bo'lsa, dastur nomiga eng yaqin `.exe` olinadi.
    Archive {
        format: Format,
        file: String,
        action: Box<Action>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZip,
}

/// Fayl nashriyot e'lon qilgani bilan bir xilligini tekshirish uchun.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hash {
    Sha256(String),
    Sha512(String),
    /// Manba xesh bermagan.
    None,
}

impl Hash {
    /// O'n oltilik xesh: turi uzunligidan bilinadi. Eskirgan MD5 va SHA-1
    /// himoya bermaydi, shuning uchun qabul qilinmaydi.
    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.trim().to_ascii_lowercase();
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        match hex.len() {
            64 => Some(Self::Sha256(hex)),
            128 => Some(Self::Sha512(hex)),
            _ => None,
        }
    }
}

/// winget'ning jim rejim kalitlari.
pub const INNO: &str = "/SP- /VERYSILENT /SUPPRESSMSGBOXES /NORESTART";
pub const NSIS: &str = "/S";
pub const MSI: &str = "/quiet /norestart";

/// Bitta dasturni o'rnatish rejasi.
#[derive(Debug, Clone)]
pub struct Plan {
    pub url: String,
    pub hash: Hash,
    pub action: Action,
    /// Boshidanoq administrator huquqi so'raladi.
    pub elevate: bool,
    /// Muvaffaqiyat deb qabul qilinadigan qo'shimcha kodlar.
    pub success: Vec<u32>,
    /// Manifest tushuntirgan xato kodlari.
    pub explained: Vec<(u32, String)>,
    /// Oldin o'rnatilishi kerak bo'lgan winget ID'lari.
    pub dependencies: Vec<String>,
}

/// Protsessorga moslik: kattasi yaxshiroq, `None` ishlamaydi.
pub fn arch_rank(installer: &str, machine: Machine) -> Option<u8> {
    // Windows 10 ARM'da x64 dasturlar ishlamaydi, 11 da ishlaydi.
    let emulates_x64 = machine.windows[2] >= 22000;
    match (machine.arch, installer.to_ascii_lowercase().as_str()) {
        (Arch::X64, "x64") | (Arch::X86, "x86") | (Arch::Arm64, "arm64") => Some(4),
        (_, "neutral" | "") => Some(3),
        (Arch::Arm64, "x64") if emulates_x64 => Some(2),
        (Arch::X64 | Arch::Arm64, "x86") => Some(1),
        _ => None,
    }
}

fn version(text: &str) -> [u32; 4] {
    let mut parts = [0; 4];
    for (part, value) in parts.iter_mut().zip(text.split('.')) {
        *part = value.parse().unwrap_or(0);
    }
    parts
}

fn text(field: &Option<Text>) -> &str {
    field.as_deref().map(|t| t.trim()).unwrap_or_default()
}

/// Shu kompyuter uchun eng mos o'rnatuvchidan reja tuzadi.
pub fn choose(installers: &[Installer], machine: Machine, folder: &str) -> Result<Plan, String> {
    let mut best: Option<((u8, u8, bool), Plan)> = None;
    let mut problem = tr!(
        "bu dasturning kompyuteringizga mos versiyasi yo'q",
        "нет версии программы для вашего компьютера",
        "this app has no version for your computer"
    )
    .to_owned();
    for installer in installers {
        let Some(arch) = arch_rank(text(&installer.architecture), machine) else {
            continue;
        };
        if version(text(&installer.minimum_os_version)) > machine.windows {
            tr!(
                "bu dastur yangiroq Windows talab qiladi",
                "программе нужна более новая Windows",
                "this app needs a newer Windows"
            )
            .clone_into(&mut problem);
            continue;
        }
        let locale = text(&installer.installer_locale).to_ascii_lowercase();
        let locale = match locale.split('-').next().unwrap_or_default() {
            "" | "en" => 2,
            "uz" | "ru" => 1,
            _ => 0,
        };
        // Foydalanuvchining o'ziga o'rnatilgani ruxsat so'ramaydi.
        let rank = (
            arch,
            locale,
            text(&installer.scope).eq_ignore_ascii_case("user"),
        );
        if best.as_ref().is_some_and(|(known, _)| *known >= rank) {
            continue;
        }
        match plan(installer, folder) {
            Ok(plan) => best = Some((rank, plan)),
            Err(error) => problem = error,
        }
    }
    best.map(|(_, plan)| plan).ok_or(problem)
}

fn plan(installer: &Installer, folder: &str) -> Result<Plan, String> {
    let url = text(&installer.installer_url);
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(tr!(
            "manifestda yuklash manzili yo'q",
            "в манифесте нет адреса загрузки",
            "the manifest has no download address"
        )
        .to_owned());
    }
    let hash = Hash::from_hex(text(&installer.installer_sha256)).ok_or(tr!(
        "manifestda faylning xeshi yo'q",
        "в манифесте нет хеша файла",
        "the manifest has no file hash"
    ))?;
    let kind = text(&installer.installer_type).to_ascii_lowercase();
    let (kind, nested) = if kind == "zip" {
        let file = installer
            .nested_installer_files
            .iter()
            .flatten()
            .map(|f| f.relative_file_path.replace('\\', "/"))
            .next()
            .ok_or(tr!(
                "arxiv ichidagi dastur ko'rsatilmagan",
                "не указана программа внутри архива",
                "the app inside the archive is not named"
            ))?;
        (
            text(&installer.nested_installer_type).to_ascii_lowercase(),
            Some(file),
        )
    } else {
        (kind, None)
    };
    let mut action = action(&kind, installer, folder)?;
    let user_scope = text(&installer.scope).eq_ignore_ascii_case("user");
    let elevate = match text(&installer.elevation_requirement)
        .to_ascii_lowercase()
        .as_str()
    {
        "elevationrequired" => true,
        "elevationprohibited" => false,
        // `.exe` o'zi so'raydi, jim rejimdagi Windows Installer esa so'ray
        // olmaydi va xato bilan tugaydi.
        _ => matches!(action, Action::Msi { .. }) && !user_scope,
    };
    if let Some(file) = nested {
        action = Action::Archive {
            format: Format::Zip,
            file,
            action: Box::new(action),
        };
    }
    Ok(Plan {
        url: url.to_owned(),
        hash,
        action,
        elevate,
        success: installer
            .installer_success_codes
            .iter()
            .flatten()
            .map(|code| *code as u32)
            .collect(),
        explained: installer
            .expected_return_codes
            .iter()
            .flatten()
            .map(|code| {
                (
                    code.installer_return_code as u32,
                    code.return_response.0.clone(),
                )
            })
            .collect(),
        dependencies: installer
            .dependencies
            .iter()
            .filter_map(|d| d.package_dependencies.as_ref())
            .flatten()
            .map(|d| d.package_identifier.0.clone())
            .filter(|id| !id.is_empty())
            .collect(),
    })
}

fn action(kind: &str, installer: &Installer, folder: &str) -> Result<Action, String> {
    let switches = installer.installer_switches.clone().unwrap_or_default();
    // Jim rejim kalitlari winget'niki bilan bir xil.
    let default = match kind {
        "inno" => INNO,
        "nullsoft" => NSIS,
        "burn" | "msi" | "wix" => MSI,
        _ => "",
    };
    let own = [text(&switches.silent), text(&switches.silent_with_progress)];
    let silent = own.into_iter().find(|s| !s.is_empty()).unwrap_or(default);
    let mut arguments = format!("{silent} {}", text(&switches.custom))
        .trim()
        .to_owned();
    if installer.install_location_required == Some(true) {
        let location = text(&switches.install_location).replace("<INSTALLPATH>", folder);
        arguments = format!("{arguments} {location}").trim().to_owned();
    }
    match kind {
        "inno" | "nullsoft" | "burn" | "exe" => Ok(Action::Run { arguments }),
        "msi" | "wix" => Ok(Action::Msi { arguments }),
        "msix" | "appx" => Ok(Action::Msix),
        "portable" => Ok(Action::Portable),
        other => Err(trf!(
            "\"{other}\" turidagi o'rnatuvchi qo'llab-quvvatlanmaydi",
            "установщик типа \"{other}\" не поддерживается",
            "installers of type \"{other}\" are not supported"
        )),
    }
}

impl Plan {
    /// Qo'shimcha shartlarsiz reja (manifesti sodda manbalar uchun).
    pub fn simple(url: impl Into<String>, hash: Hash, action: Action) -> Self {
        Self {
            url: url.into(),
            hash,
            elevate: matches!(action, Action::Msi { .. }),
            action,
            success: Vec::new(),
            explained: Vec::new(),
            dependencies: Vec::new(),
        }
    }
}

/// `.exe` ning turini ichidagi belgilardan topadi (`head`: faylning boshi).
pub fn detect(head: &[u8], name: &str) -> Action {
    let has = |mark: &[u8]| head.windows(mark.len()).any(|part| part == mark);
    let name = name.to_ascii_lowercase();
    let run = |arguments: &str| Action::Run {
        arguments: arguments.to_owned(),
    };
    if name.contains("portable") {
        Action::Portable
    } else if has(b"Inno Setup") {
        run(INNO)
    } else if has(b"NullsoftInst") || has(b"Nullsoft.NSIS") || has(b"Nullsoft Install System") {
        run(NSIS)
    } else if has(b".wixburn") {
        run(MSI)
    } else if has(b"SquirrelSetup") || has(b"Squirrel.Windows") {
        run("--silent")
    } else if name.contains("setup") || name.contains("install") {
        // Jim rejimi noma'lum: o'rnatuvchining o'z oynasi ochiladi.
        run("")
    } else {
        Action::Portable
    }
}

/// Arxivdagi fayllardan dasturning o'zini topadi.
pub fn main_program(files: &[String], hint: &str) -> Option<String> {
    let plain = |text: &str| -> String {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let hint = plain(hint);
    files
        .iter()
        .filter(|file| file.to_ascii_lowercase().ends_with(".exe"))
        .map(|file| {
            let depth = file.matches(['/', '\\']).count();
            let stem = file.rsplit(['/', '\\']).next().unwrap_or(file);
            let stem = plain(&stem[..stem.len() - 4]);
            let helper = ["unins", "crash", "update", "helper", "console", "cli"]
                .iter()
                .any(|word| stem.contains(word));
            let score = if stem == hint {
                0
            } else if stem.starts_with(&hint) || (!stem.is_empty() && hint.starts_with(&stem)) {
                1
            } else {
                2
            };
            ((helper, score, depth, stem.len()), file)
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, file)| file.clone())
}

/// O'rnatuvchi muvaffaqiyatli tugadimi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    Installed,
    RestartNeeded,
}

/// Chiqish kodini natijaga aylantiradi.
pub fn outcome(plan: &Plan, code: u32) -> Result<Done, String> {
    if code == 0 || plan.success.contains(&code) {
        return Ok(Done::Installed);
    }
    if let Some((_, response)) = plan.explained.iter().find(|(known, _)| *known == code) {
        return match response.as_str() {
            "alreadyInstalled" => Ok(Done::Installed),
            "rebootRequiredToFinish" | "rebootInitiated" => Ok(Done::RestartNeeded),
            "packageInUse" | "packageInUseByApplication" | "fileInUse" => Err(tr!(
                "dastur hozir ochiq. Uni yopib, qayta urining",
                "программа сейчас открыта. Закройте её и повторите",
                "the app is open. Close it and try again"
            )
            .to_owned()),
            "installInProgress" => Err(busy()),
            "diskFull" => Err(disk()),
            "cancelledByUser" => Err(cancelled()),
            "noNetwork" => Err(tr!(
                "o'rnatuvchi internetga ulana olmadi",
                "установщик не смог подключиться к интернету",
                "the installer could not connect to the internet"
            )
            .to_owned()),
            "rebootRequiredForInstall" => Err(tr!(
                "avval kompyuterni qayta yoqish kerak",
                "сначала перезагрузите компьютер",
                "restart the computer first"
            )
            .to_owned()),
            "blockedByPolicy" => Err(policy()),
            "missingDependency" => Err(tr!(
                "dastur uchun kerakli qism yetishmayapti",
                "не хватает нужного программе компонента",
                "a component the app needs is missing"
            )
            .to_owned()),
            "systemNotSupported" => Err(unsupported()),
            _ => Err(unknown(code)),
        };
    }
    let inner = match &plan.action {
        Action::Archive { action, .. } => action,
        action => action,
    };
    match code {
        // `ShellExecuteEx`: ruxsat oynasida "Yo'q" bosildi.
        1223 => {
            return Err(tr!(
                "Windows so'ragan ruxsat berilmadi",
                "вы не дали разрешение в окне Windows",
                "permission was not given in the Windows prompt"
            )
            .to_owned());
        }
        3010 | 1641 => return Ok(Done::RestartNeeded),
        // Yangiroq versiyasi allaqachon bor.
        1638 => return Ok(Done::Installed),
        1602 => return Err(cancelled()),
        1618 => return Err(busy()),
        112 => return Err(disk()),
        1625 | 1643 | 1644 | 1649 => return Err(policy()),
        1633 | 1654 | 216 => return Err(unsupported()),
        _ => {}
    }
    match (inner, code) {
        (Action::Run { arguments }, 2 | 5) if arguments.contains("VERYSILENT") => Err(cancelled()),
        _ => Err(unknown(code)),
    }
}

/// Foydalanuvchi AppSpace'ning o'zida to'xtatdi: xato deb ko'rsatilmaydi,
/// shuning uchun tarjima qilinmaydi.
pub const STOPPED: &str = "to'xtatildi";

fn busy() -> String {
    tr!(
        "boshqa o'rnatish ketyapti. U tugagach, qayta urining",
        "идёт другая установка. Повторите, когда она закончится",
        "another installation is running. Try again when it finishes",
    )
    .to_owned()
}

fn disk() -> String {
    tr!(
        "diskda joy yetarli emas",
        "недостаточно места на диске",
        "there is not enough disk space",
    )
    .to_owned()
}

fn cancelled() -> String {
    tr!(
        "amal bekor qilindi",
        "действие отменено",
        "the action was cancelled"
    )
    .to_owned()
}

fn policy() -> String {
    tr!(
        "kompyuter administratori buni taqiqlagan",
        "это запретил администратор компьютера",
        "the computer's administrator does not allow this",
    )
    .to_owned()
}

fn unsupported() -> String {
    tr!(
        "bu dastur kompyuteringizda ishlamaydi",
        "программа не работает на вашем компьютере",
        "this app does not run on your computer",
    )
    .to_owned()
}

fn unknown(code: u32) -> String {
    if code > 0xFFFF {
        trf!(
            "o'rnatuvchi 0x{code:08X} xatosini qaytardi",
            "установщик вернул ошибку 0x{code:08X}",
            "the installer returned error 0x{code:08X}"
        )
    } else {
        trf!(
            "o'rnatuvchi {code} xatosini qaytardi",
            "установщик вернул ошибку {code}",
            "the installer returned error {code}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::manifest;

    const X64: Machine = Machine {
        arch: Arch::X64,
        windows: [10, 0, 19045, 0],
    };
    const ARM: Machine = Machine {
        arch: Arch::Arm64,
        windows: [10, 0, 26100, 0],
    };

    fn choose_from(yaml: &str, machine: Machine) -> Result<Plan, String> {
        choose(
            &manifest::parse(yaml.as_bytes()).unwrap().installers,
            machine,
            r"C:\P",
        )
    }

    fn installer(arch: &str, extra: &str) -> String {
        format!(
            "- Architecture: {arch}\n  InstallerUrl: https://a.b/{arch}\n  InstallerSha256: {}\n{extra}",
            "AB".repeat(32)
        )
    }

    #[test]
    fn the_real_vlc_manifest_gives_the_native_build() {
        let real = include_bytes!("../../tests/data/vlc.yaml");
        let installers = manifest::parse(real).unwrap().installers;
        let plan = choose(&installers, X64, "").unwrap();
        assert!(plan.url.contains("win64"), "{}", plan.url);
        assert_eq!(
            plan.action,
            Action::Run {
                arguments: "/S".to_owned()
            }
        );
        assert!(!plan.elevate);
    }

    #[test]
    fn arm_prefers_native_then_x64_and_windows_10_arm_gets_x86() {
        let all = format!(
            "InstallerType: nullsoft\nInstallers:\n{}{}{}",
            installer("x86", ""),
            installer("x64", ""),
            installer("arm64", "")
        );
        assert!(choose_from(&all, ARM).unwrap().url.ends_with("arm64"));
        let two = format!(
            "InstallerType: nullsoft\nInstallers:\n{}{}",
            installer("x86", ""),
            installer("x64", "")
        );
        assert!(choose_from(&two, ARM).unwrap().url.ends_with("x64"));
        let old = Machine {
            windows: [10, 0, 19045, 0],
            ..ARM
        };
        assert!(choose_from(&two, old).unwrap().url.ends_with("x86"));
    }

    #[test]
    fn root_fields_fill_the_installer_and_msi_asks_for_rights() {
        let yaml = format!(
            "InstallerType: wix\nInstallerSwitches:\n  Custom: ALLUSERS=1\nInstallers:\n{}",
            installer("x64", "")
        );
        let plan = choose_from(&yaml, X64).unwrap();
        assert_eq!(
            plan.action,
            Action::Msi {
                arguments: "/quiet /norestart ALLUSERS=1".into()
            }
        );
        assert!(plan.elevate);
        let own = yaml.replace(
            "InstallerType: wix",
            "InstallerType: wix\nElevationRequirement: elevatesSelf",
        );
        assert!(choose_from(&own, X64).unwrap().elevate);
        let user = yaml.replace("InstallerType: wix", "InstallerType: wix\nScope: user");
        assert!(!choose_from(&user, X64).unwrap().elevate);
    }

    #[test]
    fn a_zip_names_the_program_inside() {
        let yaml = format!(
            "InstallerType: zip\nNestedInstallerType: portable\nNestedInstallerFiles:\n\
             - RelativeFilePath: bin\\app.exe\nInstallers:\n{}",
            installer("x64", "")
        );
        assert_eq!(
            choose_from(&yaml, X64).unwrap().action,
            Action::Archive {
                format: Format::Zip,
                file: "bin/app.exe".into(),
                action: Box::new(Action::Portable)
            }
        );
    }

    #[test]
    fn a_file_without_a_hash_or_a_fitting_windows_is_refused() {
        let no_hash =
            "InstallerType: exe\nInstallers:\n- Architecture: x64\n  InstallerUrl: https://a.b/c";
        assert!(choose_from(no_hash, X64).unwrap_err().contains("xeshi"));
        let new = format!(
            "InstallerType: exe\nMinimumOSVersion: 10.0.22000.0\nInstallers:\n{}",
            installer("x64", "")
        );
        assert!(
            choose_from(&new, X64)
                .unwrap_err()
                .contains("yangiroq Windows")
        );
    }

    #[test]
    fn an_unknown_exe_is_recognised_by_its_contents() {
        assert_eq!(
            detect(b"MZ..<description>Inno Setup</description>", "a.exe"),
            Action::Run {
                arguments: INNO.into()
            }
        );
        assert_eq!(
            detect(b"MZ\xef\xbe\xad\xdeNullsoftInst", "a-setup.exe"),
            Action::Run {
                arguments: NSIS.into()
            }
        );
        assert_eq!(
            detect(b"MZ", "App-Setup.exe"),
            Action::Run {
                arguments: String::new()
            }
        );
        assert_eq!(detect(b"MZ", "rufus-4.9.exe"), Action::Portable);
    }

    #[test]
    fn the_main_program_of_an_archive_is_found() {
        let files = [
            "app/unins000.exe",
            "app/bin/tool.exe",
            "app/ShareX.exe",
            "app/readme.txt",
        ]
        .map(str::to_owned);
        assert_eq!(
            main_program(&files, "ShareX").as_deref(),
            Some("app/ShareX.exe")
        );
        assert_eq!(main_program(&files[3..], "ShareX"), None);
    }

    #[test]
    fn weak_hashes_are_not_accepted() {
        assert_eq!(Hash::from_hex(&"a".repeat(32)), None);
        assert!(matches!(
            Hash::from_hex(&"A".repeat(128)),
            Some(Hash::Sha512(_))
        ));
    }

    #[test]
    fn exit_codes_become_results() {
        let yaml = format!(
            "InstallerType: exe\nInstallerSuccessCodes: [7]\nExpectedReturnCodes:\n\
             - InstallerReturnCode: 9\n  ReturnResponse: packageInUse\nInstallers:\n{}",
            installer("x64", "")
        );
        let plan = choose_from(&yaml, X64).unwrap();
        assert_eq!(outcome(&plan, 0), Ok(Done::Installed));
        assert_eq!(outcome(&plan, 7), Ok(Done::Installed));
        assert_eq!(outcome(&plan, 3010), Ok(Done::RestartNeeded));
        assert!(outcome(&plan, 9).unwrap_err().contains("ochiq"));
        assert!(outcome(&plan, 1223).unwrap_err().contains("ruxsat"));
        assert!(outcome(&plan, 1603).unwrap_err().contains("1603"));
    }
}
