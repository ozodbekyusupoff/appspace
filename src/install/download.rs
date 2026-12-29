//! O'rnatuvchi faylni yuklash: foiz, bekor qilish va xeshni tekshirish.

use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use sha2::{Digest, Sha256, Sha512};

use super::{
    Stage,
    plan::{Hash, STOPPED},
};
use crate::catalog::http;

/// Shu vaqt ichida bitta ham bayt kelmasa, ulanish uzilgan deb qaraladi.
const STALL: Duration = Duration::from_secs(45);

enum Piece {
    Total(Option<u64>),
    Bytes(Vec<u8>),
    End,
    Failed(String),
}

/// Faylni `path` ga yuklaydi. Xeshi mos kelmagan fayl o'chiriladi va xato
/// qaytadi.
pub(super) fn download(
    url: &str,
    hash: &Hash,
    path: &Path,
    stage: &dyn Fn(Stage),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let result = fetch(url, hash, path, stage, cancel);
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

fn fetch(
    url: &str,
    hash: &Hash,
    path: &Path,
    stage: &dyn Fn(Stage),
    cancel: &AtomicBool,
) -> Result<(), String> {
    stage(Stage::Downloading {
        done: 0,
        total: None,
    });
    // O'qish alohida oqimda: to'xtab qolgan ulanish bekor qilishni to'smaydi.
    let (sender, pieces) = mpsc::sync_channel(16);
    let address = url.to_owned();
    std::thread::spawn(move || {
        let (total, mut body) = match http::open(&address) {
            Ok(opened) => opened,
            Err(error) => {
                let _ = sender.send(Piece::Failed(error));
                return;
            }
        };
        if sender.send(Piece::Total(total)).is_err() {
            return;
        }
        loop {
            let mut buffer = vec![0; 128 * 1024];
            let piece = match body.read(&mut buffer) {
                Ok(0) => Piece::End,
                Ok(length) => {
                    buffer.truncate(length);
                    Piece::Bytes(buffer)
                }
                Err(error) => Piece::Failed(trf!(
                    "yuklash uzilib qoldi: {error}",
                    "загрузка прервалась: {error}",
                    "the download was interrupted: {error}"
                )),
            };
            let last = !matches!(piece, Piece::Bytes(_));
            if sender.send(piece).is_err() || last {
                return;
            }
        }
    });

    let save = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::StorageFull => tr!(
            "diskda joy yetarli emas",
            "недостаточно места на диске",
            "there is not enough disk space"
        )
        .to_owned(),
        _ => trf!(
            "faylni saqlab bo'lmadi: {e}",
            "не удалось сохранить файл: {e}",
            "could not save the file: {e}"
        ),
    };
    let mut file = File::create(path).map_err(save)?;
    let (mut sha256, mut sha512) = (Sha256::new(), Sha512::new());
    let (mut done, mut total, mut shown) = (0_u64, None, 0);
    let mut waited = Duration::ZERO;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(STOPPED.to_owned());
        }
        let tick = Duration::from_millis(200);
        match pieces.recv_timeout(tick) {
            Ok(Piece::Total(size)) => total = size,
            Ok(Piece::Bytes(bytes)) => {
                match hash {
                    Hash::Sha256(_) => sha256.update(&bytes),
                    Hash::Sha512(_) => sha512.update(&bytes),
                    Hash::None => {}
                }
                file.write_all(&bytes).map_err(save)?;
                done += bytes.len() as u64;
                // Har yarim foizda bir: interfeys ortiqcha yangilanmaydi.
                let step = total.map_or(done >> 20, |total| done * 200 / total.max(1));
                if step != shown {
                    shown = step;
                    stage(Stage::Downloading { done, total });
                }
            }
            Ok(Piece::End) => break,
            Ok(Piece::Failed(error)) => return Err(error),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                waited += tick;
                if waited >= STALL {
                    return Err(tr!(
                        "server javob bermay qoldi. Qayta urining",
                        "сервер перестал отвечать. Повторите попытку",
                        "the server stopped replying. Try again"
                    )
                    .to_owned());
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(tr!(
                    "yuklash uzilib qoldi",
                    "загрузка прервалась",
                    "the download was interrupted"
                )
                .to_owned());
            }
        }
        waited = Duration::ZERO;
    }
    file.flush().map_err(save)?;
    if total.is_some_and(|total| done < total) {
        return Err(tr!(
            "fayl to'liq yuklanmadi. Qayta urining",
            "файл загружен не полностью. Повторите попытку",
            "the file did not download fully. Try again"
        )
        .to_owned());
    }
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let same = match hash {
        Hash::Sha256(expected) => hex(&sha256.finalize()) == *expected,
        Hash::Sha512(expected) => hex(&sha512.finalize()) == *expected,
        Hash::None => true,
    };
    if !same {
        return Err(tr!(
            "yuklangan fayl nashriyot e'lon qilganidan farq qiladi, xavfsizlik uchun o'rnatilmadi",
            "загруженный файл отличается от опубликованного издателем, поэтому не установлен",
            "the file differs from what the publisher announced, so it was not installed",
        )
        .to_owned());
    }
    Ok(())
}
