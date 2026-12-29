//! The per-Project Asset registry. A visible Asset's file is `assets/<name>`, a hidden one's
//! `assets/.hidden/<name>`; names are unique among each, ignoring case.

pub mod files;
pub mod import;
pub mod names;

use std::path::{Path, PathBuf};

use import::import_bytes;
use names::{check_name, free_name, free_name_except, generated_name, renamed, taken_names};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::pdf_library;
use crate::projects::store::{Project, ProjectState, parse_id};
use crate::projects::versions::{self, StoredContent, VersionReason};
use crate::protocol::{AssetRef, Author, AuthorKind, new_id, now_ms};

/// The largest file a Trait may write with `asset.write`.
pub const MAX_WRITE_BYTES: usize = 32 * 1024 * 1024;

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

    fn parse(value: &str) -> Option<Self> {
        [
            AssetSource::Upload,
            AssetSource::Generated,
            AssetSource::Dataverse,
        ]
        .into_iter()
        .find(|source| source.as_str() == value)
    }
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
    let extracted = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        let extracted = pdf_library::delete_for_asset(&tx, asset.id)?;
        let reason = refill_reason(source, versions::has_versions(&tx, asset.id)?);
        versions::record_file(&tx, asset.id, &stored, mtime, Some(author), reason)?;
        tx.commit()?;
        extracted
    };
    remove_extracted(project, extracted)?;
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
    let result = point_to(project, asset.id, name, &rel_path, user);
    if result.is_err() && !adopted {
        let _ = std::fs::remove_file(&destination);
    }
    result
}

/// Makes the file at `rel_path` the Asset's, recording its content as a version.
fn point_to(
    project: &Project,
    id: Uuid,
    name: String,
    rel_path: &str,
    user: &Author,
) -> AppResult<AssetRef> {
    let path = project.paths.resolve(rel_path)?;
    let stored = versions::keep_file(project, &path)?;
    let mtime = versions::file_mtime(&path);
    let media_type = media_type_of(&name);
    let extracted = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        let extracted = pdf_library::delete_for_asset(&tx, id)?;
        tx.execute(
            "UPDATE assets SET name = ?1, rel_path = ?2, media_type = ?3 WHERE id = ?4",
            params![name, rel_path, media_type, id.to_string()],
        )?;
        let reason = refill_reason(AssetSource::Upload, versions::has_versions(&tx, id)?);
        versions::record_file(&tx, id, &stored, mtime, Some(user), reason)?;
        tx.commit()?;
        extracted
    };
    remove_extracted(project, extracted)?;
    Ok(AssetRef {
        id,
        name,
        media_type,
        size_bytes: stored.size_bytes,
    })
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

fn remove_extracted(project: &Project, extracted: Option<Uuid>) -> AppResult<()> {
    let Some(extracted_id) = extracted else {
        return Ok(());
    };
    match remove(project, extracted_id) {
        Ok(()) => Ok(()),
        Err(error) if error.code == "not_found" => Ok(()),
        Err(error) => Err(error),
    }
}

/// Deletes the file and its versions, keeping its record so references show it as missing.
pub fn delete(project: &Project, id: Uuid) -> AppResult<()> {
    let path = present_file_path(project, id)?;
    if let Some(path) = path {
        std::fs::remove_file(path)?;
    }
    let (orphaned, extracted) = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        let extracted = pdf_library::delete_for_asset(&tx, id)?;
        let orphaned = versions::delete_for_asset(&tx, id)?;
        tx.execute(
            "UPDATE assets SET checked_modified_at = NULL, versions_asked_at = NULL WHERE id = ?1",
            params![id.to_string()],
        )?;
        tx.commit()?;
        (orphaned, extracted)
    };
    versions::remove_unused_files(project, &orphaned)?;
    remove_extracted(project, extracted)?;
    Ok(())
}

/// Removes a generated Asset that could not be attached to its reply, with its file and versions.
pub fn remove(project: &Project, id: Uuid) -> AppResult<()> {
    let path = present_file_path(project, id)?;
    let (orphaned, extracted) = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        let extracted = pdf_library::delete_for_asset(&tx, id)?;
        let orphaned = versions::delete_for_asset(&tx, id)?;
        tx.execute("DELETE FROM assets WHERE id = ?1", params![id.to_string()])?;
        tx.commit()?;
        (orphaned, extracted)
    };
    versions::remove_unused_files(project, &orphaned)?;
    if let Some(path) = path {
        std::fs::remove_file(path)?;
    }
    remove_extracted(project, extracted)?;
    Ok(())
}

fn creation_reason(source: AssetSource) -> VersionReason {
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

/// None for a file whose author was never recorded.
pub fn added_by(project: &Project, id: Uuid) -> AppResult<Option<Author>> {
    let (kind, author_id) = project.lock().conn.query_row(
        "SELECT added_by_kind, added_by_id FROM assets WHERE id = ?1",
        params![id.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(author(kind, author_id))
}

/// The author stored in an Asset's `added_by_kind` and `added_by_id` columns.
fn author(kind: Option<String>, id: Option<String>) -> Option<Author> {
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
    use super::import::{Added, import_downloaded, import_dropped};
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
}
