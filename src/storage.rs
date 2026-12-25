//! Results saved on request, one JSON file per run.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::error::{Error, Result};
use crate::json::Json;
use crate::platform::data_directory;
use crate::timestamp::utc;

#[cfg(test)]
mod tests;

pub const DIRECTORY_VARIABLE: &str = "GALE_SPEED_DATA_DIR";
const EXTENSION: &str = "json";
/// Far above what 300 seconds with 16 streams produce.
const LARGEST_FILE: u64 = 10_000_000;
/// Runs that end in the same second get a number.
const MOST_PER_SECOND: u32 = 100;

pub fn save(document: &Json) -> Result<PathBuf> {
    let directory = directory()?;
    save_in(&directory, document, SystemTime::now()).map_err(|error| file_error(&directory, error))
}

fn save_in(directory: &Path, document: &Json, moment: SystemTime) -> io::Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let name = utc(moment).replace([':', '-'], "");
    for number in 1..=MOST_PER_SECOND {
        let suffix = if number == 1 { String::new() } else { format!("-{number}") };
        let path = directory.join(format!("{name}{suffix}.{EXTENSION}"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                writeln!(file, "{document}")?;
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "too many results in one second"))
}

/// The paths of all saved results, oldest first.
pub fn list() -> Result<Vec<PathBuf>> {
    let directory = directory()?;
    match list_in(&directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        other => other.map_err(|error| file_error(&directory, error)),
    }
}

fn list_in(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let paths = fs::read_dir(directory)?.map(|entry| entry.map(|entry| entry.path()));
    let mut paths = paths.collect::<io::Result<Vec<_>>>()?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == EXTENSION));
    // The number of a second result in the same second sorts after the first one.
    paths.sort_by_key(|path| path.file_stem().map(|stem| stem.to_os_string()));
    Ok(paths)
}

pub fn read(path: &Path) -> Result<String> {
    let mut text = String::new();
    let outcome = File::open(path).and_then(|file| file.take(LARGEST_FILE + 1).read_to_string(&mut text));
    match outcome {
        Ok(length) if length as u64 <= LARGEST_FILE => Ok(text),
        Ok(_) => Err(file_error(path, io::Error::new(io::ErrorKind::FileTooLarge, "the file is too large"))),
        Err(error) => Err(file_error(path, error)),
    }
}

pub fn file_error(path: &Path, source: io::Error) -> Error {
    Error::File { path: path.to_owned(), source }
}

fn directory() -> Result<PathBuf> {
    let chosen = std::env::var_os(DIRECTORY_VARIABLE).filter(|value| !value.is_empty());
    chosen.map(PathBuf::from).or_else(data_directory).ok_or(Error::NoDataDirectory)
}
