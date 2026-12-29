//! `axcenity-exe-stamp`: sets the version resource of Windows programs.
//!
//! ```text
//! axcenity-exe-stamp --version 0.4.0-alpha.1 \
//!     dist/axcenity-editor.exe="Axcenity Editor" dist/axcenity-player.exe="Axcenity Player"
//! ```
//!
//! Each `FILE=DESCRIPTION` is rewritten in place with the product name
//! (`--product`, default "Axcenity Engine"), the version and its own
//! description, then read back to check.

use std::path::Path;
use std::process::ExitCode;

use axcenity_exe_stamp::{Details, read_product, stamp};

const USAGE: &str = "usage: axcenity-exe-stamp --version VERSION [--product NAME] \
    [--company NAME] [--copyright TEXT] FILE=DESCRIPTION...";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("axcenity-exe-stamp: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut version = None;
    let mut product = "Axcenity Engine".to_owned();
    let mut company = "Axcenity Engine".to_owned();
    let mut copyright = "Copyright 2026 Paul Janota and contributors".to_owned();
    let mut files = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--version" => version = Some(value("--version")?),
            "--product" => product = value("--product")?,
            "--company" => company = value("--company")?,
            "--copyright" => copyright = value("--copyright")?,
            "-h" | "--help" => return Err(USAGE.to_owned()),
            flag if flag.starts_with("--") => {
                return Err(format!("unknown option {flag}\n{USAGE}"));
            }
            _ => {
                let (file, description) = arg
                    .split_once('=')
                    .ok_or(format!("`{arg}` isn't FILE=DESCRIPTION\n{USAGE}"))?;
                files.push((file.to_owned(), description.to_owned()));
            }
        }
    }
    let version = version.ok_or(format!("--version is needed\n{USAGE}"))?;
    if files.is_empty() {
        return Err(format!("no programs named\n{USAGE}"));
    }
    for (file, description) in files {
        let path = Path::new(&file);
        let original_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(format!("`{file}` has no file name"))?
            .to_owned();
        let details = Details {
            product: product.clone(),
            version: version.clone(),
            description,
            original_name,
            company: company.clone(),
            copyright: copyright.clone(),
        };
        let bytes = std::fs::read(path).map_err(|err| format!("{file}: {err}"))?;
        let stamped = stamp(bytes, &details).map_err(|err| format!("{file}: {err}"))?;
        let check = read_product(stamped.clone()).map_err(|err| format!("{file}: {err}"))?;
        if check != Some((details.product.clone(), details.version.clone())) {
            return Err(format!("{file}: the details didn't read back ({check:?})"));
        }
        std::fs::write(path, &stamped).map_err(|err| format!("{file}: {err}"))?;
        println!(
            "{file}: {} {} ({})",
            details.product, details.version, details.description
        );
    }
    Ok(())
}
