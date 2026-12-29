//! Arxivlarni ochish. Papkadan tashqariga chiqadigan yo'llar rad etiladi:
//! begona arxiv `../../` bilan boshqa fayllarni almashtirib qo'yishi mumkin.

use std::{
    fs::File,
    path::{Component, Path},
};

use super::plan::Format;

pub(super) fn extract(format: Format, file: &Path, folder: &Path) -> Result<(), String> {
    match format {
        // `zip` yo'llarni o'zi tekshiradi.
        Format::Zip => File::open(file)
            .map_err(|e| e.to_string())
            .and_then(|file| zip::ZipArchive::new(file).map_err(|e| e.to_string()))
            .and_then(|mut archive| archive.extract(folder).map_err(|e| e.to_string())),
        Format::SevenZip => File::open(file)
            .map_err(|e| e.to_string())
            .and_then(|file| extract_7z(file, folder)),
    }
    .map_err(|e| {
        trf!(
            "arxivni ochib bo'lmadi: {e}",
            "не удалось распаковать архив: {e}",
            "could not unpack the archive: {e}"
        )
    })
}

fn extract_7z(file: File, folder: &Path) -> Result<(), String> {
    sevenz_rust2::decompress_with_extract_fn(file, folder, |entry, reader, path| {
        if !inside(entry.name()) {
            return Err(sevenz_rust2::Error::Other(
                tr!(
                    "arxivda xavfli yo'l bor",
                    "в архиве опасный путь",
                    "the archive has an unsafe path"
                )
                .into(),
            ));
        }
        sevenz_rust2::default_entry_extract_fn(entry, reader, path)
    })
    .map_err(|e| e.to_string())
}

fn inside(name: &str) -> bool {
    !name.contains(':')
        && Path::new(&name.replace('\\', "/"))
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

#[cfg(test)]
mod tests {
    #[test]
    fn paths_that_leave_the_folder_are_refused() {
        for name in [
            "../a.exe",
            "a/../../b",
            "..\\a",
            "/etc/x",
            "C:\\x.exe",
            "C:x",
        ] {
            assert!(!super::inside(name), "{name}");
        }
        assert!(super::inside("vlc-3.0.24/plugins/x.dll"));
    }
}
