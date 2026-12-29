//! O'chirish: Windows'ning "O'rnatilgan dasturlar" ro'yxatidan kerakli
//! yozuvni topish va uni jim rejimda qanday o'chirishni hal qilish.
//! Tizimga tegmaydi, shuning uchun istalgan joyda sinaladi.

use super::plan::{Action, INNO, MSI, NSIS, detect};

/// Ro'yxatdagi bitta dastur.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Entry {
    pub key: String,
    pub name: String,
    pub command: String,
    pub quiet_command: String,
    /// Windows Installer orqali o'rnatilgan.
    pub msi: bool,
    /// Barcha foydalanuvchilar uchun: administrator huquqi kerak.
    pub machine_wide: bool,
    /// Boshqa dasturning yashirin qismi.
    pub hidden: bool,
}

/// O'chirish buyrug'i.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Removal {
    pub program: String,
    pub arguments: String,
    /// `false`: o'chiruvchining o'z oynasi ochiladi, javobni odam beradi.
    pub silent: bool,
}

/// Dasturga tegishli yozuv. Avval aniq mahsulot kodi, keyin nomi bo'yicha;
/// nomi bir nechta har xil dasturga mos kelsa, hech biriga tegilmaydi.
pub(super) fn find<'a>(
    entries: &'a [Entry],
    codes: &[String],
    name: &str,
) -> Result<&'a Entry, String> {
    let usable = |e: &&Entry| !e.command.is_empty() || !e.quiet_command.is_empty() || e.msi;
    let mut known: Vec<&Entry> = entries
        .iter()
        .filter(usable)
        .filter(|e| codes.iter().any(|code| code.eq_ignore_ascii_case(&e.key)))
        .collect();
    known.sort_by_key(|e| e.hidden);
    if let Some(entry) = known.first() {
        return Ok(entry);
    }
    let named: Vec<&Entry> = entries
        .iter()
        .filter(usable)
        .filter(|e| !e.hidden && same_program(&e.name, name))
        .collect();
    match named.as_slice() {
        [] => Err(tr!(
            "dastur Windows ro'yxatidan topilmadi. Uni Windows sozlamalaridagi \"Ilovalar\" bo'limidan o'chiring",
            "программа не найдена в списке Windows. Удалите её в параметрах Windows, раздел «Приложения»",
            "the app is not in the Windows list. Remove it in Windows Settings, under Apps",
        )
        .to_owned()),
        [first, rest @ ..] if rest.iter().all(|e| e.key == first.key) => Ok(first),
        _ => Err(tr!(
            "bir nechta versiyasi topildi. Keraklisini Windows sozlamalaridagi \"Ilovalar\" bo'limidan o'chiring",
            "найдено несколько версий. Удалите нужную в параметрах Windows, раздел «Приложения»",
            "several versions were found. Remove the one you want in Windows Settings, under Apps",
        )
        .to_owned()),
    }
}

/// "7-Zip 26.06 (x64)" va "7-Zip" bir dastur, "Python 3.13" va "Python 3.14"
/// esa boshqa-boshqa.
fn same_program(display: &str, name: &str) -> bool {
    let (display_words, display_versions) = split_name(display);
    let (words, versions) = split_name(name);
    !words.is_empty()
        // "Sumatra PDF" va "SumatraPDF" ham bir nom.
        && display_words.concat() == words.concat()
        && versions.iter().all(|v| {
            display_versions
                .iter()
                .any(|d| d == v || d.starts_with(&format!("{v}.")))
        })
}

/// Nomni so'zlar va versiyalarga ajratadi; qavs ichi va bitlik tashlanadi.
fn split_name(name: &str) -> (Vec<String>, Vec<String>) {
    let mut plain = String::new();
    let mut depth = 0_u32;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let (mut words, mut versions) = (Vec::new(), Vec::new());
    for word in plain.split_whitespace() {
        let word = word.to_lowercase();
        let number = word.strip_prefix('v').unwrap_or(&word);
        if number.starts_with(|c: char| c.is_ascii_digit())
            && number.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            versions.push(number.to_owned());
        } else if !matches!(
            word.as_str(),
            "-" | "version" | "x64" | "x86" | "arm64" | "64-bit" | "32-bit" | "64bit" | "32bit"
        ) {
            words.push(word);
        }
    }
    (words, versions)
}

/// Yozuvni qanday o'chirish. `read`: o'chiruvchi faylning boshini beradi,
/// turini aniqlash uchun.
pub(super) fn removal(entry: &Entry, read: impl Fn(&str) -> Vec<u8>) -> Option<Removal> {
    if let Some(code) = msi_code(entry) {
        return Some(Removal {
            program: "msiexec.exe".to_owned(),
            arguments: format!("/x {code} {MSI}"),
            silent: true,
        });
    }
    if let Some((program, arguments)) = split_command(&entry.quiet_command) {
        return Some(Removal {
            program,
            arguments,
            silent: true,
        });
    }
    let (program, arguments) = split_command(&entry.command)?;
    let file = program
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let quiet = if file.starts_with("unins0") {
        // Inno Setup'ning o'chiruvchisi doim shunday nomlanadi.
        INNO.trim_start_matches("/SP- ")
    } else {
        match detect(&read(&program), "uninstall.exe") {
            Action::Run { arguments } if arguments == NSIS => NSIS,
            _ => "",
        }
    };
    let ready = quiet.is_empty() || arguments.split(' ').any(|a| a.eq_ignore_ascii_case(quiet));
    Some(Removal {
        program,
        silent: !quiet.is_empty(),
        arguments: if ready {
            arguments
        } else {
            format!("{arguments} {quiet}").trim().to_owned()
        },
    })
}

/// Windows Installer mahsulotining kodi: `{8-4-4-4-12}`.
fn msi_code(entry: &Entry) -> Option<&str> {
    let code = |text: &'_ str| -> Option<(usize, usize)> {
        let from = text.find('{')?;
        let to = from + text[from..].find('}')? + 1;
        (to - from == 38
            && text[from + 1..to - 1]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || b == b'-'))
        .then_some((from, to))
    };
    if entry.msi {
        return code(&entry.key).map(|(from, to)| &entry.key[from..to]);
    }
    let program = split_command(&entry.command)?.0.to_lowercase();
    if !program.ends_with("msiexec.exe") {
        return None;
    }
    code(&entry.command).map(|(from, to)| &entry.command[from..to])
}

/// Buyruqni dastur va argumentlarga ajratadi. Qo'shtirnoqsiz yo'lda bo'sh
/// joy bo'lishi mumkin: `.exe` gacha dastur deb olinadi.
fn split_command(command: &str) -> Option<(String, String)> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        let (program, arguments) = rest.split_once('"')?;
        return (!program.is_empty()).then(|| (program.to_owned(), arguments.trim().to_owned()));
    }
    let lower = command.to_ascii_lowercase();
    let end = lower
        .match_indices(".exe")
        .map(|(at, found)| at + found.len())
        .find(|end| command[*end..].is_empty() || command[*end..].starts_with([' ', ',']))?;
    Some((command[..end].to_owned(), command[end..].trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, name: &str, command: &str) -> Entry {
        Entry {
            key: key.to_owned(),
            name: name.to_owned(),
            command: command.to_owned(),
            ..Entry::default()
        }
    }

    #[test]
    fn versions_and_bitness_are_ignored_but_other_programs_are_not_touched() {
        assert!(same_program("7-Zip 26.06 (x64)", "7-Zip"));
        assert!(same_program(
            "Mozilla Firefox (x64 en-US)",
            "Mozilla Firefox (en-US)"
        ));
        assert!(same_program("Notepad++ (64-bit x64)", "Notepad++"));
        assert!(same_program("SumatraPDF", "Sumatra PDF (Install)"));
        assert!(same_program("Python 3.14.11 (64-bit)", "Python 3.14"));
        assert!(!same_program("Python 3.13.2 (64-bit)", "Python 3.14"));
        assert!(!same_program("Python 3.1.4", "Python 3.14"));
        assert!(!same_program("Telegram Desktop Beta", "Telegram Desktop"));
        assert!(!same_program("26.06", "7-Zip"));
    }

    #[test]
    fn the_product_code_wins_and_ambiguous_names_are_refused() {
        let list = [
            entry("vlc media player", "VLC media player", "a.exe"),
            entry("Blender1", "blender 4.2", "b.exe"),
            entry("Blender2", "blender 5.3", "c.exe"),
        ];
        let codes = ["VLC Media Player".to_owned()];
        assert_eq!(find(&list, &codes, "boshqa nom").unwrap().command, "a.exe");
        assert!(
            find(&list, &[], "blender")
                .unwrap_err()
                .contains("bir nechta")
        );
        assert!(find(&list, &[], "GIMP").unwrap_err().contains("topilmadi"));
    }

    #[test]
    fn commands_are_split_and_made_silent() {
        let guid = "{23170F69-40C1-2702-2600-000001000000}";
        let run = |entry: &Entry, head: &'static [u8]| removal(entry, |_| head.to_vec()).unwrap();

        let msi = run(&entry(guid, "X", &format!("MsiExec.exe /I{guid}")), b"");
        assert_eq!(msi.arguments, format!("/x {guid} /quiet /norestart"));

        let inno = run(
            &entry("x", "X", r#""C:\Program Files\X\unins000.exe""#),
            b"",
        );
        assert_eq!(inno.program, r"C:\Program Files\X\unins000.exe");
        assert_eq!(inno.arguments, "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART");

        let nsis = run(
            &entry("x", "X", r"C:\Program Files\X\uninstall.exe"),
            b"NullsoftInst",
        );
        assert_eq!(
            (nsis.program.as_str(), nsis.arguments.as_str()),
            (r"C:\Program Files\X\uninstall.exe", "/S")
        );

        let own = run(&entry("x", "X", r#""C:\X\setup.exe" --uninstall"#), b"MZ");
        assert_eq!((own.arguments.as_str(), own.silent), ("--uninstall", false));

        let mut quiet = entry("x", "X", r"C:\X\un.exe");
        quiet.quiet_command = r#""C:\X\un.exe" /q"#.to_owned();
        assert_eq!(run(&quiet, b"").arguments, "/q");
        assert_eq!(
            removal(&entry("x", "X", "rundll32 abc"), |_| Vec::new()),
            None
        );
    }
}
