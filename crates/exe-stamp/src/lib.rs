//! Writes the version resource of a Windows program: the "Details" tab of
//! its Properties, and what code signing checks before it signs a file.
//!
//! Rust's linker leaves a program with no version resource, so a release
//! adds one after the build (`.github/workflows/release.yml`), before the
//! programs are signed: SignPath refuses a file whose product name or
//! version is missing or differs from the project's
//! (`docs/project/code-signing.md`).

use editpe::types::{VersionU16, VersionU32};
use editpe::{Image, VersionInfo, VersionStringTable};

/// What goes in a program's version resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    /// The product every file of a release shares ("Axcenity Engine").
    pub product: String,
    /// The release's version as written, "0.4.0-alpha.1".
    pub version: String,
    /// What this program is ("Axcenity Editor").
    pub description: String,
    /// The program's file name ("axcenity-editor.exe").
    pub original_name: String,
    pub company: String,
    pub copyright: String,
}

/// The four numbers Windows keeps beside the text version: major, minor
/// and patch, and 0 (a pre-release's label has no number there).
pub fn numeric_version(version: &str) -> Result<[u16; 4], String> {
    let core = version
        .trim_start_matches('v')
        .split(['-', '+'])
        .next()
        .unwrap_or_default();
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return Err(format!(
            "`{version}` isn't a version like 0.4.0 or 0.4.0-alpha.1"
        ));
    }
    let mut out = [0u16; 4];
    for (slot, part) in out.iter_mut().zip(&parts) {
        *slot = part
            .parse()
            .map_err(|_| format!("`{part}` in `{version}` isn't a number up to 65535"))?;
    }
    Ok(out)
}

/// The version resource for `details`: US English, Unicode, an application.
pub fn version_info(details: &Details) -> Result<VersionInfo, String> {
    let [major, minor, patch, build] = numeric_version(&details.version)?;
    let number = VersionU32 {
        major: (u32::from(major) << 16) | u32::from(minor),
        minor: (u32::from(patch) << 16) | u32::from(build),
    };
    let mut info = VersionInfo::default();
    info.info.file_version = number;
    info.info.product_version = number;
    // VOS_NT_WINDOWS32, VFT_APP.
    info.info.file_os = 0x0004_0004;
    info.info.file_type = 0x0000_0001;
    let mut table = VersionStringTable {
        // US English (0409), Unicode (04B0).
        key: "040904B0".to_owned(),
        strings: Default::default(),
    };
    for (key, value) in [
        ("CompanyName", &details.company),
        ("FileDescription", &details.description),
        ("FileVersion", &details.version),
        ("InternalName", &details.original_name),
        ("LegalCopyright", &details.copyright),
        ("OriginalFilename", &details.original_name),
        ("ProductName", &details.product),
        ("ProductVersion", &details.version),
    ] {
        table.strings.insert(key.to_owned(), value.clone());
    }
    info.strings = vec![table];
    info.vars = vec![VersionU16 {
        major: 0x0409,
        minor: 0x04B0,
    }];
    Ok(info)
}

/// The program in `bytes` with its version resource set to `details`,
/// replacing any it had; its icon, manifest and code are kept.
pub fn stamp(bytes: Vec<u8>, details: &Details) -> Result<Vec<u8>, String> {
    let info = version_info(details)?;
    let mut image = Image::parse(bytes).map_err(|err| format!("not a Windows program: {err}"))?;
    let mut resources = image.resource_directory().cloned().unwrap_or_default();
    resources
        .set_version_info(&info)
        .map_err(|err| format!("the version resource wasn't accepted: {err}"))?;
    image
        .set_resource_directory(resources)
        .map_err(|err| format!("the program couldn't take its resources: {err}"))?;
    let mut out = Vec::new();
    image
        .write_writer(&mut out)
        .map_err(|err| format!("the program couldn't be written: {err}"))?;
    Ok(out)
}

/// The product name and version in the program `bytes`, as code signing
/// reads them, for checking a stamped file.
pub fn read_product(bytes: Vec<u8>) -> Result<Option<(String, String)>, String> {
    let image = Image::parse(bytes).map_err(|err| format!("not a Windows program: {err}"))?;
    let Some(resources) = image.resource_directory() else {
        return Ok(None);
    };
    let Some(info) = resources
        .get_version_info()
        .map_err(|err| format!("its version resource doesn't read: {err}"))?
    else {
        return Ok(None);
    };
    let strings = info.strings.first().map(|table| &table.strings);
    let get = |key: &str| {
        strings
            .and_then(|s| s.get(key))
            .cloned()
            .unwrap_or_default()
    };
    Ok(Some((get("ProductName"), get("ProductVersion"))))
}

#[cfg(test)]
mod tests;
