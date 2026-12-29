//! winget manifesti: dastur haqida ma'lumot va o'rnatuvchi fayllar ro'yxati.
//! Microsoft Store ham o'z o'rnatuvchilarini shu shaklda (JSON) beradi.

use std::fmt;

use serde::{Deserialize, Deserializer, de::Visitor};

/// Matn maydoni. Manifestda qo'shtirnoqsiz `10.0` yoki `true` ham uchraydi:
/// ular ham matn deb olinadi.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text(pub String);

impl std::ops::Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Text;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("matn, son yoki mantiqiy qiymat")
            }
            fn visit_str<E>(self, v: &str) -> Result<Text, E> {
                Ok(Text(v.to_owned()))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Text, E> {
                Ok(Text(v.to_string()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Text, E> {
                Ok(Text(v.to_string()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Text, E> {
                Ok(Text(v.to_string()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Text, E> {
                Ok(Text(format!("{v:?}")))
            }
            fn visit_unit<E>(self) -> Result<Text, E> {
                Ok(Text::default())
            }
            fn visit_none<E>(self) -> Result<Text, E> {
                Ok(Text::default())
            }
        }
        input.deserialize_any(Any)
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub(crate) struct Manifest {
    pub publisher: Text,
    pub description: Text,
    pub short_description: Text,
    pub license: Text,
    pub license_url: Text,
    pub package_url: Text,
    pub publisher_url: Text,
    pub release_date: Text,
    pub installers: Vec<Installer>,
}

/// Bitta o'rnatuvchi. Yo'q maydon manifestning umumiy qismidan olinadi.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Installer {
    pub architecture: Option<Text>,
    pub installer_type: Option<Text>,
    pub installer_url: Option<Text>,
    pub installer_sha256: Option<Text>,
    pub installer_locale: Option<Text>,
    pub scope: Option<Text>,
    #[serde(rename = "MinimumOSVersion")]
    pub minimum_os_version: Option<Text>,
    pub installer_switches: Option<Switches>,
    pub nested_installer_type: Option<Text>,
    pub nested_installer_files: Option<Vec<NestedFile>>,
    pub installer_success_codes: Option<Vec<i64>>,
    pub expected_return_codes: Option<Vec<ReturnCode>>,
    pub elevation_requirement: Option<Text>,
    pub dependencies: Option<Dependencies>,
    pub install_location_required: Option<bool>,
    pub package_family_name: Option<Text>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Switches {
    pub silent: Option<Text>,
    pub silent_with_progress: Option<Text>,
    pub custom: Option<Text>,
    pub install_location: Option<Text>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct NestedFile {
    pub relative_file_path: Text,
    pub portable_command_alias: Option<Text>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ReturnCode {
    pub installer_return_code: i64,
    pub return_response: Text,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Dependencies {
    pub package_dependencies: Option<Vec<PackageDependency>>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct PackageDependency {
    pub package_identifier: Text,
}

impl Installer {
    /// Yo'q maydonlarni umumiy qismdan to'ldiradi.
    fn inherit(mut self, root: &Self) -> Self {
        macro_rules! fill {
            ($($field:ident),*) => {
                $(if self.$field.is_none() { self.$field.clone_from(&root.$field); })*
            };
        }
        fill!(
            architecture,
            installer_type,
            installer_url,
            installer_sha256,
            installer_locale,
            scope,
            minimum_os_version,
            nested_installer_type,
            nested_installer_files,
            installer_success_codes,
            expected_return_codes,
            elevation_requirement,
            dependencies,
            install_location_required
        );
        match (&mut self.installer_switches, &root.installer_switches) {
            (Some(own), Some(root)) => {
                for (own, root) in [
                    (&mut own.silent, &root.silent),
                    (&mut own.silent_with_progress, &root.silent_with_progress),
                    (&mut own.custom, &root.custom),
                    (&mut own.install_location, &root.install_location),
                ] {
                    if own.is_none() {
                        own.clone_from(root);
                    }
                }
            }
            (own @ None, root) => own.clone_from(root),
            (Some(_), None) => {}
        }
        self
    }
}

/// Manifestni o'qiydi; o'rnatuvchilar umumiy qism bilan to'ldirilgan bo'ladi.
pub(crate) fn parse(bytes: &[u8]) -> Result<Manifest, String> {
    let fail = |e: serde_yaml_ng::Error| {
        trf!(
            "manifestni o'qib bo'lmadi: {e}",
            "не удалось прочитать манифест: {e}",
            "could not read the manifest: {e}"
        )
    };
    let mut manifest: Manifest = serde_yaml_ng::from_slice(bytes).map_err(fail)?;
    let root: Installer = serde_yaml_ng::from_slice(bytes).map_err(fail)?;
    manifest.installers = manifest
        .installers
        .into_iter()
        .map(|installer| installer.inherit(&root))
        .collect();
    Ok(manifest)
}
