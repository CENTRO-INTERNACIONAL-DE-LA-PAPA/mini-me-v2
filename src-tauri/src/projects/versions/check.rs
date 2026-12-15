//! Detecting outside edits and preparing read-only copies for opening earlier versions.

use std::io;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::store::Project;

use super::{
    StoredContent, VersionReason, content_path, existing_blob, has_versions, hash_file, keep_file,
    load_version_target, modified_ns, parse_author, record, visible_asset_name,
};

const OPEN_DIR: &str = "assets/.versions/open";
const MAX_OPEN_NAME_CHARS: usize = 255;

struct CheckedAsset {
    rel_path: String,
    size_bytes: i64,
    checked_modified_at: Option<i64>,
    hidden: bool,
    source: String,
    added_by_kind: Option<String>,
    added_by_id: Option<String>,
    has_versions: bool,
}

fn load_checked_asset(conn: &Connection, asset_id: Uuid) -> AppResult<CheckedAsset> {
    let id = asset_id.to_string();
    conn.query_row(
        "SELECT rel_path, size_bytes, checked_modified_at, hidden, source, \
         added_by_kind, added_by_id, \
         EXISTS (SELECT 1 FROM asset_versions WHERE asset_id = ?1) \
         FROM assets WHERE id = ?1",
        params![id],
        |row| {
            Ok(CheckedAsset {
                rel_path: row.get(0)?,
                size_bytes: row.get(1)?,
                checked_modified_at: row.get(2)?,
                hidden: row.get(3)?,
                source: row.get(4)?,
                added_by_kind: row.get(5)?,
                added_by_id: row.get(6)?,
                has_versions: row.get(7)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("That file is not part of this Project."))
}

fn hash_and_keep_if_missing(project: &Project, path: &Path) -> AppResult<StoredContent> {
    let hashed = hash_file(path)?;
    if content_path(project, &hashed.hash)?.is_file() {
        Ok(hashed)
    } else {
        keep_file(project, path)
    }
}

/// Syncs `asset_id` with its file on disk, recording `changed_outside` (or its Original) for
/// visible Assets; returns `None` when the file is missing.
pub fn check(project: &Project, asset_id: Uuid) -> AppResult<Option<i64>> {
    check_asset(project, asset_id, true)
}

/// Like `check`, but always hashes a present visible file so a same-tick external edit is kept
/// before overwriting it.
pub fn check_before_write(project: &Project, asset_id: Uuid) -> AppResult<Option<i64>> {
    check_asset(project, asset_id, false)
}

fn check_asset(
    project: &Project,
    asset_id: Uuid,
    skip_if_unchanged: bool,
) -> AppResult<Option<i64>> {
    let asset = load_checked_asset(&project.lock().conn, asset_id)?;
    let path = project.paths.resolve(&asset.rel_path)?;
    let meta = match std::fs::metadata(&path) {
        Ok(meta) if meta.is_file() => meta,
        Ok(_) => return Ok(None),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    let disk_size =
        i64::try_from(meta.len()).map_err(|_| AppError::storage("File is too large."))?;
    let disk_mtime = modified_ns(&meta);
    if asset.hidden {
        if disk_size != asset.size_bytes {
            project.lock().conn.execute(
                "UPDATE assets SET size_bytes = ?1 WHERE id = ?2 AND size_bytes != ?1",
                params![disk_size, asset_id.to_string()],
            )?;
        }
        return Ok(Some(disk_size));
    }
    if skip_if_unchanged
        && asset.has_versions
        && asset.size_bytes == disk_size
        && asset.checked_modified_at.is_some()
        && asset.checked_modified_at == disk_mtime
    {
        return Ok(Some(disk_size));
    }

    let stored = hash_and_keep_if_missing(project, &path)?;
    let state = project.lock();
    let tx = state.conn.unchecked_transaction()?;
    // Store the pre-hash mtime so an edit made during hashing is caught on the next check.
    tx.execute(
        "UPDATE assets SET size_bytes = ?1, checked_modified_at = ?2 WHERE id = ?3",
        params![stored.size_bytes, disk_mtime, asset_id.to_string()],
    )?;
    if has_versions(&tx, asset_id)? {
        record(&tx, asset_id, &stored, None, VersionReason::ChangedOutside)?;
    } else {
        let added_by = parse_author(asset.added_by_kind, asset.added_by_id);
        let reason = if asset.source == "generated" {
            VersionReason::Saved
        } else {
            VersionReason::Added
        };
        record(&tx, asset_id, &stored, added_by.as_ref(), reason)?;
    }
    tx.commit()?;
    Ok(Some(stored.size_bytes))
}

fn open_copy_name(asset_name: &str, number: i64) -> String {
    let (stem, extension) = match asset_name.rfind('.') {
        Some(dot) if dot > 0 => (&asset_name[..dot], Some(&asset_name[dot + 1..])),
        _ => (asset_name, None),
    };
    let extension = extension.filter(|ext| !ext.is_empty());
    let suffix = match extension {
        Some(ext) => format!(" (Version {number}).{ext}"),
        None => format!(" (Version {number})"),
    };
    let max_stem = MAX_OPEN_NAME_CHARS.saturating_sub(suffix.chars().count());
    if max_stem == 0 {
        return format!("Version {number}");
    }
    let truncated: String = stem.chars().take(max_stem).collect();
    let kept = if stem.chars().count() > max_stem {
        truncated.trim_end_matches([' ', '.'])
    } else {
        truncated.as_str()
    };
    if kept.is_empty() {
        match extension {
            Some(ext) => format!("Version {number}.{ext}"),
            None => format!("Version {number}"),
        }
    } else {
        format!("{kept}{suffix}")
    }
}

#[cfg(unix)]
fn clear_readonly(perms: &mut std::fs::Permissions) {
    perms.set_mode(perms.mode() | 0o200);
}

// Windows toggles only the read-only attribute; Unix sets owner-write above.
#[cfg(not(unix))]
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(perms: &mut std::fs::Permissions) {
    perms.set_readonly(false);
}

fn make_writable(path: &Path) {
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && !meta.file_type().is_symlink()
    {
        let mut perms = meta.permissions();
        if perms.readonly() {
            clear_readonly(&mut perms);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
}

fn remove_readonly_file(path: &Path) -> io::Result<()> {
    make_writable(path);
    std::fs::remove_file(path)
}

/// Writes a read-only copy of `version_id` under `assets/.versions/open/` without altering the
/// Asset or its history.
pub fn open_copy(project: &Project, asset_id: Uuid, version_id: Uuid) -> AppResult<PathBuf> {
    let (asset_name, target) = {
        let state = project.lock();
        let asset_name = visible_asset_name(&state.conn, asset_id)?;
        let target = load_version_target(&state.conn, asset_id, version_id)?;
        (asset_name, target)
    };
    if target.deleted_at.is_some() {
        return Err(AppError::invalid_input(
            "That version was deleted and cannot be opened.",
        ));
    }

    let (_, blob_path) = existing_blob(project, &target.hash)?;
    let open_dir = project.paths.resolve(OPEN_DIR)?;
    let copy_name = open_copy_name(&asset_name, target.number);
    let destination = project.paths.resolve(&format!("{OPEN_DIR}/{copy_name}"))?;
    std::fs::create_dir_all(&open_dir)?;
    if let Err(err) = remove_readonly_file(&destination)
        && err.kind() != io::ErrorKind::NotFound
    {
        return Err(err.into());
    }
    std::fs::copy(&blob_path, &destination)?;
    let mut perms = std::fs::metadata(&destination)?.permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&destination, perms)?;
    Ok(destination)
}

fn clear_open_dir(dir: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return;
    };
    if !meta.file_type().is_dir() {
        return;
    }
    make_writable(dir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            clear_open_dir(&path);
        } else {
            let _ = remove_readonly_file(&path);
        }
    }
    let _ = std::fs::remove_dir(dir);
}

/// Best-effort removal of read-only open copies from an earlier run; a file held open stays until
/// the next Project open.
pub fn clear_open_copies(project: &Project) {
    if let Ok(dir) = project.paths.resolve(OPEN_DIR) {
        clear_open_dir(&dir);
    }
}

/// Clears read-only open copies before deleting a Project folder on Windows.
pub fn clear_open_copies_in(folder: &Path) {
    clear_open_dir(&folder.join(OPEN_DIR));
}
