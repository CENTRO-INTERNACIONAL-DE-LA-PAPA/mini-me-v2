use std::collections::HashSet;
use std::path::Path;

use rusqlite::params;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::store::ProjectState;

/// Characters Windows does not allow in file names, besides the path separators.
const FORBIDDEN_IN_NAMES: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

/// Names Windows reserves for devices, with or without an extension (`NUL`, `nul.txt`).
const WINDOWS_DEVICES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Refuses an Asset name that is empty, over 255 characters, or could leave its folder or fail on
/// Windows.
pub fn check_name(name: &str) -> AppResult<()> {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let invalid = name.is_empty()
        || name.chars().count() > 255
        || name == "."
        || name == ".."
        || name.contains(['/', '\\'])
        || name.contains(FORBIDDEN_IN_NAMES)
        || name.chars().any(char::is_control)
        || name.ends_with(['.', ' '])
        || WINDOWS_DEVICES
            .iter()
            .any(|device| stem.eq_ignore_ascii_case(device));
    if invalid {
        return Err(AppError::invalid_input(format!(
            "\"{name}\" cannot be used as a file name in a Project."
        )));
    }
    Ok(())
}

fn split_extension(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], Some(&name[dot + 1..])),
        _ => (name, None),
    }
}

fn ascii_words(text: &str) -> String {
    let mut words = String::new();
    for c in text.nfd().filter(|c| !is_combining_mark(*c)) {
        if c.is_ascii_alphanumeric() {
            words.push(c.to_ascii_lowercase());
        } else if !words.is_empty() && !words.ends_with('_') {
            words.push('_');
        }
    }
    words.trim_end_matches('_').to_string()
}

pub fn generated_name(name: &str) -> String {
    let (stem, extension) = split_extension(name.trim());
    let stem = match ascii_words(stem) {
        words if words.is_empty() => "file".to_string(),
        words => words,
    };
    match extension.map(ascii_words).filter(|e| !e.is_empty()) {
        Some(extension) => format!("{stem}.{extension}"),
        None => stem,
    }
}

pub(super) fn taken_names(
    state: &ProjectState,
    hidden: bool,
    except: Option<Uuid>,
) -> AppResult<HashSet<String>> {
    let mut stmt = state
        .conn
        .prepare("SELECT id, name FROM assets WHERE hidden = ?1")?;
    let rows = stmt.query_map(params![hidden], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let except = except.map(|id| id.to_string());
    let mut names = HashSet::new();
    for row in rows {
        let (id, name) = row?;
        if except.as_deref() != Some(id.as_str()) {
            names.insert(name.to_lowercase());
        }
    }
    Ok(names)
}

pub fn free_name(state: &ProjectState, name: &str, hidden: bool) -> AppResult<String> {
    free_name_except(state, name, hidden, None)
}

pub(super) fn free_name_except(
    state: &ProjectState,
    name: &str,
    hidden: bool,
    except: Option<Uuid>,
) -> AppResult<String> {
    let taken = taken_names(state, hidden, except)?;
    if !taken.contains(&name.to_lowercase()) {
        return Ok(name.to_string());
    }
    let (stem, extension) = split_extension(name);
    let numbered = |n: u32| match extension {
        Some(extension) => format!("{stem}-{n}.{extension}"),
        None => format!("{stem}-{n}"),
    };
    Ok((1..)
        .map(numbered)
        .find(|candidate| !taken.contains(&candidate.to_lowercase()))
        .expect("an unbounded range always yields a free name"))
}

/// The title plus `.csv` in the generated format, or `table.csv` without one. A title that is a
/// table file's name loses its extension, so `trial.csv` is not saved as `trial_csv.csv`.
pub fn table_file_name(title: &str) -> String {
    let title = title.trim();
    let lower = title.to_lowercase();
    let title = [".csv", ".tsv", ".xlsx", ".xls"]
        .iter()
        .find(|extension| lower.ends_with(*extension) && lower.len() > extension.len())
        .map_or(title, |extension| &title[..title.len() - extension.len()]);
    generated_name(&format!(
        "{}.csv",
        if title.is_empty() { "table" } else { title }
    ))
}

pub fn chart_file_name(title: &str) -> String {
    let title = title.trim();
    generated_name(&format!(
        "{}.svg",
        if title.is_empty() { "chart" } else { title }
    ))
}

/// The clipboard's file name when usable, else `pasted_image` with `media_type`'s usual extension.
pub fn pasted_name(clipboard_name: &str, media_type: &str) -> String {
    let clipboard_name = clipboard_name.trim();
    if !clipboard_name.is_empty() && check_name(clipboard_name).is_ok() {
        return clipboard_name.to_string();
    }
    let extension = match media_type {
        "image/jpeg" => Some("jpg"),
        other => mime_guess::get_mime_extensions_str(other).and_then(|e| e.first().copied()),
    };
    match extension {
        Some(extension) => format!("pasted_image.{extension}"),
        None => "pasted_image".to_string(),
    }
}

/// The new name for `current`: its extension stays, whether or not `typed` repeats it.
pub(super) fn renamed(current: &str, typed: &str) -> String {
    let typed = typed.trim();
    let Some(extension) = Path::new(current).extension().and_then(|e| e.to_str()) else {
        return typed.to_string();
    };
    let dotted = format!(".{extension}");
    let repeats = typed
        .len()
        .checked_sub(dotted.len())
        .and_then(|from| typed.get(from..))
        .is_some_and(|tail| tail.eq_ignore_ascii_case(&dotted));
    let stem = if repeats {
        &typed[..typed.len() - dotted.len()]
    } else {
        typed
    };
    format!("{stem}{dotted}")
}
