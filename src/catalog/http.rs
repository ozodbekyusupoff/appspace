//! HTTP so'rovlar: Windows'da tizimning TLS'i va sertifikatlari bilan.

use std::{io::Read, sync::LazyLock, time::Duration};

use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

const LIMIT: u64 = 64 * 1024 * 1024;

fn agent(whole: Option<Duration>) -> Agent {
    Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(40)))
        .timeout_global(whole)
        .user_agent(concat!("appspace/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

static API: LazyLock<Agent> = LazyLock::new(|| agent(Some(Duration::from_secs(60))));
/// Katta fayllar uchun: umumiy vaqt cheklanmaydi.
static FILES: LazyLock<Agent> = LazyLock::new(|| agent(None));

pub(crate) fn get(url: &str) -> Result<Vec<u8>, String> {
    read(&mut API.get(url).call().map_err(message)?)
}

pub(crate) fn post_json(url: &str, body: &str) -> Result<Vec<u8>, String> {
    let request = API.post(url).header("content-type", "application/json");
    read(&mut request.send(body).map_err(message)?)
}

/// Faylning hajmi va uni oqim bilan o'qish.
pub(crate) fn open(url: &str) -> Result<(Option<u64>, impl Read + Send + 'static), String> {
    let response = FILES.get(url).call().map_err(message)?;
    let body = response.into_body();
    Ok((
        body.content_length(),
        body.into_with_config().limit(u64::MAX).reader(),
    ))
}

/// Faylning hajmi, yuklamasdan. Server aytmasa, `None`.
pub(crate) fn size(url: &str) -> Option<u64> {
    let request = API
        .head(url)
        .config()
        .timeout_global(Some(Duration::from_secs(5)))
        .build();
    let response = request.call().ok()?;
    let length = response
        .headers()
        .get("content-length")?
        .to_str()
        .ok()?
        .parse()
        .ok()?;
    (length > 0).then_some(length)
}

fn read(response: &mut ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, String> {
    response
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map_err(message)
}

fn message(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(404) => tr!(
            "fayl serverda topilmadi (404)",
            "файл не найден на сервере (404)",
            "the file was not found on the server (404)"
        )
        .to_owned(),
        ureq::Error::StatusCode(code) => trf!(
            "server {code} xatosini qaytardi",
            "сервер вернул ошибку {code}",
            "the server returned error {code}"
        ),
        ureq::Error::Timeout(_) => tr!(
            "server javob bermadi",
            "сервер не ответил",
            "the server did not reply"
        )
        .to_owned(),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => tr!(
            "internetga ulanib bo'lmadi",
            "нет подключения к интернету",
            "could not connect to the internet"
        )
        .to_owned(),
        other => other.to_string(),
    }
}

/// URL'ning bir qismi uchun belgilarni kodlaydi.
pub(crate) fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Kun davomida bir marta yuklanadigan fayl. Internet bo'lmasa, oldingi
/// nusxasi ishlatiladi.
pub(crate) fn cached(dir: &std::path::Path, name: &str, url: &str) -> Result<Vec<u8>, String> {
    use std::{fs, time::SystemTime};
    let path = dir.join(name);
    let fresh = fs::metadata(&path)
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| {
            SystemTime::now().duration_since(at).unwrap_or_default()
                < Duration::from_secs(24 * 3600)
        });
    if fresh && let Ok(bytes) = fs::read(&path) {
        return Ok(bytes);
    }
    match get(url) {
        Ok(bytes) => {
            let part = path.with_extension("part");
            let saved = fs::create_dir_all(dir)
                .and_then(|()| fs::write(&part, &bytes))
                .and_then(|()| fs::rename(&part, &path));
            if let Err(error) = saved {
                log::warn!("{name} saqlanmadi: {error}");
            }
            Ok(bytes)
        }
        Err(error) => fs::read(&path).map_err(|_| error),
    }
}
