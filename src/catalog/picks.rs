//! Bosh sahifa va bo'limlar uchun tanlangan dasturlar.

use super::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Browsers,
    Chat,
    Work,
    Media,
    Create,
    Games,
    Code,
    Tools,
}

impl Category {
    pub const ALL: [Self; 8] = [
        Self::Browsers,
        Self::Chat,
        Self::Work,
        Self::Media,
        Self::Create,
        Self::Games,
        Self::Code,
        Self::Tools,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Browsers => tr!("Brauzerlar", "Браузеры", "Browsers"),
            Self::Chat => tr!("Muloqot", "Общение", "Social"),
            Self::Work => tr!("Ish va hujjat", "Работа и документы", "Work"),
            Self::Media => tr!("Musiqa va video", "Музыка и видео", "Music & Video"),
            Self::Create => tr!("Ijod", "Творчество", "Create"),
            Self::Games => tr!("O'yinlar", "Игры", "Games"),
            Self::Code => tr!("Dasturlash", "Разработка", "Develop"),
            Self::Tools => tr!("Vositalar", "Утилиты", "Utilities"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Pick {
    pub source: Source,
    pub id: &'static str,
    /// Store dasturlari uchun: ularning nomi winget indeksida yo'q.
    pub name: &'static str,
    pub category: Category,
    /// O'zbekcha, ruscha, inglizcha.
    pub tagline: [&'static str; 3],
}

const fn app(category: Category, id: &'static str, tagline: [&'static str; 3]) -> Pick {
    Pick {
        source: Source::Winget,
        id,
        name: "",
        category,
        tagline,
    }
}

const fn store(
    category: Category,
    id: &'static str,
    name: &'static str,
    tagline: [&'static str; 3],
) -> Pick {
    Pick {
        source: Source::Store,
        id,
        name,
        category,
        tagline,
    }
}

/// Bosh sahifadagi katta kartalar: `(ID, sarlavha)`.
pub const FEATURED: &[(&str, [&str; 3])] = &[
    (
        "Telegram.TelegramDesktop",
        [
            "Do'stlar bilan doim aloqada",
            "Всегда на связи с друзьями",
            "Stay close to your friends",
        ],
    ),
    (
        "VideoLAN.VLC",
        [
            "Istalgan videoni ochadi",
            "Откроет любое видео",
            "Plays any video",
        ],
    ),
];

/// "Eng mashhurlari".
pub const POPULAR: &[&str] = &[
    "Google.Chrome",
    "9NKSQGP7F2NH",
    "7zip.7zip",
    "AnyDesk.AnyDesk",
    "Zoom.Zoom",
    "RARLab.WinRAR",
    "Spotify.Spotify",
    "Microsoft.VisualStudioCode",
];

use Category::{Browsers, Chat, Code, Create, Games, Media, Tools, Work};

pub const PICKS: &[Pick] = &[
    app(
        Browsers,
        "Google.Chrome",
        [
            "Google'ning tezkor brauzeri",
            "Быстрый браузер Google",
            "Google's fast browser",
        ],
    ),
    app(
        Browsers,
        "Mozilla.Firefox",
        [
            "Erkin va maxfiy brauzer",
            "Свободный и приватный браузер",
            "Free and private browser",
        ],
    ),
    app(
        Browsers,
        "Yandex.Browser",
        [
            "Tarjimonli brauzer",
            "Браузер с переводчиком",
            "Browser with a translator",
        ],
    ),
    app(
        Browsers,
        "Brave.Brave",
        [
            "Reklamasiz brauzer",
            "Браузер без рекламы",
            "Browser without ads",
        ],
    ),
    app(
        Browsers,
        "Opera.Opera",
        ["VPN'li brauzer", "Браузер с VPN", "Browser with a VPN"],
    ),
    app(
        Browsers,
        "Microsoft.Edge",
        [
            "Microsoft brauzeri",
            "Браузер Microsoft",
            "Microsoft's browser",
        ],
    ),
    app(
        Chat,
        "Telegram.TelegramDesktop",
        ["Tezkor messenjer", "Быстрый мессенджер", "Fast messenger"],
    ),
    store(
        Chat,
        "9NKSQGP7F2NH",
        "WhatsApp",
        [
            "Xabar va qo'ng'iroqlar",
            "Сообщения и звонки",
            "Messages and calls",
        ],
    ),
    app(
        Chat,
        "Zoom.Zoom",
        ["Video uchrashuvlar", "Видеовстречи", "Video meetings"],
    ),
    app(
        Chat,
        "Discord.Discord",
        [
            "O'yinchilar uchun suhbat",
            "Чат для игроков",
            "Chat for gamers",
        ],
    ),
    app(
        Chat,
        "Rakuten.Viber",
        ["Bepul qo'ng'iroqlar", "Бесплатные звонки", "Free calls"],
    ),
    app(
        Chat,
        "Microsoft.Teams",
        ["Jamoaviy ish", "Командная работа", "Teamwork"],
    ),
    app(
        Chat,
        "SlackTechnologies.Slack",
        ["Ish yozishmalari", "Рабочая переписка", "Work chat"],
    ),
    app(
        Chat,
        "OpenWhisperSystems.Signal",
        [
            "Himoyalangan messenjer",
            "Защищённый мессенджер",
            "Secure messenger",
        ],
    ),
    app(
        Work,
        "TheDocumentFoundation.LibreOffice",
        [
            "Bepul ofis to'plami",
            "Бесплатный офисный пакет",
            "Free office suite",
        ],
    ),
    app(
        Work,
        "ONLYOFFICE.DesktopEditors",
        [
            "Word va Excel fayllari uchun",
            "Для файлов Word и Excel",
            "For Word and Excel files",
        ],
    ),
    app(
        Work,
        "Adobe.Acrobat.Reader.64-bit",
        ["PDF o'qish", "Чтение PDF", "PDF reader"],
    ),
    app(
        Work,
        "Foxit.FoxitReader",
        [
            "Yengil PDF dasturi",
            "Лёгкая программа для PDF",
            "Light PDF app",
        ],
    ),
    app(
        Work,
        "Notion.Notion",
        ["Qaydlar va rejalar", "Заметки и планы", "Notes and plans"],
    ),
    app(
        Work,
        "Obsidian.Obsidian",
        [
            "Shaxsiy bilimlar bazasi",
            "Личная база знаний",
            "Personal knowledge base",
        ],
    ),
    app(
        Work,
        "Google.GoogleDrive",
        ["Bulutdagi fayllar", "Файлы в облаке", "Files in the cloud"],
    ),
    app(
        Work,
        "SumatraPDF.SumatraPDF",
        [
            "Eng yengil PDF dasturi",
            "Самая лёгкая программа для PDF",
            "The lightest PDF app",
        ],
    ),
    app(
        Media,
        "VideoLAN.VLC",
        [
            "Universal pleyer",
            "Универсальный плеер",
            "Plays everything",
        ],
    ),
    app(
        Media,
        "Spotify.Spotify",
        [
            "Musiqa va podkastlar",
            "Музыка и подкасты",
            "Music and podcasts",
        ],
    ),
    app(
        Media,
        "Daum.PotPlayer",
        [
            "Kuchli video pleyer",
            "Мощный видеоплеер",
            "Powerful video player",
        ],
    ),
    app(
        Media,
        "CodecGuide.K-LiteCodecPack.Standard",
        [
            "Video kodeklar to'plami",
            "Набор видеокодеков",
            "Video codec pack",
        ],
    ),
    app(
        Media,
        "HandBrake.HandBrake",
        [
            "Video formatini o'zgartirish",
            "Конвертер видео",
            "Video converter",
        ],
    ),
    app(
        Media,
        "PeterPawlowski.foobar2000",
        ["Musiqa pleyeri", "Музыкальный плеер", "Music player"],
    ),
    app(
        Create,
        "OBSProject.OBSStudio",
        [
            "Ekran yozish va strim",
            "Запись экрана и стримы",
            "Screen recording and streaming",
        ],
    ),
    app(
        Create,
        "GIMP.GIMP.3",
        ["Rasm tahrirlash", "Редактор изображений", "Photo editor"],
    ),
    app(
        Create,
        "KDE.Krita",
        [
            "Raqamli rasm chizish",
            "Цифровое рисование",
            "Digital painting",
        ],
    ),
    app(
        Create,
        "BlenderFoundation.Blender",
        ["3D grafika", "3D-графика", "3D graphics"],
    ),
    app(
        Create,
        "Inkscape.Inkscape",
        ["Vektor grafika", "Векторная графика", "Vector graphics"],
    ),
    app(
        Create,
        "Audacity.Audacity",
        ["Ovoz tahrirlash", "Аудиоредактор", "Audio editor"],
    ),
    app(
        Create,
        "KDE.Kdenlive",
        ["Video montaj", "Видеомонтаж", "Video editor"],
    ),
    app(
        Create,
        "Figma.Figma",
        [
            "Interfeys dizayni",
            "Дизайн интерфейсов",
            "Interface design",
        ],
    ),
    app(
        Games,
        "Valve.Steam",
        ["O'yinlar do'koni", "Магазин игр", "Game store"],
    ),
    app(
        Games,
        "EpicGames.EpicGamesLauncher",
        ["Epic o'yinlari", "Игры Epic", "Epic's games"],
    ),
    app(
        Games,
        "Mojang.MinecraftLauncher",
        ["Minecraft", "Minecraft", "Minecraft"],
    ),
    app(
        Games,
        "ElectronicArts.EADesktop",
        ["EA o'yinlari", "Игры EA", "EA's games"],
    ),
    app(
        Games,
        "Ubisoft.Connect",
        ["Ubisoft o'yinlari", "Игры Ubisoft", "Ubisoft's games"],
    ),
    app(
        Code,
        "Microsoft.VisualStudioCode",
        ["Kod muharriri", "Редактор кода", "Code editor"],
    ),
    app(
        Code,
        "Anysphere.Cursor",
        ["AI kod muharriri", "Редактор кода с ИИ", "AI code editor"],
    ),
    app(
        Code,
        "Git.Git",
        [
            "Versiyalarni boshqarish",
            "Контроль версий",
            "Version control",
        ],
    ),
    app(
        Code,
        "Python.Python.3.14",
        ["Python tili", "Язык Python", "The Python language"],
    ),
    app(
        Code,
        "OpenJS.NodeJS.LTS",
        [
            "JavaScript muhiti",
            "Среда JavaScript",
            "JavaScript runtime",
        ],
    ),
    app(
        Code,
        "Notepad++.Notepad++",
        [
            "Matn va kod muharriri",
            "Редактор текста и кода",
            "Text and code editor",
        ],
    ),
    app(
        Code,
        "Google.AndroidStudio",
        [
            "Android ilovalar yaratish",
            "Создание приложений Android",
            "Build Android apps",
        ],
    ),
    app(
        Code,
        "Docker.DockerDesktop",
        ["Konteynerlar", "Контейнеры", "Containers"],
    ),
    app(
        Code,
        "Postman.Postman",
        ["API sinash", "Проверка API", "API testing"],
    ),
    app(
        Code,
        "GitHub.GitHubDesktop",
        ["GitHub mijozi", "Клиент GitHub", "GitHub client"],
    ),
    app(
        Tools,
        "7zip.7zip",
        ["Arxivlash", "Архиватор", "File archiver"],
    ),
    app(
        Tools,
        "RARLab.WinRAR",
        [
            "RAR va ZIP arxivlar",
            "Архивы RAR и ZIP",
            "RAR and ZIP archives",
        ],
    ),
    app(
        Tools,
        "AnyDesk.AnyDesk",
        [
            "Masofadan boshqarish",
            "Удалённое управление",
            "Remote control",
        ],
    ),
    app(
        Tools,
        "TeamViewer.TeamViewer",
        ["Masofadan yordam", "Удалённая помощь", "Remote support"],
    ),
    app(
        Tools,
        "qBittorrent.qBittorrent",
        ["Torrent yuklash", "Загрузка торрентов", "Torrent downloads"],
    ),
    app(
        Tools,
        "Microsoft.PowerToys",
        [
            "Windows uchun qulayliklar",
            "Удобства для Windows",
            "Extras for Windows",
        ],
    ),
    app(
        Tools,
        "ShareX.ShareX",
        ["Skrinshot olish", "Снимки экрана", "Screenshots"],
    ),
    app(
        Tools,
        "voidtools.Everything",
        [
            "Fayllarni tez topish",
            "Быстрый поиск файлов",
            "Instant file search",
        ],
    ),
    app(
        Tools,
        "Rufus.Rufus",
        [
            "Yuklanuvchi fleshka",
            "Загрузочная флешка",
            "Bootable USB drives",
        ],
    ),
    app(
        Tools,
        "CPUID.CPU-Z",
        [
            "Kompyuter haqida ma'lumot",
            "Сведения о компьютере",
            "Computer information",
        ],
    ),
    app(
        Tools,
        "CrystalDewWorld.CrystalDiskInfo",
        ["Disk holati", "Состояние диска", "Disk health"],
    ),
    app(
        Tools,
        "RevoUninstaller.RevoUninstaller",
        [
            "Dasturlarni tozalab o'chirish",
            "Полное удаление программ",
            "Clean uninstalling",
        ],
    ),
    app(
        Tools,
        "Malwarebytes.Malwarebytes",
        [
            "Viruslarga qarshi",
            "Защита от вирусов",
            "Malware protection",
        ],
    ),
    app(
        Tools,
        "Cloudflare.Warp",
        ["Xavfsiz internet", "Безопасный интернет", "Safer internet"],
    ),
];
