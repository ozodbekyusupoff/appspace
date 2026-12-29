//! O'rnatishning Windows qismi.

use std::{
    ffi::OsStr,
    fs,
    io::Read,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use ::windows::{
    Foundation::Uri,
    Management::Deployment::{DeploymentOptions, PackageManager},
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile},
        UI::Shell::{
            BHID_EnumItems, IEnumShellItems, IShellItem, IShellLinkW, SHCreateItemFromParsingName,
            SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellLink,
        },
    },
    core::{HSTRING, Interface},
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, WAIT_FAILED},
    System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        SystemInformation::{IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64},
        Threading::{
            GetCurrentProcess, GetExitCodeProcess, INFINITE, IsWow64Process2, WaitForSingleObject,
        },
    },
    UI::{
        Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

use super::{
    Machine, Outcome, Plan, StartApp, Target,
    archive::extract,
    plan::{Action, Arch, Done, Hash, detect, main_program, outcome},
    program_folder,
    remove::{Entry, Removal, find, removal},
    safe_name,
};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
/// Portativ dasturlarimizning `Uninstall` dagi kaliti shu bilan tugaydi.
pub(crate) const PORTABLE_SUFFIX: &str = "_appspace";

pub(super) fn machine() -> Machine {
    let (mut process, mut native) = (0, 0);
    // SAFETY: ikkala ko'rsatkich ham shu funksiyaning o'zgaruvchilariga.
    // x64 nusxa ARM'da ishlaganda ham haqiqiy protsessor qaytadi.
    let known = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) } != 0;
    let arch = match native {
        IMAGE_FILE_MACHINE_ARM64 => Arch::Arm64,
        IMAGE_FILE_MACHINE_AMD64 => Arch::X64,
        _ if known => Arch::X86,
        _ => Arch::X64,
    };
    let build = LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuildNumber"))
        .ok()
        .and_then(|build| build.parse().ok())
        .unwrap_or(19045);
    // Kichik tuzatish raqami hisobga olinmaydi: manifestlar uni kam so'raydi.
    Machine {
        arch,
        windows: [10, 0, build, u32::MAX],
    }
}

pub(super) fn execute(target: &Target<'_>, plan: &Plan, file: &Path) -> Outcome {
    perform(target, plan, &plan.action, file)
}

fn perform(target: &Target<'_>, plan: &Plan, action: &Action, file: &Path) -> Outcome {
    match action {
        Action::Run { arguments } => outcome(plan, launch(file, arguments, plan.elevate)),
        Action::Msi { arguments } => {
            let msiexec = system32("msiexec.exe");
            let arguments = format!("/i \"{}\" {arguments}", file.display());
            outcome(plan, launch(&msiexec, &arguments, plan.elevate))
        }
        Action::Msix => add_package(file),
        Action::Portable => {
            let folder = fresh_folder(target)?;
            let name = file_stem(target);
            let program = folder.join(format!("{name}.exe"));
            fs::copy(file, &program).map_err(|e| {
                trf!(
                    "dasturni ko'chirib bo'lmadi: {e}",
                    "не удалось скопировать программу: {e}",
                    "could not copy the app: {e}"
                )
            })?;
            register(target, &folder, &program)
        }
        Action::Detect { name } => {
            let mut head = Vec::new();
            fs::File::open(file)
                .and_then(|f| f.take(4 * 1024 * 1024).read_to_end(&mut head))
                .map_err(|e| {
                    trf!(
                        "faylni o'qib bo'lmadi: {e}",
                        "не удалось прочитать файл: {e}",
                        "could not read the file: {e}"
                    )
                })?;
            perform(target, plan, &detect(&head, name), file)
        }
        Action::Archive {
            format,
            file: inside,
            action,
        } => {
            if matches!(**action, Action::Portable) {
                let folder = fresh_folder(target)?;
                extract(*format, file, &folder)?;
                register(target, &folder, &inner(&folder, inside, target.name)?)
            } else {
                let folder = file.with_extension("files");
                extract(*format, file, &folder)?;
                perform(target, plan, action, &inner(&folder, inside, target.name)?)
            }
        }
    }
}

fn system32(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join(name)
}

/// Dasturni ishga tushiradi (kerak bo'lsa Windows ruxsat so'raydi), tugashini
/// kutadi va chiqish kodini qaytaradi.
fn launch(program: &Path, arguments: &str, elevate: bool) -> u32 {
    let wide = |text: &OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let verb = wide(OsStr::new(if elevate { "runas" } else { "open" }));
    let file = wide(program.as_os_str());
    let parameters = wide(OsStr::new(arguments));
    let folder = wide(program.parent().unwrap_or(Path::new("")).as_os_str());
    log::info!(
        "ishga tushirish: {} {arguments} (admin: {elevate})",
        program.display()
    );
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        lpDirectory: folder.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: `info` dagi satrlar nol bilan tugaydi va chaqiruv oxirigacha
    // yashaydi. Jarayon tutqichi faqat shu yerda ishlatilib, bir marta
    // yopiladi.
    let _com = Com::open();
    let code = unsafe {
        let mut code = 0;
        if ShellExecuteExW(&mut info) == 0 {
            code = GetLastError();
        } else if !info.hProcess.is_null() {
            if WaitForSingleObject(info.hProcess, INFINITE) == WAIT_FAILED
                || GetExitCodeProcess(info.hProcess, &mut code) == 0
            {
                code = GetLastError();
            }
            CloseHandle(info.hProcess);
        }
        code
    };
    log::info!("chiqish kodi: {code}");
    code
}

/// COM'ni shu oqim uchun ochadi, tugagach yopadi.
struct Com(bool);

impl Com {
    fn open() -> Self {
        // SAFETY: argumentlar hujjatdagidek; muvaffaqiyatli har bir ochish
        // `drop` da bir marta yopiladi.
        Self(unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) } >= 0)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: `open` dagi muvaffaqiyatli chaqiruvning jufti.
            unsafe { CoUninitialize() };
        }
    }
}

fn add_package(file: &Path) -> Outcome {
    // WinRT o'z oqimini talab qiladi: STA bilan aralashmasin.
    let file = file.to_owned();
    std::thread::spawn(move || deploy(&file))
        .join()
        .map_err(|_| {
            tr!(
                "Windows paketni qabul qilmadi",
                "Windows не принял пакет",
                "Windows did not accept the package"
            )
            .to_owned()
        })?
}

fn deploy(file: &Path) -> Outcome {
    let add = || -> ::windows::core::Result<::windows::core::HRESULT> {
        let path = file.to_string_lossy().replace('\\', "/");
        let uri = Uri::CreateUri(&HSTRING::from(format!("file:///{path}")))?;
        let result = PackageManager::new()?
            .AddPackageAsync(&uri, None, DeploymentOptions::None)?
            .join()?;
        result.ExtendedErrorCode()
    };
    let code = add().unwrap_or_else(|error| error.code());
    match code.0 as u32 {
        // Shu yoki yangiroq versiyasi bor.
        0 | 0x8007_3CFB | 0x8007_3D06 => Ok(Done::Installed),
        0x8007_3D02 => Err(tr!(
            "dastur hozir ochiq. Uni yopib, qayta urining",
            "программа сейчас открыта. Закройте её и повторите",
            "the app is open. Close it and try again"
        )
        .to_owned()),
        0x8007_3CF3 => Err(tr!(
            "dastur uchun kerakli qism yetishmayapti",
            "не хватает нужного программе компонента",
            "a component the app needs is missing"
        )
        .to_owned()),
        code => Err(trf!(
            "Windows paketni qabul qilmadi (0x{code:08X})",
            "Windows не принял пакет (0x{code:08X})",
            "Windows did not accept the package (0x{code:08X})"
        )),
    }
}

// --- O'chirish --------------------------------------------------------------

pub(super) fn uninstall(target: &Target<'_>, codes: &[String], families: &[String]) -> Outcome {
    let own = format!("{UNINSTALL}\\{}{PORTABLE_SUFFIX}", target.id);
    if CURRENT_USER.open(&own).is_ok() {
        return remove_portable(target, &own);
    }
    let entries = entries();
    let found = find(&entries, codes, target.name);
    // Aniq kod topilmasa, Store paketi nomga qaraganda ishonchliroq.
    let coded = found
        .as_ref()
        .is_ok_and(|e| codes.iter().any(|c| c.eq_ignore_ascii_case(&e.key)));
    if !coded && remove_packages(families)? {
        return Ok(Done::Installed);
    }
    let entry = found?;
    let removal = removal(entry, |program| {
        let mut head = Vec::new();
        let read = fs::File::open(expand(program))
            .and_then(|file| file.take(4 * 1024 * 1024).read_to_end(&mut head));
        if let Err(error) = read {
            log::warn!("{program}: {error}");
        }
        head
    })
    .ok_or_else(unfinished)?;
    run_removal(entry, &removal)
}

fn unfinished() -> String {
    tr!(
        "o'chirish yakunlanmadi. Dasturni yopib, qayta urining",
        "удаление не завершилось. Закройте программу и повторите",
        "the removal did not finish. Close the app and try again",
    )
    .to_owned()
}

fn run_removal(entry: &Entry, removal: &Removal) -> Outcome {
    let msi = removal.program == "msiexec.exe";
    let program = if msi {
        system32("msiexec.exe")
    } else {
        PathBuf::from(expand(&removal.program))
    };
    if !program.is_file() {
        return Err(tr!(
            "dasturning o'chiruvchi fayli topilmadi",
            "файл удаления программы не найден",
            "the app's uninstaller was not found",
        )
        .to_owned());
    }
    let code = launch(&program, &expand(&removal.arguments), entry.machine_wide);
    // O'chiruvchilar ko'pincha o'zining nusxasini ishga tushirib, darhol
    // tugaydi: natija ro'yxatdan yo'qolishiga qarab bilinadi.
    let finished = |code| match code {
        1605 | 1614 => Ok(Done::Installed),
        code => outcome(
            &Plan::simple(
                "",
                Hash::None,
                Action::Msi {
                    arguments: String::new(),
                },
            ),
            code,
        ),
    };
    let limit = Duration::from_secs(if removal.silent { 180 } else { 900 });
    // Xato kodi bo'lsa uzoq kutilmaydi, lekin ba'zilar muvaffaqiyatda ham
    // noldan farqli kod qaytaradi.
    let limit = if finished(code).is_err() {
        Duration::from_secs(5)
    } else {
        limit
    };
    let started = Instant::now();
    while present(entry) {
        if started.elapsed() > limit {
            return finished(code).and_then(|_| Err(unfinished()));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(finished(code).unwrap_or(Done::Installed))
}

fn places() -> [(&'static windows_registry::Key, &'static str, bool); 3] {
    [
        (LOCAL_MACHINE, UNINSTALL, true),
        (LOCAL_MACHINE, UNINSTALL_32, true),
        (CURRENT_USER, UNINSTALL, false),
    ]
}

fn present(entry: &Entry) -> bool {
    places().iter().any(|(root, path, machine_wide)| {
        *machine_wide == entry.machine_wide && root.open(format!("{path}\\{}", entry.key)).is_ok()
    })
}

fn entries() -> Vec<Entry> {
    let mut entries = Vec::new();
    for (root, path, machine_wide) in places() {
        let Ok(list) = root.open(path) else { continue };
        for key in list.keys().into_iter().flatten() {
            let Ok(values) = list.open(&key) else {
                continue;
            };
            let text = |name| values.get_string(name).unwrap_or_default();
            let flag = |name| values.get_u32(name).is_ok_and(|value| value == 1);
            entries.push(Entry {
                name: text("DisplayName"),
                command: text("UninstallString"),
                quiet_command: text("QuietUninstallString"),
                msi: flag("WindowsInstaller"),
                hidden: flag("SystemComponent"),
                machine_wide,
                key,
            });
        }
    }
    entries
}

/// `%ProgramFiles%` kabi o'zgaruvchilarni qiymatiga almashtiradi.
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%') {
            Some((name, tail)) if std::env::var(name).is_ok() => {
                out.push_str(&std::env::var(name).unwrap_or_default());
                rest = tail;
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// Joriy foydalanuvchining shu oiladagi paketlarini o'chiradi. Birortasi
/// topilgan bo'lsa, `true`.
fn remove_packages(families: &[String]) -> Result<bool, String> {
    if families.is_empty() {
        return Ok(false);
    }
    let families = families.to_vec();
    let work = move || -> ::windows::core::Result<bool> {
        let manager = PackageManager::new()?;
        let mut found = false;
        for family in families {
            let packages = manager.FindPackagesByUserSecurityIdPackageFamilyName(
                &HSTRING::new(),
                &HSTRING::from(family),
            )?;
            for package in packages {
                found = true;
                let name = package.Id()?.FullName()?;
                manager
                    .RemovePackageAsync(&name)?
                    .join()?
                    .ExtendedErrorCode()?
                    .ok()?;
            }
        }
        Ok(found)
    };
    // WinRT o'z oqimini talab qiladi: STA bilan aralashmasin.
    std::thread::spawn(work)
        .join()
        .map_err(|_| unfinished())?
        .map_err(|error| {
            let code = error.code().0 as u32;
            trf!(
                "Windows paketni o'chirmadi (0x{code:08X})",
                "Windows не удалила пакет (0x{code:08X})",
                "Windows did not remove the package (0x{code:08X})",
            )
        })
}

/// Ilovaning o'zi joylagan portativ dastur: papka, yorliq va yozuv.
fn remove_portable(target: &Target<'_>, key: &str) -> Outcome {
    let folder = program_folder(target.id);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|_| unfinished())?;
    }
    if let Some(shortcut) = shortcut(target)
        && shortcut.exists()
    {
        fs::remove_file(&shortcut).map_err(|_| unfinished())?;
    }
    CURRENT_USER.remove_tree(key).map_err(|_| unfinished())?;
    Ok(Done::Installed)
}

// --- Portativ dasturlar -----------------------------------------------------

fn file_stem(target: &Target<'_>) -> String {
    let name: String = target
        .name
        .chars()
        .filter(|c| !r#"<>:"/\|?*%"#.contains(*c) && !c.is_control())
        .collect();
    let name = name.trim().trim_end_matches('.').to_owned();
    if name.is_empty() {
        safe_name(target.id)
    } else {
        name
    }
}

/// Oldingi nusxasi o'rniga bo'sh papka.
fn fresh_folder(target: &Target<'_>) -> Result<PathBuf, String> {
    let folder = program_folder(target.id);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|_| {
            tr!(
                "dastur hozir ochiq. Uni yopib, qayta urining",
                "программа сейчас открыта. Закройте её и повторите",
                "the app is open. Close it and try again"
            )
            .to_owned()
        })?;
    }
    fs::create_dir_all(&folder).map_err(|e| {
        trf!(
            "papka yaratib bo'lmadi: {e}",
            "не удалось создать папку: {e}",
            "could not create a folder: {e}"
        )
    })?;
    Ok(folder)
}

fn inner(folder: &Path, inside: &str, hint: &str) -> Result<PathBuf, String> {
    if inside.is_empty() {
        let mut files = Vec::new();
        list_files(folder, folder, &mut files);
        return main_program(&files, hint)
            .map(|file| folder.join(file))
            .ok_or_else(|| {
                tr!(
                    "arxiv ichida dastur topilmadi",
                    "в архиве не найдена программа",
                    "no app was found in the archive"
                )
                .to_owned()
            });
    }
    let relative = Path::new(inside);
    let plain = relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    let path = folder.join(relative);
    if plain && path.is_file() {
        Ok(path)
    } else {
        Err(tr!(
            "arxiv ichida dastur topilmadi",
            "в архиве не найдена программа",
            "no app was found in the archive"
        )
        .to_owned())
    }
}

fn list_files(root: &Path, folder: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        // Havolalar bo'ylab yurilmaydi.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => list_files(root, &path, files),
            Ok(kind) if kind.is_file() => {
                files.extend(
                    path.strip_prefix(root)
                        .ok()
                        .map(|p| p.to_string_lossy().into_owned()),
                );
            }
            _ => {}
        }
    }
}

/// Portativ dasturning Start menyusidagi yorlig'i.
fn shortcut(target: &Target<'_>) -> Option<PathBuf> {
    let menu =
        PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Start Menu\Programs");
    Some(menu.join(format!("{}.lnk", file_stem(target))))
}

/// Start menyusiga yorliq va "O'rnatilgan dasturlar" ro'yxatiga yozuv
/// qo'shadi: u yerdan o'chirish ham mumkin.
fn register(target: &Target<'_>, folder: &Path, program: &Path) -> Outcome {
    let shortcut = shortcut(target).ok_or(tr!(
        "Start menyusi topilmadi",
        "меню «Пуск» не найдено",
        "the Start menu was not found"
    ))?;
    fs::create_dir_all(shortcut.parent().unwrap_or(folder))
        .map_err(|e| e.to_string())
        .and_then(|()| link(&shortcut, program).map_err(|e| e.message()))
        .map_err(|e| {
            trf!(
                "Start menyusiga qo'shib bo'lmadi: {e}",
                "не удалось добавить в меню «Пуск»: {e}",
                "could not add it to the Start menu: {e}"
            )
        })?;

    let key = format!("{UNINSTALL}\\{}{PORTABLE_SUFFIX}", target.id);
    let remove = format!(
        "cmd.exe /c \"rmdir /s /q \"{}\" & del /q \"{}\" & reg delete \"HKCU\\{key}\" /f\"",
        folder.display(),
        shortcut.display()
    );
    let write = || -> windows_registry::Result<()> {
        let key = CURRENT_USER.create(&key)?;
        key.set_string("DisplayName", target.name)?;
        key.set_string("DisplayVersion", target.version)?;
        key.set_string("Publisher", target.publisher)?;
        key.set_string("DisplayIcon", program.to_string_lossy().as_ref())?;
        key.set_string("InstallLocation", folder.to_string_lossy().as_ref())?;
        key.set_string("UninstallString", &remove)?;
        key.set_u32("NoModify", 1)?;
        key.set_u32("NoRepair", 1)
    };
    write().map_err(|e| {
        trf!(
            "dasturni ro'yxatga yozib bo'lmadi: {e}",
            "не удалось зарегистрировать программу: {e}",
            "could not register the app: {e}"
        )
    })?;
    Ok(Done::Installed)
}

/// `.lnk` yorlig'ini yaratadi.
fn link(shortcut: &Path, program: &Path) -> ::windows::core::Result<()> {
    let _com = Com::open();
    let folder = program.parent().unwrap_or(program);
    // SAFETY: COM shu oqimda ochiq, satrlar chaqiruvlar oxirigacha yashaydi.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        link.SetWorkingDirectory(&HSTRING::from(folder))?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(shortcut), true)
    }
}

// --- Start menyusi ----------------------------------------------------------

pub(super) fn start_apps() -> Vec<StartApp> {
    list_apps()
        .inspect_err(|e| log::warn!("Start menyusini o'qib bo'lmadi: {e}"))
        .unwrap_or_default()
}

/// `shell:AppsFolder`: Start'dagi oddiy va Store dasturlarining hammasi.
fn list_apps() -> ::windows::core::Result<Vec<StartApp>> {
    let _com = Com::open();
    let mut apps = Vec::new();
    // SAFETY: COM shu oqimda ochiq; `text` olgan satr shu zahoti
    // ko'chiriladi va bir marta bo'shatiladi.
    unsafe {
        let text = |item: &IShellItem, kind| -> ::windows::core::Result<String> {
            let raw = item.GetDisplayName(kind)?;
            let text = String::from_utf16_lossy(raw.as_wide());
            CoTaskMemFree(Some(raw.as_ptr().cast()));
            Ok(text)
        };
        let folder: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            // Oxirida `S_FALSE` va bo'sh element keladi.
            items.Next(&mut next, None)?;
            let [Some(item)] = next else { break };
            if let (Ok(name), Ok(id)) = (
                text(&item, SIGDN_NORMALDISPLAY),
                text(&item, SIGDN_PARENTRELATIVEPARSING),
            ) {
                apps.push(StartApp { name, id });
            }
        }
    }
    Ok(apps)
}

pub(super) fn open(id: &str) {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let opened = Command::new(PathBuf::from(root).join("explorer.exe"))
        .arg(format!(r"shell:AppsFolder\{id}"))
        .spawn();
    if let Err(error) = opened {
        log::error!("dasturni ochib bo'lmadi: {error}");
    }
}
