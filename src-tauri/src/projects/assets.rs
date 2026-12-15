//! The per-Project Asset registry. A visible Asset's file is `assets/<name>`, a hidden one's
//! `assets/.hidden/<name>`; names are unique among each, ignoring case.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use uuid::Uuid;

use crate::conversations;
use crate::documents::comments;
use crate::error::{AppError, AppResult};
use crate::projects::store::{Project, ProjectState, parse_id, unreadable};
use crate::projects::versions::{self, StoredContent, VersionReason};
use crate::protocol::{
    AssetRef, Author, AuthorKind, TextComponent, TextComponentKind, new_id, now_ms,
};

/// Where an Asset downloaded from outside the Project came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetOrigin {
    /// A Dataverse file: its file ID there, and its dataset's persistent ID, title and web address.
    Dataverse {
        file_id: u64,
        dataset_id: String,
        title: String,
        url: String,
    },
}

/// Stored in the `source` column as its serialized name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetSource {
    Upload,
    /// Made by the app, such as a Mini-Me's output or an exported PDF.
    Generated,
    Dataverse,
}

impl AssetSource {
    fn as_str(self) -> &'static str {
        match self {
            AssetSource::Upload => "upload",
            AssetSource::Generated => "generated",
            AssetSource::Dataverse => "dataverse",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        [
            AssetSource::Upload,
            AssetSource::Generated,
            AssetSource::Dataverse,
        ]
        .into_iter()
        .find(|source| source.as_str() == value)
    }
}

/// Copies a file the user picked into the Project; the original is only read.
pub fn import(project: &Project, source: &Path, user: &Author) -> AppResult<Added> {
    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| AppError::invalid_input("The selected item is not a file."))?;
    add(
        project,
        Incoming {
            source: source.to_path_buf(),
            name,
            kind: AssetSource::Upload,
            author: user.clone(),
            origin: None,
            owns_source: false,
        },
    )
}

/// Copies a downloaded file into the Project as `name` and records where it came from.
pub fn import_downloaded(
    project: &Project,
    source: PathBuf,
    name: &str,
    user: &Author,
    origin: AssetOrigin,
) -> AppResult<Added> {
    let kind = match origin {
        AssetOrigin::Dataverse { .. } => AssetSource::Dataverse,
    };
    let incoming = Incoming {
        source,
        name: name.to_string(),
        kind,
        author: user.clone(),
        origin: Some(origin),
        owns_source: true,
    };
    check_name(name)?;
    add(project, incoming)
}

#[derive(Debug)]
pub struct Incoming {
    source: PathBuf,
    name: String,
    kind: AssetSource,
    author: Author,
    origin: Option<AssetOrigin>,
    owns_source: bool,
}

impl Incoming {
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        if self.owns_source {
            let _ = std::fs::remove_file(&self.source);
        }
    }
}

#[derive(Debug)]
pub enum Added {
    Stored(AssetRef),
    Taken(Incoming),
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakenChoice {
    Replace,
    KeepBoth,
    Cancel,
}

fn add(project: &Project, incoming: Incoming) -> AppResult<Added> {
    if !incoming.source.is_file() {
        return Err(AppError::invalid_input("The selected item is not a file."));
    }
    match named(project, &incoming.name, false)? {
        Some((_, rel_path)) if is_present(project, &rel_path) => Ok(Added::Taken(incoming)),
        Some(missing) => refill_from(project, missing, &incoming).map(Added::Stored),
        None => copy_in(project, &incoming).map(Added::Stored),
    }
}

pub fn resolve_taken(
    project: &Project,
    incoming: Incoming,
    choice: TakenChoice,
) -> AppResult<Option<AssetRef>> {
    match choice {
        TakenChoice::Cancel => Ok(None),
        TakenChoice::KeepBoth => copy_in(project, &incoming).map(Some),
        TakenChoice::Replace => match named(project, &incoming.name, false)? {
            Some(existing) => refill_from(project, existing, &incoming).map(Some),
            None => copy_in(project, &incoming).map(Some),
        },
    }
}

fn refill_from(
    project: &Project,
    existing: (AssetRef, String),
    incoming: &Incoming,
) -> AppResult<AssetRef> {
    refill(
        project,
        existing,
        Content::File(&incoming.source),
        incoming.kind,
        &incoming.author,
    )
}

/// Assets downloaded from CIP's Dataverse, keyed by their file ID there.
pub fn dataverse_files(state: &ProjectState) -> AppResult<HashMap<u64, AssetRef>> {
    let mut stmt = state.conn.prepare(
        "SELECT id, name, media_type, size_bytes, origin FROM assets \
         WHERE source = 'dataverse' AND origin IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        Ok((
            id,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut found = HashMap::new();
    for row in rows {
        let (id, name, media_type, size_bytes, origin) = row?;
        let (Ok(id), Ok(AssetOrigin::Dataverse { file_id, .. })) =
            (Uuid::parse_str(&id), serde_json::from_str(&origin))
        else {
            continue;
        };
        found.insert(
            file_id,
            AssetRef {
                id,
                name,
                media_type,
                size_bytes,
            },
        );
    }
    Ok(found)
}

/// Copies the incoming file into `assets` as its name, or its next free suffix, and registers it.
fn copy_in(project: &Project, incoming: &Incoming) -> AppResult<AssetRef> {
    let name = free_name(&project.lock(), &incoming.name, false)?;
    let rel_path = rel_path(&name, false);
    let destination = project.paths.resolve(&rel_path)?;
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(&incoming.source, &destination)?;
    let result = (|| -> AppResult<AssetRef> {
        let stored = versions::keep_file(project, &destination)?;
        let mtime = versions::file_mtime(&destination);
        let media_type = media_type_of(&name);
        let asset = AssetRef {
            id: new_id(),
            name,
            media_type,
            size_bytes: stored.size_bytes,
        };
        let source = (incoming.kind, &incoming.author);
        register(
            project,
            asset,
            source,
            &rel_path,
            incoming.origin.as_ref(),
            false,
            (&stored, mtime),
        )
    })();
    result.inspect_err(|_| {
        let _ = std::fs::remove_file(&destination);
    })
}

fn is_present(project: &Project, rel_path: &str) -> bool {
    project
        .paths
        .resolve(rel_path)
        .is_ok_and(|path| path.is_file())
}

struct StoredAsset {
    id: String,
    name: String,
    media_type: String,
    size_bytes: i64,
    rel_path: String,
}

impl StoredAsset {
    fn read(row: &rusqlite::Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            media_type: row.get(2)?,
            size_bytes: row.get(3)?,
            rel_path: row.get(4)?,
        })
    }

    fn into_asset(self) -> AppResult<(AssetRef, String)> {
        let asset = AssetRef {
            id: parse_id(&self.id, "ID")?,
            name: self.name,
            media_type: self.media_type,
            size_bytes: self.size_bytes,
        };
        Ok((asset, self.rel_path))
    }
}

fn named(project: &Project, name: &str, hidden: bool) -> AppResult<Option<(AssetRef, String)>> {
    let state = project.lock();
    let mut stmt = state.conn.prepare(
        "SELECT id, name, media_type, size_bytes, rel_path FROM assets WHERE hidden = ?1",
    )?;
    let rows = stmt.query_map(params![hidden], StoredAsset::read)?;
    let wanted = name.to_lowercase();
    for row in rows {
        let row = row?;
        if row.name.to_lowercase() == wanted {
            return row.into_asset().map(Some);
        }
    }
    Ok(None)
}

fn missing_named(
    project: &Project,
    name: &str,
    hidden: bool,
) -> AppResult<Option<(AssetRef, String)>> {
    Ok(named(project, name, hidden)?.filter(|(_, rel_path)| !is_present(project, rel_path)))
}

enum Content<'a> {
    Bytes(&'a [u8]),
    File(&'a Path),
}

impl Content<'_> {
    fn keep(&self, project: &Project) -> AppResult<StoredContent> {
        match self {
            Content::Bytes(bytes) => versions::keep(project, *bytes),
            Content::File(path) => versions::keep_file(project, path),
        }
    }
}

pub fn replace_or_write_generated(
    project: &Project,
    name: &str,
    media_type: &str,
    bytes: &[u8],
    author: &Author,
) -> AppResult<AssetRef> {
    let name = generated_name(name);
    match named(project, &name, false)? {
        Some(existing) => refill(
            project,
            existing,
            Content::Bytes(bytes),
            AssetSource::Generated,
            author,
        ),
        None => write_generated(project, &name, media_type, bytes, author, false),
    }
}

fn refill_reason(source: AssetSource, has_versions: bool) -> VersionReason {
    if !has_versions {
        return creation_reason(source);
    }
    match source {
        AssetSource::Generated => VersionReason::Saved,
        AssetSource::Upload | AssetSource::Dataverse => VersionReason::Replaced,
    }
}

fn refill(
    project: &Project,
    (asset, rel_path): (AssetRef, String),
    content: Content<'_>,
    source: AssetSource,
    author: &Author,
) -> AppResult<AssetRef> {
    versions::check_before_write(project, asset.id)?;
    let stored = content.keep(project)?;
    let destination = project.paths.resolve(&rel_path)?;
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match content {
        Content::Bytes(bytes) => std::fs::write(&destination, bytes)?,
        Content::File(_) => {
            std::fs::copy(versions::content_path(project, &stored.hash)?, &destination)?;
        }
    }
    let mtime = versions::file_mtime(&destination);
    let state = project.lock();
    let tx = state.conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE assets SET size_bytes = ?1, checked_modified_at = ?2 WHERE id = ?3",
        params![stored.size_bytes, mtime, asset.id.to_string()],
    )?;
    let reason = refill_reason(source, versions::has_versions(&tx, asset.id)?);
    versions::record(&tx, asset.id, &stored, Some(author), reason)?;
    tx.commit()?;
    Ok(AssetRef {
        size_bytes: stored.size_bytes,
        ..asset
    })
}

fn rel_path(name: &str, hidden: bool) -> String {
    if hidden {
        format!("assets/.hidden/{name}")
    } else {
        format!("assets/{name}")
    }
}

/// Skips folders. Every path must be one of `dropped`, the paths the OS reported for the latest
/// drop, so the UI cannot name a file of its own.
pub fn import_dropped(
    project: &Project,
    paths: &[PathBuf],
    dropped: &[PathBuf],
    user: &Author,
) -> AppResult<Vec<Added>> {
    if let Some(path) = paths.iter().find(|path| !dropped.contains(path)) {
        return Err(AppError::invalid_input(format!(
            "{} was not dropped on Mini-Me.",
            path.display()
        )));
    }
    paths
        .iter()
        .filter(|path| path.is_file())
        .map(|path| import(project, path, user))
        .collect()
}

/// Media types every webview the app runs in can draw as an image.
pub const IMAGE_TYPES: [&str; 5] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/svg+xml",
];

/// An image Asset's media type and bytes, for its thumbnail or an `image` component; other media
/// types are refused.
pub fn read_image(project: &Project, id: Uuid) -> AppResult<(String, Vec<u8>)> {
    let asset = find(&project.lock(), id)?;
    if !IMAGE_TYPES.contains(&asset.media_type.as_str()) {
        return Err(AppError::invalid_input(format!(
            "{} is not an image.",
            asset.name
        )));
    }
    Ok((asset.media_type, std::fs::read(file_path(project, id)?)?))
}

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

pub(crate) fn split_extension(name: &str) -> (&str, Option<&str>) {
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

fn taken_names(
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

fn free_name_except(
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

/// Stores a file the app made, such as a Trait's output, as a `generated` Asset. An empty
/// `media_type` is guessed from the name. A `hidden` Asset is never listed to the user.
pub fn write_generated(
    project: &Project,
    name: &str,
    media_type: &str,
    bytes: &[u8],
    author: &Author,
    hidden: bool,
) -> AppResult<AssetRef> {
    store(
        project,
        &generated_name(name),
        media_type,
        bytes,
        (AssetSource::Generated, author),
        hidden,
    )
}

/// Stores bytes the user pasted or started, such as a blank document, as an `upload` Asset.
pub fn import_bytes(
    project: &Project,
    name: &str,
    media_type: &str,
    bytes: &[u8],
    user: &Author,
) -> AppResult<AssetRef> {
    store(
        project,
        name,
        media_type,
        bytes,
        (AssetSource::Upload, user),
        false,
    )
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

/// Writes `bytes` under `name`, or its next free suffix, and registers them. An empty
/// `media_type` is guessed from the name.
fn store(
    project: &Project,
    name: &str,
    media_type: &str,
    bytes: &[u8],
    (source, author): (AssetSource, &Author),
    hidden: bool,
) -> AppResult<AssetRef> {
    check_name(name)?;
    if let Some(missing) = missing_named(project, name, hidden)? {
        return refill(project, missing, Content::Bytes(bytes), source, author);
    }
    let name = free_name(&project.lock(), name, hidden)?;
    let rel_path = rel_path(&name, hidden);
    let destination = project.paths.resolve(&rel_path)?;
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let stored = versions::keep(project, bytes)?;
    std::fs::write(&destination, bytes)?;
    let mtime = versions::file_mtime(&destination);
    let media_type = if media_type.trim().is_empty() {
        media_type_of(&name)
    } else {
        media_type.trim().to_string()
    };
    let asset = AssetRef {
        id: new_id(),
        name,
        media_type,
        size_bytes: stored.size_bytes,
    };
    register(
        project,
        asset,
        (source, author),
        &rel_path,
        None,
        hidden,
        (&stored, mtime),
    )
    .inspect_err(|_| {
        let _ = std::fs::remove_file(&destination);
    })
}

/// The new name for `current`: its extension stays, whether or not `typed` repeats it.
fn renamed(current: &str, typed: &str) -> String {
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

/// Keeps the extension and the ID, so references to the file keep working.
pub fn rename(project: &Project, id: Uuid, typed: &str) -> AppResult<AssetRef> {
    let (current, hidden) = find_with_hidden(&project.lock(), id)?;
    let name = renamed(&current.name, typed);
    // Nothing typed, or only the extension, would leave a hidden file with no name.
    if typed.trim().is_empty() || (name.starts_with('.') && !current.name.starts_with('.')) {
        return Err(AppError::invalid_input("A file needs a name."));
    }
    if name == current.name {
        return Ok(current);
    }
    check_name(&name)?;
    if taken_names(&project.lock(), hidden, Some(id))?.contains(&name.to_lowercase()) {
        return Err(AppError::invalid_input(format!(
            "Another file is already named \"{name}\"."
        )));
    }
    let from = file_path(project, id)?;
    let rel_path = rel_path(&name, hidden);
    let to = project.paths.resolve(&rel_path)?;
    std::fs::rename(&from, &to)?;
    let updated = project.lock().conn.execute(
        "UPDATE assets SET name = ?1, rel_path = ?2 WHERE id = ?3",
        params![name, rel_path, id.to_string()],
    );
    if let Err(error) = updated {
        let _ = std::fs::rename(&to, &from);
        return Err(error.into());
    }
    Ok(AssetRef { name, ..current })
}

pub fn relink(project: &Project, id: Uuid, picked: &Path, user: &Author) -> AppResult<AssetRef> {
    let (asset, hidden) = find_with_hidden(&project.lock(), id)?;
    if file_path(project, id).is_ok_and(|path| path.is_file()) {
        return Err(AppError::invalid_input(format!(
            "{} is not missing.",
            asset.name
        )));
    }
    let picked_name = picked
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty() && picked.is_file())
        .ok_or_else(|| AppError::invalid_input("The selected item is not a file."))?;
    if used_by_another(project, id, picked)? {
        return Err(AppError::invalid_input(format!(
            "{picked_name} is already in the Project as another file."
        )));
    }
    let adopted = in_folder(project, picked, hidden)?;
    let name = if adopted {
        adopt(project, id, picked_name, hidden)?
    } else {
        copy_for(project, id, picked, &picked_name, hidden)?
    };
    let rel_path = rel_path(&name, hidden);
    let destination = project.paths.resolve(&rel_path)?;
    let result = (|| -> AppResult<AssetRef> {
        let stored = versions::keep_file(project, &destination)?;
        let mtime = versions::file_mtime(&destination);
        let media_type = media_type_of(&name);
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE assets SET name = ?1, rel_path = ?2, media_type = ?3, size_bytes = ?4, \
             checked_modified_at = ?5 WHERE id = ?6",
            params![
                name,
                rel_path,
                media_type,
                stored.size_bytes,
                mtime,
                id.to_string()
            ],
        )?;
        let reason = if versions::has_versions(&tx, id)? {
            VersionReason::Replaced
        } else {
            VersionReason::Added
        };
        versions::record(&tx, id, &stored, Some(user), reason)?;
        tx.commit()?;
        Ok(AssetRef {
            id: asset.id,
            name,
            media_type,
            size_bytes: stored.size_bytes,
        })
    })();
    if result.is_err() && !adopted {
        let _ = std::fs::remove_file(&destination);
    }
    result
}

fn used_by_another(project: &Project, id: Uuid, picked: &Path) -> AppResult<bool> {
    let picked = std::fs::canonicalize(picked)?;
    let state = project.lock();
    let mut stmt = state
        .conn
        .prepare("SELECT rel_path FROM assets WHERE id != ?1")?;
    let rows = stmt.query_map(params![id.to_string()], |row| row.get::<_, String>(0))?;
    for rel_path in rows {
        let Ok(path) = project.paths.resolve(&rel_path?) else {
            continue;
        };
        if std::fs::canonicalize(path).is_ok_and(|path| path == picked) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn in_folder(project: &Project, picked: &Path, hidden: bool) -> AppResult<bool> {
    let folder = project
        .paths
        .resolve(if hidden { "assets/.hidden" } else { "assets" })?;
    let (Some(parent), Ok(folder)) = (picked.parent(), std::fs::canonicalize(folder)) else {
        return Ok(false);
    };
    Ok(std::fs::canonicalize(parent).is_ok_and(|parent| parent == folder))
}

fn adopt(project: &Project, id: Uuid, name: String, hidden: bool) -> AppResult<String> {
    if taken_names(&project.lock(), hidden, Some(id))?.contains(&name.to_lowercase()) {
        return Err(AppError::invalid_input(format!(
            "Another file is already named \"{name}\"."
        )));
    }
    Ok(name)
}

fn copy_for(
    project: &Project,
    id: Uuid,
    picked: &Path,
    name: &str,
    hidden: bool,
) -> AppResult<String> {
    let name = free_name_except(&project.lock(), name, hidden, Some(id))?;
    let destination = project.paths.resolve(&rel_path(&name, hidden))?;
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(picked, destination)?;
    Ok(name)
}

/// Adds a copy named with the next free suffix. Only the bytes are copied: a document's comment
/// threads stay with the original.
pub fn duplicate(project: &Project, id: Uuid, user: &Author) -> AppResult<AssetRef> {
    let asset = find(&project.lock(), id)?;
    let bytes = std::fs::read(file_path(project, id)?)?;
    let name = free_name(&project.lock(), &asset.name, false)?;
    import_bytes(project, &name, &asset.media_type, &bytes, user)
}

fn present_file_path(project: &Project, id: Uuid) -> AppResult<Option<PathBuf>> {
    match file_path(project, id) {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.code == "asset_missing" => Ok(None),
        Err(error) => Err(error),
    }
}

/// Deletes the file, its versions and a document's comment threads, keeping its record so
/// references show it as missing; running replies on those threads must be stopped first.
pub fn delete(project: &Project, id: Uuid) -> AppResult<()> {
    let path = present_file_path(project, id)?;
    if let Some(path) = path {
        std::fs::remove_file(path)?;
    }
    let threads: Vec<String> = {
        let state = project.lock();
        let mut stmt = state
            .conn
            .prepare("SELECT conversation_id FROM comment_threads WHERE asset_id = ?1")?;
        let rows = stmt.query_map(params![id.to_string()], |row| row.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    for thread in threads {
        let thread = Uuid::parse_str(&thread).map_err(|_| AppError::storage("bad thread ID"))?;
        conversations::delete(project, thread)?;
    }
    let orphaned = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        let orphaned = versions::delete_for_asset(&tx, id)?;
        tx.execute(
            "UPDATE assets SET checked_modified_at = NULL, versions_asked_at = NULL WHERE id = ?1",
            params![id.to_string()],
        )?;
        tx.commit()?;
        orphaned
    };
    versions::remove_unused_files(project, &orphaned)?;
    Ok(())
}

/// Removes a generated Asset that could not be attached to its reply, with its file and versions.
pub fn remove(project: &Project, id: Uuid) -> AppResult<()> {
    let path = present_file_path(project, id)?;
    let orphaned = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        let orphaned = versions::delete_for_asset(&tx, id)?;
        tx.execute("DELETE FROM assets WHERE id = ?1", params![id.to_string()])?;
        tx.commit()?;
        orphaned
    };
    versions::remove_unused_files(project, &orphaned)?;
    if let Some(path) = path {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

pub(crate) fn creation_reason(source: AssetSource) -> VersionReason {
    match source {
        AssetSource::Generated => VersionReason::Saved,
        AssetSource::Upload | AssetSource::Dataverse => VersionReason::Added,
    }
}

fn media_type_of(name: &str) -> String {
    mime_guess::from_path(name)
        .first_or_octet_stream()
        .essence_str()
        .to_string()
}

fn register(
    project: &Project,
    asset: AssetRef,
    (source, author): (AssetSource, &Author),
    rel_path: &str,
    origin: Option<&AssetOrigin>,
    hidden: bool,
    (stored, checked_modified_at): (&StoredContent, Option<i64>),
) -> AppResult<AssetRef> {
    let origin = origin.map(serde_json::to_string).transpose()?;
    let state = project.lock();
    let tx = state.conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO assets (id, name, media_type, size_bytes, source, rel_path, created_at, \
         added_by_kind, added_by_id, origin, hidden, checked_modified_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            asset.id.to_string(),
            asset.name,
            asset.media_type,
            asset.size_bytes,
            source.as_str(),
            rel_path,
            now_ms(),
            author.kind.as_str(),
            author.id,
            origin,
            hidden,
            checked_modified_at
        ],
    )?;
    versions::record(&tx, asset.id, stored, Some(author), creation_reason(source))?;
    tx.commit()?;
    Ok(asset)
}

/// Fails with `not_found` if the Asset is not in this Project.
pub fn find(state: &ProjectState, id: Uuid) -> AppResult<AssetRef> {
    find_with_hidden(state, id).map(|(asset, _)| asset)
}

/// The Asset and whether it is hidden; fails with `not_found` if it is not in this Project.
pub fn find_with_hidden(state: &ProjectState, id: Uuid) -> AppResult<(AssetRef, bool)> {
    state
        .conn
        .query_row(
            "SELECT name, media_type, size_bytes, hidden FROM assets WHERE id = ?1",
            params![id.to_string()],
            |row| {
                let asset = AssetRef {
                    id,
                    name: row.get(0)?,
                    media_type: row.get(1)?,
                    size_bytes: row.get(2)?,
                };
                Ok((asset, row.get(3)?))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("That file is not part of this Project."))
}

/// Assets the user can see whose name contains `query` (case-insensitive) and whose file exists,
/// newest first.
pub fn list(project: &Project, query: Option<&str>) -> AppResult<Vec<AssetRef>> {
    let state = project.lock();
    let mut stmt = state.conn.prepare(
        "SELECT id, name, media_type, size_bytes, rel_path FROM assets WHERE hidden = 0 \
         ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], StoredAsset::read)?;
    let needle = query.map(|q| q.trim().to_lowercase()).unwrap_or_default();
    let mut assets = Vec::new();
    for row in rows {
        let row = row?;
        if !needle.is_empty() && !row.name.to_lowercase().contains(&needle) {
            continue;
        }
        if !is_present(project, &row.rel_path) {
            continue;
        }
        assets.push(row.into_asset()?.0);
    }
    Ok(assets)
}

/// An Asset as the Project's Files screen lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileEntry {
    #[serde(flatten)]
    pub asset: AssetRef,
    pub source: AssetSource,
    /// Where a downloaded file came from.
    pub origin: Option<AssetOrigin>,
    /// When the Asset was registered, in milliseconds since the epoch.
    pub created_at: i64,
    /// When its file last changed, in milliseconds since the epoch; none when the file is missing.
    pub modified_at: Option<i64>,
    /// None for a file whose author was never recorded.
    pub added_by: Option<Author>,
    /// Conversations whose messages attach or reference the Asset, in order of first appearance.
    pub used_in: Vec<ConversationRef>,
    /// Undeleted versions recorded for the Asset.
    pub version_count: i64,
    /// Highest version number recorded for the Asset, for the `Vn` badge.
    pub current_version: i64,
    /// True when undeleted versions reached the configured limit since the last Keep-all answer.
    pub version_limit_due: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConversationRef {
    pub id: Uuid,
    pub title: String,
}

/// Every Asset of the Project the user can see, newest first, with who added it and where it is
/// used.
pub fn project_files(project: &Project, version_limit: u32) -> AppResult<Vec<FileEntry>> {
    let rows = visible_asset_rows(&project.lock())?;
    let mut entries = file_entries(project, rows)?;
    let state = project.lock();
    add_used_in(&state, &mut entries)?;
    let summaries = versions::summaries(&state, version_limit)?;
    for entry in &mut entries {
        if let Some(summary) = summaries.get(&entry.asset.id) {
            entry.version_count = summary.count;
            entry.current_version = summary.current_number;
            entry.version_limit_due = summary.limit_due;
        }
    }
    Ok(entries)
}

struct AssetRow {
    id: String,
    name: String,
    media_type: String,
    source: String,
    created_at: i64,
    rel_path: String,
    added_by_kind: Option<String>,
    added_by_id: Option<String>,
    origin: Option<String>,
}

fn visible_asset_rows(state: &ProjectState) -> AppResult<Vec<AssetRow>> {
    let mut stmt = state.conn.prepare(
        "SELECT id, name, media_type, source, created_at, rel_path, \
         added_by_kind, added_by_id, origin FROM assets WHERE hidden = 0 \
         ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(AssetRow {
            id: row.get(0)?,
            name: row.get(1)?,
            media_type: row.get(2)?,
            source: row.get(3)?,
            created_at: row.get(4)?,
            rel_path: row.get(5)?,
            added_by_kind: row.get(6)?,
            added_by_id: row.get(7)?,
            origin: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every Asset the user can see whose file exists, newest first, with `used_in` left empty.
fn file_entries(project: &Project, rows: Vec<AssetRow>) -> AppResult<Vec<FileEntry>> {
    let mut entries = Vec::new();
    for row in rows {
        let id = parse_id(&row.id, "ID")?;
        let size_bytes = match versions::check(project, id) {
            Ok(Some(size_bytes)) => size_bytes,
            Ok(None) => continue,
            Err(error) if error.code == "not_found" => continue,
            Err(error) => return Err(error),
        };
        let modified_at = project
            .paths
            .resolve(&row.rel_path)
            .ok()
            .and_then(|path| std::fs::metadata(path).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|since| since.as_millis() as i64);
        entries.push(FileEntry {
            asset: AssetRef {
                id,
                name: row.name,
                media_type: row.media_type,
                size_bytes,
            },
            source: AssetSource::parse(&row.source).ok_or_else(|| unreadable("Asset"))?,
            origin: row.origin.and_then(|o| serde_json::from_str(&o).ok()),
            created_at: row.created_at,
            modified_at,
            added_by: parse_author(row.added_by_kind, row.added_by_id),
            used_in: Vec::new(),
            version_count: 0,
            current_version: 0,
            version_limit_due: false,
        });
    }
    Ok(entries)
}

/// Stores `size_bytes` as the Asset's size, since its file can change outside the app; returns it.
pub fn keep_size(state: &ProjectState, id: Uuid, size_bytes: i64) -> AppResult<i64> {
    state.conn.execute(
        "UPDATE assets SET size_bytes = ?1 WHERE id = ?2 AND size_bytes != ?1",
        params![size_bytes, id.to_string()],
    )?;
    Ok(size_bytes)
}

fn add_used_in(state: &ProjectState, entries: &mut [FileEntry]) -> AppResult<()> {
    let index: HashMap<Uuid, usize> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (e.asset.id, i))
        .collect();
    let mut stmt = state.conn.prepare(&format!(
        "SELECT m.conversation_id, c.title, m.attachments, m.text_components FROM messages m \
         JOIN conversations c ON c.id = m.conversation_id WHERE {} ORDER BY m.rowid",
        comments::not_a_thread("c.id")
    ))?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    for row in rows {
        let (conversation, title, attachments, text_components) = row?;
        let conversation = parse_id(&conversation, "ID")?;
        let attached: Vec<AssetRef> = serde_json::from_str(&attachments)?;
        let referenced: Vec<TextComponent> = serde_json::from_str(&text_components)?;
        let ids = attached.iter().map(|a| a.id).chain(
            referenced
                .iter()
                .filter(|t| t.kind == TextComponentKind::Asset)
                .map(|t| t.id),
        );
        for id in ids {
            let Some(entry) = index.get(&id).map(|&i| &mut entries[i]) else {
                continue;
            };
            if !entry.used_in.iter().any(|c| c.id == conversation) {
                entry.used_in.push(ConversationRef {
                    id: conversation,
                    title: title.clone(),
                });
            }
        }
    }
    Ok(())
}

/// None for a file whose author was never recorded.
pub fn added_by(project: &Project, id: Uuid) -> AppResult<Option<Author>> {
    let (kind, author_id) = project.lock().conn.query_row(
        "SELECT added_by_kind, added_by_id FROM assets WHERE id = ?1",
        params![id.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(parse_author(kind, author_id))
}

/// The author stored in an Asset's `added_by_kind` and `added_by_id` columns.
pub(crate) fn parse_author(kind: Option<String>, id: Option<String>) -> Option<Author> {
    Some(Author {
        kind: AuthorKind::parse(&kind?)?,
        id: id?,
    })
}

/// The file behind an Asset, checked against Project-folder confinement.
pub fn file_path(project: &Project, id: Uuid) -> AppResult<PathBuf> {
    let rel_path: String = project
        .lock()
        .conn
        .query_row(
            "SELECT rel_path FROM assets WHERE id = ?1",
            params![id.to_string()],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("That file is not part of this Project."))?;
    let path = project.paths.resolve(&rel_path)?;
    if !path.is_file() {
        return Err(AppError::new(
            "asset_missing",
            "This file is no longer in the Project folder.",
        ));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::test_support::{temp_project, user};

    #[test]
    fn names_that_could_leave_the_folder_or_fail_on_windows_are_refused() {
        let (dir, project) = temp_project();
        let long = "a".repeat(256);
        let names = [
            "",
            "../../notes.txt",
            "a/b.txt",
            "a\\b.txt",
            "..",
            ".",
            "notes?.txt",
            "notes.",
            "NUL",
            "nul.txt",
            "Com1.json",
            "con .txt",
            &long,
        ];
        for name in names {
            assert_eq!(
                check_name(name).unwrap_err().code,
                "invalid_input",
                "{name}"
            );
        }
        let escaped =
            write_generated(&project, "../../notes.txt", "", b"x", &user(), false).unwrap();
        assert_eq!(escaped.name, "notes.txt");

        let downloaded = dir.path().join("download-4311.tmp");
        std::fs::write(&downloaded, "plot,yield\n1,20\n").unwrap();
        let origin = AssetOrigin::Dataverse {
            file_id: 4311,
            dataset_id: "doi:10.21223/R694DO".into(),
            title: "Integrated management of late blight data".into(),
            url: "https://doi.org/10.21223/R694DO".into(),
        };
        assert!(import_downloaded(&project, downloaded, "../x.csv", &user(), origin).is_err());

        let asset = import_bytes(&project, "field-trial.csv", "text/csv", b"a,b", &user()).unwrap();
        assert!(rename(&project, asset.id, "a/b").is_err());

        for name in [
            "results..final.csv",
            "a...b.json",
            "console.txt",
            "nullable.md",
            ".env",
        ] {
            assert!(check_name(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn only_dropped_files_are_imported() {
        let (dir, project) = temp_project();
        let file = dir.path().join("plots.csv");
        std::fs::write(&file, "plot\n1").unwrap();
        let folder = dir.path().join("photos");
        std::fs::create_dir(&folder).unwrap();
        let dropped = [file.clone(), folder.clone()];

        let imported = import_dropped(&project, &dropped, &dropped, &user()).unwrap();
        assert!(matches!(imported.as_slice(), [Added::Stored(asset)] if asset.name == "plots.csv"));

        let other = dir.path().join("secret.txt");
        std::fs::write(&other, "x").unwrap();
        let err = import_dropped(&project, &[file, other], &dropped, &user()).unwrap_err();
        assert_eq!(err.code, "invalid_input");
        assert_eq!(list(&project, None).unwrap().len(), 1);
    }

    #[test]
    fn replace_keeps_prior_content_including_outside_edits() {
        #[derive(Debug, PartialEq)]
        struct Recorded {
            number: i64,
            reason: String,
            author_kind: Option<String>,
            bytes: Vec<u8>,
        }
        struct Row {
            number: i64,
            hash: String,
            reason: String,
            author_kind: Option<String>,
        }

        let (dir, project) = temp_project();
        let history = |asset_id: Uuid| -> Vec<Recorded> {
            let rows: Vec<Row> = {
                let state = project.lock();
                let mut stmt = state
                    .conn
                    .prepare(
                        "SELECT number, hash, reason, author_kind FROM asset_versions \
                         WHERE asset_id = ?1 ORDER BY number",
                    )
                    .unwrap();
                let mapped = stmt
                    .query_map(params![asset_id.to_string()], |row| {
                        Ok(Row {
                            number: row.get(0)?,
                            hash: row.get(1)?,
                            reason: row.get(2)?,
                            author_kind: row.get(3)?,
                        })
                    })
                    .unwrap();
                mapped.collect::<Result<_, _>>().unwrap()
            };
            rows.into_iter()
                .map(|row| {
                    let hash = versions::Hash::parse(&row.hash).unwrap();
                    let bytes =
                        std::fs::read(versions::content_path(&project, &hash).unwrap()).unwrap();
                    Recorded {
                        number: row.number,
                        reason: row.reason,
                        author_kind: row.author_kind,
                        bytes,
                    }
                })
                .collect()
        };
        let expected =
            |number: i64, reason: &str, author_kind: Option<&str>, bytes: &[u8]| Recorded {
                number,
                reason: reason.into(),
                author_kind: author_kind.map(str::to_string),
                bytes: bytes.to_vec(),
            };

        let incoming = dir.path().join("field-trial.csv");
        std::fs::write(&incoming, b"original").unwrap();
        let Added::Stored(asset) = import(&project, &incoming, &user()).unwrap() else {
            panic!("expected new asset");
        };

        let replace_with = |bytes: &[u8]| {
            std::fs::write(&incoming, bytes).unwrap();
            let Added::Taken(taken) = import(&project, &incoming, &user()).unwrap() else {
                panic!("expected taken name");
            };
            resolve_taken(&project, taken, TakenChoice::Replace)
                .unwrap()
                .unwrap()
        };

        replace_with(b"replaced-1");
        let path = file_path(&project, asset.id).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"replaced-1");
        assert_eq!(
            history(asset.id),
            vec![
                expected(1, "added", Some("user"), b"original"),
                expected(2, "replaced", Some("user"), b"replaced-1"),
            ]
        );

        replace_with(b"replaced-1");
        assert_eq!(history(asset.id).len(), 2);

        // Same byte length as `b"replaced-1"` (10 bytes), written outside Mini-Me without a check.
        std::fs::write(&path, b"excel-edit").unwrap();
        replace_with(b"replaced-2");
        assert_eq!(std::fs::read(&path).unwrap(), b"replaced-2");
        assert_eq!(
            history(asset.id),
            vec![
                expected(1, "added", Some("user"), b"original"),
                expected(2, "replaced", Some("user"), b"replaced-1"),
                expected(3, "changed_outside", None, b"excel-edit"),
                expected(4, "replaced", Some("user"), b"replaced-2"),
            ]
        );

        let pdf = replace_or_write_generated(
            &project,
            "report.pdf",
            "application/pdf",
            b"%PDF-1",
            &user(),
        )
        .unwrap();
        let pdf_again = replace_or_write_generated(
            &project,
            "report.pdf",
            "application/pdf",
            b"%PDF-2",
            &user(),
        )
        .unwrap();
        assert_eq!(pdf_again.id, pdf.id);
        assert_eq!(
            std::fs::read(file_path(&project, pdf.id).unwrap()).unwrap(),
            b"%PDF-2"
        );
        assert_eq!(
            history(pdf.id),
            vec![
                expected(1, "saved", Some("user"), b"%PDF-1"),
                expected(2, "saved", Some("user"), b"%PDF-2"),
            ]
        );
    }
}
