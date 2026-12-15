//! Content-addressed version store (`assets/.versions/<hash>`) and per-Asset version history.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::accounts::settings::MIN_VERSION_LIMIT;
use crate::error::{AppError, AppResult};
use crate::projects::assets::{self, AssetSource};
use crate::projects::store::{Project, ProjectState, parse_id};
use crate::protocol::{Author, new_id, now_ms};

const STORE_DIR: &str = "assets/.versions";
const OPEN_DIR: &str = "assets/.versions/open";
const HASH_HEX_LEN: usize = 64;
const CHUNK_BYTES: usize = 64 * 1024;
const MAX_OPEN_NAME_CHARS: usize = 255;
const KEEP_LATEST_VERSIONS: usize = 3;
const MAX_VERSION_NAME_CHARS: usize = 60;

/// A SHA-256 digest as 64 lowercase ASCII hex characters; safe to join under `assets/.versions/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hash(String);

impl Hash {
    pub fn parse(value: &str) -> AppResult<Self> {
        let valid = value.len() == HASH_HEX_LEN
            && value
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !valid {
            return Err(AppError::invalid_input(
                "Version hash must be 64 lowercase hex characters.",
            ));
        }
        Ok(Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn from_digest(digest: [u8; 32]) -> Self {
        let mut hex = String::with_capacity(HASH_HEX_LEN);
        for byte in digest {
            let _ = write!(hex, "{byte:02x}");
        }
        Self(hex)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredContent {
    pub hash: Hash,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionReason {
    Added,
    Saved,
    Replaced,
    ChangedOutside,
    Restored { from: i64 },
}

impl VersionReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            VersionReason::Added => "added",
            VersionReason::Saved => "saved",
            VersionReason::Replaced => "replaced",
            VersionReason::ChangedOutside => "changed_outside",
            VersionReason::Restored { .. } => "restored",
        }
    }

    pub fn restored_from(&self) -> Option<i64> {
        match self {
            VersionReason::Restored { from } => Some(*from),
            _ => None,
        }
    }
}

pub fn content_path(project: &Project, hash: &Hash) -> AppResult<PathBuf> {
    project
        .paths
        .resolve(&format!("{STORE_DIR}/{}", hash.as_str()))
}

struct TempFile {
    path: PathBuf,
    armed: bool,
}

impl TempFile {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn stream_and_hash(
    mut content: impl Read,
    mut sink: Option<&mut File>,
) -> AppResult<StoredContent> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK_BYTES];
    let mut size_bytes: u64 = 0;
    loop {
        let read = match content.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err.into()),
        };
        if let Some(file) = sink.as_deref_mut() {
            file.write_all(&buf[..read])?;
        }
        hasher.update(&buf[..read]);
        size_bytes += read as u64;
    }
    if let Some(file) = sink {
        file.flush()?;
    }
    let size_bytes =
        i64::try_from(size_bytes).map_err(|_| AppError::storage("File is too large."))?;
    Ok(StoredContent {
        hash: Hash::from_digest(hasher.finalize().into()),
        size_bytes,
    })
}

fn write_and_hash(path: &Path, content: impl Read) -> AppResult<StoredContent> {
    let mut file = File::create(path)?;
    stream_and_hash(content, Some(&mut file))
}

fn hash_file(path: &Path) -> AppResult<StoredContent> {
    stream_and_hash(File::open(path)?, None)
}

/// Nanoseconds since the Unix epoch; preserves sub-millisecond precision on NTFS and ext4.
pub fn file_mtime(path: &Path) -> Option<i64> {
    modified_ns(&std::fs::metadata(path).ok()?)
}

fn modified_ns(meta: &std::fs::Metadata) -> Option<i64> {
    let since = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    i64::try_from(since.as_nanos()).ok()
}

/// Streams `content` into `assets/.versions/<hash>` without taking the Project lock.
pub fn keep(project: &Project, content: impl Read) -> AppResult<StoredContent> {
    let store = project.paths.resolve(STORE_DIR)?;
    std::fs::create_dir_all(&store)?;
    let tmp_path = project
        .paths
        .resolve(&format!("{STORE_DIR}/{}.tmp", new_id()))?;
    let mut temp = TempFile::new(tmp_path);
    let stored = write_and_hash(&temp.path, content)?;
    let destination = content_path(project, &stored.hash)?;
    if destination.is_file() {
        return Ok(stored);
    }
    match std::fs::rename(&temp.path, &destination) {
        Ok(()) => {
            temp.disarm();
            Ok(stored)
        }
        // Another writer stored the same content first.
        Err(_) if destination.is_file() => Ok(stored),
        Err(err) => Err(err.into()),
    }
}

pub fn keep_file(project: &Project, path: &Path) -> AppResult<StoredContent> {
    keep(project, File::open(path)?)
}

pub fn has_versions(conn: &Connection, asset_id: Uuid) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM asset_versions WHERE asset_id = ?1)",
        params![asset_id.to_string()],
        |row| row.get(0),
    )?)
}

fn unreferenced_hashes(
    conn: &Connection,
    hashes: impl IntoIterator<Item = String>,
) -> AppResult<Vec<Hash>> {
    let mut seen = HashSet::new();
    let mut unused = Vec::new();
    for raw in hashes {
        if !seen.insert(raw.clone()) {
            continue;
        }
        let still_used: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM asset_versions \
             WHERE hash = ?1 AND deleted_at IS NULL)",
            params![raw],
            |row| row.get(0),
        )?;
        if !still_used {
            unused.push(Hash::parse(&raw)?);
        }
    }
    Ok(unused)
}

/// Deletes `asset_id`'s version rows and returns stored hashes no other undeleted version uses.
pub fn delete_for_asset(conn: &Connection, asset_id: Uuid) -> AppResult<Vec<Hash>> {
    let id = asset_id.to_string();
    let hashes: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT hash FROM asset_versions \
             WHERE asset_id = ?1 AND deleted_at IS NULL",
        )?;
        let rows = stmt.query_map(params![id], |row| row.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    conn.execute(
        "DELETE FROM asset_versions WHERE asset_id = ?1",
        params![id],
    )?;
    unreferenced_hashes(conn, hashes)
}

pub fn remove_unused_files(project: &Project, hashes: &[Hash]) -> AppResult<()> {
    for hash in hashes {
        let path = content_path(project, hash)?;
        if let Err(err) = std::fs::remove_file(&path)
            && err.kind() != io::ErrorKind::NotFound
        {
            return Err(err.into());
        }
    }
    Ok(())
}

/// Appends the next version unless `stored` matches the Asset's latest; returns its number.
pub fn record(
    conn: &Connection,
    asset_id: Uuid,
    stored: &StoredContent,
    author: Option<&Author>,
    reason: VersionReason,
) -> AppResult<Option<i64>> {
    let asset = asset_id.to_string();
    let latest: Option<(i64, String)> = conn
        .query_row(
            "SELECT number, hash FROM asset_versions WHERE asset_id = ?1 \
             ORDER BY number DESC LIMIT 1",
            params![asset],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let number = match latest {
        Some((_, hash)) if hash == stored.hash.as_str() => return Ok(None),
        Some((number, _)) => number + 1,
        None => 1,
    };
    conn.execute(
        "INSERT INTO asset_versions \
         (id, asset_id, number, hash, size_bytes, created_at, author_kind, author_id, \
          reason, restored_from) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            new_id().to_string(),
            asset,
            number,
            stored.hash.as_str(),
            stored.size_bytes,
            now_ms(),
            author.map(|a| a.kind.as_str()),
            author.map(|a| a.id.as_str()),
            reason.as_str(),
            reason.restored_from(),
        ],
    )?;
    Ok(Some(number))
}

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
            assets::keep_size(&project.lock(), asset_id, disk_size)?;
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
        let added_by = assets::parse_author(asset.added_by_kind, asset.added_by_id);
        let reason = AssetSource::parse(&asset.source)
            .map(assets::creation_reason)
            .unwrap_or(VersionReason::Added);
        record(&tx, asset_id, &stored, added_by.as_ref(), reason)?;
    }
    tx.commit()?;
    Ok(Some(stored.size_bytes))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssetVersion {
    pub id: Uuid,
    pub number: i64,
    pub size_bytes: i64,
    pub created_at: i64,
    pub author: Option<Author>,
    pub reason: String,
    pub restored_from: Option<i64>,
    pub name: Option<String>,
    /// True when deleted or when its stored content is missing from `assets/.versions/`.
    pub deleted: bool,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssetVersions {
    pub asset_id: Uuid,
    pub asset_name: String,
    /// Distinct undeleted stored content on disk, in bytes.
    pub stored_bytes: i64,
    /// True when undeleted versions reached the configured limit since the last Keep-all answer.
    pub limit_due: bool,
    /// Newest first.
    pub versions: Vec<AssetVersion>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VersionSummary {
    pub count: i64,
    pub current_number: i64,
    pub limit_due: bool,
}

fn is_limit_due(active_count: i64, asked_at: Option<i64>, version_limit: u32) -> bool {
    let limit = i64::from(version_limit.max(MIN_VERSION_LIMIT));
    match asked_at {
        None => active_count >= limit,
        Some(asked) => active_count >= asked.saturating_add(limit),
    }
}

fn undeleted_count(conn: &Connection, asset_id: Uuid) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM asset_versions WHERE asset_id = ?1 AND deleted_at IS NULL",
        params![asset_id.to_string()],
        |row| row.get(0),
    )?)
}

fn versions_asked_at(conn: &Connection, asset_id: Uuid) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT versions_asked_at FROM assets WHERE id = ?1",
            params![asset_id.to_string()],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

struct VersionRow {
    id: String,
    number: i64,
    hash: String,
    size_bytes: i64,
    created_at: i64,
    author_kind: Option<String>,
    author_id: Option<String>,
    reason: String,
    restored_from: Option<i64>,
    name: Option<String>,
    deleted_at: Option<i64>,
}

fn load_version_rows(conn: &Connection, asset_id: Uuid) -> AppResult<Vec<VersionRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, number, hash, size_bytes, created_at, author_kind, author_id, \
         reason, restored_from, name, deleted_at \
         FROM asset_versions WHERE asset_id = ?1 ORDER BY number DESC",
    )?;
    let rows = stmt.query_map(params![asset_id.to_string()], |row| {
        Ok(VersionRow {
            id: row.get(0)?,
            number: row.get(1)?,
            hash: row.get(2)?,
            size_bytes: row.get(3)?,
            created_at: row.get(4)?,
            author_kind: row.get(5)?,
            author_id: row.get(6)?,
            reason: row.get(7)?,
            restored_from: row.get(8)?,
            name: row.get(9)?,
            deleted_at: row.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn stored_blob_size(project: &Project, raw_hash: &str) -> Option<i64> {
    let hash = Hash::parse(raw_hash).ok()?;
    let path = content_path(project, &hash).ok()?;
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() {
        return None;
    }
    i64::try_from(meta.len()).ok()
}

pub fn list(project: &Project, asset_id: Uuid, version_limit: u32) -> AppResult<AssetVersions> {
    let (asset, hidden) = assets::find_with_hidden(&project.lock(), asset_id)?;
    if hidden {
        return Err(AppError::not_found(
            "That file is not part of this Project.",
        ));
    }
    check(project, asset_id)?;
    let (rows, asked_at) = {
        let state = project.lock();
        (
            load_version_rows(&state.conn, asset_id)?,
            versions_asked_at(&state.conn, asset_id)?,
        )
    };
    let mut seen_hashes = HashSet::new();
    let mut stored_bytes: i64 = 0;
    let mut versions = Vec::with_capacity(rows.len());
    for (index, row) in rows.into_iter().enumerate() {
        let blob_size = match row.deleted_at {
            Some(_) => None,
            None => stored_blob_size(project, &row.hash),
        };
        if let Some(bytes) = blob_size
            && seen_hashes.insert(row.hash)
        {
            stored_bytes = stored_bytes.saturating_add(bytes);
        }
        versions.push(AssetVersion {
            id: parse_id(&row.id, "ID")?,
            number: row.number,
            size_bytes: row.size_bytes,
            created_at: row.created_at,
            author: assets::parse_author(row.author_kind, row.author_id),
            reason: row.reason,
            restored_from: row.restored_from,
            name: row.name,
            deleted: blob_size.is_none(),
            current: index == 0,
        });
    }
    let active_count = versions.iter().filter(|v| !v.deleted).count() as i64;
    Ok(AssetVersions {
        asset_id,
        asset_name: asset.name,
        stored_bytes,
        limit_due: is_limit_due(active_count, asked_at, version_limit),
        versions,
    })
}

struct SummaryRow {
    asset_id: String,
    asked_at: Option<i64>,
    count: i64,
    current_number: i64,
}

pub fn summaries(
    state: &ProjectState,
    version_limit: u32,
) -> AppResult<HashMap<Uuid, VersionSummary>> {
    let mut stmt = state.conn.prepare(
        "SELECT a.id, a.versions_asked_at, \
         COUNT(CASE WHEN v.deleted_at IS NULL THEN 1 END), \
         COALESCE(MAX(v.number), 0) \
         FROM assets a \
         JOIN asset_versions v ON v.asset_id = a.id \
         GROUP BY a.id, a.versions_asked_at",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(SummaryRow {
            asset_id: row.get(0)?,
            asked_at: row.get(1)?,
            count: row.get(2)?,
            current_number: row.get(3)?,
        })
    })?;
    let mut found = HashMap::new();
    for row in rows {
        let row = row?;
        let limit_due = is_limit_due(row.count, row.asked_at, version_limit);
        found.insert(
            parse_id(&row.asset_id, "ID")?,
            VersionSummary {
                count: row.count,
                current_number: row.current_number,
                limit_due,
            },
        );
    }
    Ok(found)
}

fn visible_rel_path(conn: &Connection, asset_id: Uuid) -> AppResult<String> {
    conn.query_row(
        "SELECT rel_path FROM assets WHERE id = ?1 AND hidden = 0",
        params![asset_id.to_string()],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("That file is not part of this Project."))
}

struct VersionTarget {
    number: i64,
    hash: String,
    deleted_at: Option<i64>,
}

fn load_version_target(
    conn: &Connection,
    asset_id: Uuid,
    version_id: Uuid,
) -> AppResult<VersionTarget> {
    conn.query_row(
        "SELECT number, hash, deleted_at FROM asset_versions WHERE id = ?1 AND asset_id = ?2",
        params![version_id.to_string(), asset_id.to_string()],
        |row| {
            Ok(VersionTarget {
                number: row.get(0)?,
                hash: row.get(1)?,
                deleted_at: row.get(2)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("That version was not found."))
}

fn load_version_with_latest(
    conn: &Connection,
    asset_id: Uuid,
    version_id: Uuid,
) -> AppResult<(VersionTarget, i64)> {
    let target = load_version_target(conn, asset_id, version_id)?;
    let latest: i64 = conn.query_row(
        "SELECT MAX(number) FROM asset_versions WHERE asset_id = ?1",
        params![asset_id.to_string()],
        |row| row.get(0),
    )?;
    Ok((target, latest))
}

fn existing_blob(project: &Project, raw_hash: &str) -> AppResult<(Hash, PathBuf)> {
    let hash = Hash::parse(raw_hash)?;
    let blob_path = content_path(project, &hash)?;
    if !blob_path.is_file() {
        return Err(AppError::new(
            "version_missing",
            "That version's content is no longer in the store.",
        ));
    }
    Ok((hash, blob_path))
}

/// Writes `version_id`'s stored content back to the Asset's file and records a `restored` version.
pub fn restore(
    project: &Project,
    asset_id: Uuid,
    version_id: Uuid,
    author: &Author,
    version_limit: u32,
) -> AppResult<AssetVersions> {
    let rel_path = visible_rel_path(&project.lock().conn, asset_id)?;
    check_before_write(project, asset_id)?;
    let (target, latest) = load_version_with_latest(&project.lock().conn, asset_id, version_id)?;
    if target.deleted_at.is_some() {
        return Err(AppError::invalid_input(
            "That version was deleted and cannot be restored.",
        ));
    }
    if target.number == latest {
        return Err(AppError::invalid_input(
            "That version is already the current version.",
        ));
    }

    let (hash, blob_path) = existing_blob(project, &target.hash)?;
    let destination = project.paths.resolve(&rel_path)?;
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let copied = std::fs::copy(&blob_path, &destination)?;
    let size_bytes = i64::try_from(copied).map_err(|_| AppError::storage("File is too large."))?;
    let mtime = file_mtime(&destination);

    let stored = StoredContent { hash, size_bytes };
    {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE assets SET size_bytes = ?1, checked_modified_at = ?2 WHERE id = ?3",
            params![stored.size_bytes, mtime, asset_id.to_string()],
        )?;
        record(
            &tx,
            asset_id,
            &stored,
            Some(author),
            VersionReason::Restored {
                from: target.number,
            },
        )?;
        tx.commit()?;
    }
    list(project, asset_id, version_limit)
}

fn open_copy_name(asset_name: &str, number: i64) -> String {
    let (stem, extension) = assets::split_extension(asset_name);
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
        let (asset, hidden) = assets::find_with_hidden(&state, asset_id)?;
        if hidden {
            return Err(AppError::not_found(
                "That file is not part of this Project.",
            ));
        }
        let target = load_version_target(&state.conn, asset_id, version_id)?;
        (asset.name, target)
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

struct UndeletedVersion {
    id: String,
    number: i64,
    hash: String,
    name: Option<String>,
}

fn load_undeleted_versions(conn: &Connection, asset_id: Uuid) -> AppResult<Vec<UndeletedVersion>> {
    let mut stmt = conn.prepare(
        "SELECT id, number, hash, name FROM asset_versions \
         WHERE asset_id = ?1 AND deleted_at IS NULL ORDER BY number DESC",
    )?;
    let rows = stmt.query_map(params![asset_id.to_string()], |row| {
        Ok(UndeletedVersion {
            id: row.get(0)?,
            number: row.get(1)?,
            hash: row.get(2)?,
            name: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Marks `version_id` deleted while keeping its history row, removing stored content only if no
/// other undeleted version uses its hash.
pub fn delete_version(
    project: &Project,
    asset_id: Uuid,
    version_id: Uuid,
    version_limit: u32,
) -> AppResult<AssetVersions> {
    let orphaned = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        visible_rel_path(&tx, asset_id)?;
        let (target, latest) = load_version_with_latest(&tx, asset_id, version_id)?;
        if target.number == 1 {
            return Err(AppError::invalid_input("The Original cannot be deleted."));
        }
        if target.number == latest {
            return Err(AppError::invalid_input(
                "The current version cannot be deleted.",
            ));
        }
        let orphaned = if target.deleted_at.is_none() {
            tx.execute(
                "UPDATE asset_versions SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
                params![now_ms(), version_id.to_string()],
            )?;
            let limit = i64::from(version_limit.max(MIN_VERSION_LIMIT));
            if undeleted_count(&tx, asset_id)? < limit {
                tx.execute(
                    "UPDATE assets SET versions_asked_at = NULL WHERE id = ?1",
                    params![asset_id.to_string()],
                )?;
            }
            unreferenced_hashes(&tx, [target.hash])?
        } else {
            Vec::new()
        };
        tx.commit()?;
        orphaned
    };
    remove_unused_files(project, &orphaned)?;
    list(project, asset_id, version_limit)
}

/// Deletes stored content of every version except the Original, the latest 3 undeleted and named
/// versions.
pub fn delete_older(
    project: &Project,
    asset_id: Uuid,
    version_limit: u32,
) -> AppResult<AssetVersions> {
    let orphaned = {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        visible_rel_path(&tx, asset_id)?;
        let undeleted = load_undeleted_versions(&tx, asset_id)?;
        let deleted_at = now_ms();
        let mut removed_hashes = Vec::new();
        for (index, version) in undeleted.into_iter().enumerate() {
            let keep = index < KEEP_LATEST_VERSIONS
                || version.number == 1
                || version
                    .name
                    .as_deref()
                    .is_some_and(|n| !n.trim().is_empty());
            if keep {
                continue;
            }
            tx.execute(
                "UPDATE asset_versions SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
                params![deleted_at, version.id],
            )?;
            removed_hashes.push(version.hash);
        }
        let remaining = undeleted_count(&tx, asset_id)?;
        let limit = i64::from(version_limit.max(MIN_VERSION_LIMIT));
        let next_asked_at = (remaining >= limit).then_some(remaining);
        tx.execute(
            "UPDATE assets SET versions_asked_at = ?1 WHERE id = ?2",
            params![next_asked_at, asset_id.to_string()],
        )?;
        let orphaned = unreferenced_hashes(&tx, removed_hashes)?;
        tx.commit()?;
        orphaned
    };
    remove_unused_files(project, &orphaned)?;
    list(project, asset_id, version_limit)
}

/// Records the current undeleted version count so the limit question returns only after another
/// `version_limit` versions.
pub fn keep_all(project: &Project, asset_id: Uuid, version_limit: u32) -> AppResult<AssetVersions> {
    {
        let state = project.lock();
        let tx = state.conn.unchecked_transaction()?;
        visible_rel_path(&tx, asset_id)?;
        let count = undeleted_count(&tx, asset_id)?;
        tx.execute(
            "UPDATE assets SET versions_asked_at = ?1 WHERE id = ?2",
            params![count, asset_id.to_string()],
        )?;
        tx.commit()?;
    }
    list(project, asset_id, version_limit)
}

fn parse_version_name(typed: &str) -> AppResult<Option<&str>> {
    let trimmed = typed.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_VERSION_NAME_CHARS {
        return Err(AppError::invalid_input(format!(
            "A version name can be at most {MAX_VERSION_NAME_CHARS} characters. Choose a shorter name."
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(AppError::invalid_input(
            "A version name cannot contain line breaks or control characters.",
        ));
    }
    Ok(Some(trimmed))
}

/// Sets or clears a version's name (empty removes it) without changing its number or content.
pub fn name(
    project: &Project,
    asset_id: Uuid,
    version_id: Uuid,
    typed: &str,
    version_limit: u32,
) -> AppResult<AssetVersions> {
    let parsed = parse_version_name(typed)?;
    let target = {
        let state = project.lock();
        visible_rel_path(&state.conn, asset_id)?;
        load_version_target(&state.conn, asset_id, version_id)?
    };
    if target.deleted_at.is_some() {
        return Err(AppError::invalid_input(
            "A deleted version cannot be named.",
        ));
    }
    existing_blob(project, &target.hash)?;
    let updated = project.lock().conn.execute(
        "UPDATE asset_versions SET name = ?1 WHERE id = ?2 AND asset_id = ?3 \
         AND deleted_at IS NULL",
        params![parsed, version_id.to_string(), asset_id.to_string()],
    )?;
    if updated == 0 {
        return Err(AppError::invalid_input(
            "A deleted version cannot be named.",
        ));
    }
    list(project, asset_id, version_limit)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StaleFileRead {
    pub message_id: Uuid,
    pub asset_id: Uuid,
    pub asset_name: String,
    pub version_id: Uuid,
    pub version_number: i64,
}

/// Syncs `asset_id` with disk and records its current version against `message_id`.
pub fn record_read(project: &Project, message_id: Uuid, asset_id: Uuid) -> AppResult<()> {
    check(project, asset_id)?;
    let state = project.lock();
    let version_id: Option<String> = state
        .conn
        .query_row(
            "SELECT id FROM asset_versions WHERE asset_id = ?1 ORDER BY number DESC LIMIT 1",
            params![asset_id.to_string()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(version_id) = version_id else {
        return Ok(());
    };
    state.conn.execute(
        "INSERT OR IGNORE INTO message_file_versions (message_id, version_id) VALUES (?1, ?2)",
        params![message_id.to_string(), version_id],
    )?;
    Ok(())
}

struct ReadRow {
    message_id: String,
    asset_id: String,
    asset_name: String,
    version_id: String,
    version_number: i64,
    read_hash: String,
}

fn conversation_read_assets(state: &ProjectState, conversation_id: Uuid) -> AppResult<Vec<Uuid>> {
    state.require_conversation(conversation_id)?;
    let mut stmt = state.conn.prepare(
        "SELECT DISTINCT a.id \
         FROM messages m \
         JOIN message_file_versions mfv ON mfv.message_id = m.id \
         JOIN asset_versions v ON v.id = mfv.version_id \
         JOIN assets a ON a.id = v.asset_id \
         WHERE m.conversation_id = ?1 AND a.hidden = 0",
    )?;
    let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
        row.get::<_, String>(0)
    })?;
    let mut ids = Vec::new();
    for row in rows {
        ids.push(parse_id(&row?, "ID")?);
    }
    Ok(ids)
}

fn load_conversation_reads(conn: &Connection, conversation_id: Uuid) -> AppResult<Vec<ReadRow>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, a.id, a.name, rv.id, rv.number, rv.hash \
         FROM messages m \
         JOIN message_file_versions mfv ON mfv.message_id = m.id \
         JOIN asset_versions rv ON rv.id = mfv.version_id \
         JOIN assets a ON a.id = rv.asset_id \
         WHERE m.conversation_id = ?1 AND a.hidden = 0 \
         ORDER BY m.rowid, a.id, rv.number DESC",
    )?;
    let rows = stmt.query_map(params![conversation_id.to_string()], |row| {
        Ok(ReadRow {
            message_id: row.get(0)?,
            asset_id: row.get(1)?,
            asset_name: row.get(2)?,
            version_id: row.get(3)?,
            version_number: row.get(4)?,
            read_hash: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn load_current_hashes(
    conn: &Connection,
    asset_ids: &HashSet<Uuid>,
) -> AppResult<HashMap<Uuid, String>> {
    let mut stmt = conn.prepare(
        "SELECT hash FROM asset_versions WHERE asset_id = ?1 ORDER BY number DESC LIMIT 1",
    )?;
    let mut hashes = HashMap::with_capacity(asset_ids.len());
    for &asset_id in asset_ids {
        let hash: Option<String> = stmt
            .query_row(params![asset_id.to_string()], |row| row.get(0))
            .optional()?;
        if let Some(hash) = hash {
            hashes.insert(asset_id, hash);
        }
    }
    Ok(hashes)
}

/// Returns each reply's read files whose read content hash differs from the file's current hash.
pub fn stale_reads(project: &Project, conversation_id: Uuid) -> AppResult<Vec<StaleFileRead>> {
    let asset_ids = conversation_read_assets(&project.lock(), conversation_id)?;
    if asset_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut present = HashSet::new();
    for asset_id in asset_ids {
        match check(project, asset_id) {
            Ok(Some(_)) => {
                present.insert(asset_id);
            }
            Ok(None) => {}
            Err(error) if error.code == "not_found" => {}
            Err(error) => return Err(error),
        }
    }
    if present.is_empty() {
        return Ok(Vec::new());
    }
    let (reads, current_hashes) = {
        let state = project.lock();
        (
            load_conversation_reads(&state.conn, conversation_id)?,
            load_current_hashes(&state.conn, &present)?,
        )
    };
    let mut seen = HashSet::new();
    let mut stale = Vec::new();
    for row in reads {
        let message_id = parse_id(&row.message_id, "ID")?;
        let asset_id = parse_id(&row.asset_id, "ID")?;
        if !present.contains(&asset_id) || !seen.insert((message_id, asset_id)) {
            continue;
        }
        if current_hashes
            .get(&asset_id)
            .is_some_and(|current| *current != row.read_hash)
        {
            stale.push(StaleFileRead {
                message_id,
                asset_id,
                asset_name: row.asset_name,
                version_id: parse_id(&row.version_id, "ID")?,
                version_number: row.version_number,
            });
        }
    }
    Ok(stale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::settings::DEFAULT_VERSION_LIMIT;
    use crate::projects::test_support::{temp_project, user};

    #[test]
    fn non_hex_hashes_are_refused_and_stored_content_reads_back_byte_for_byte() {
        let valid = "a".repeat(64);
        assert_eq!(Hash::parse(&valid).unwrap().as_str(), valid);

        let too_short = "a".repeat(63);
        let too_long = "a".repeat(65);
        let uppercase = format!("A{}", "a".repeat(63));
        let non_hex = format!("g{}", "a".repeat(63));
        let traversal = format!("../{}", "a".repeat(61));
        let slash = format!("a/{}", "a".repeat(62));
        for bad in [
            "", &too_short, &too_long, &uppercase, &non_hex, &traversal, &slash,
        ] {
            assert_eq!(Hash::parse(bad).unwrap_err().code, "invalid_input", "{bad}");
        }

        let (_dir, project) = temp_project();
        let bytes: Vec<u8> = (0u8..=255).cycle().take(CHUNK_BYTES + 17).collect();
        let stored = keep(&project, bytes.as_slice()).unwrap();
        assert_eq!(stored.size_bytes, bytes.len() as i64);
        assert_eq!(Hash::parse(stored.hash.as_str()).unwrap(), stored.hash);

        let path = content_path(&project, &stored.hash).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);

        let again = keep(&project, bytes.as_slice()).unwrap();
        assert_eq!(again, stored);

        let store_dir = project.paths.resolve(STORE_DIR).unwrap();
        let entries: Vec<String> = std::fs::read_dir(&store_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec![stored.hash.as_str().to_string()]);

        let asset_id = new_id();
        let author = user();
        let state = project.lock();
        state
            .conn
            .execute(
                "INSERT INTO assets \
                 (id, name, media_type, size_bytes, source, rel_path, created_at) \
                 VALUES (?1, 'trial.bin', 'application/octet-stream', ?2, 'upload', \
                         'assets/trial.bin', 1)",
                params![asset_id.to_string(), stored.size_bytes],
            )
            .unwrap();
        assert_eq!(
            record(
                &state.conn,
                asset_id,
                &stored,
                Some(&author),
                VersionReason::Added,
            )
            .unwrap(),
            Some(1)
        );
        assert_eq!(
            record(
                &state.conn,
                asset_id,
                &stored,
                Some(&author),
                VersionReason::Replaced,
            )
            .unwrap(),
            None
        );

        drop(state);
        let updated = keep(&project, b"next content".as_slice()).unwrap();
        let state = project.lock();
        assert_eq!(
            record(
                &state.conn,
                asset_id,
                &updated,
                Some(&author),
                VersionReason::Replaced,
            )
            .unwrap(),
            Some(2)
        );
    }

    #[test]
    fn restoring_writes_original_bytes_and_adds_a_version_without_changing_others() {
        let (_dir, project) = temp_project();
        let author = user();
        let asset = assets::replace_or_write_generated(
            &project,
            "trial.csv",
            "text/csv",
            b"original-bytes",
            &author,
        )
        .unwrap();
        assets::replace_or_write_generated(
            &project,
            "trial.csv",
            "text/csv",
            b"second-bytes",
            &author,
        )
        .unwrap();
        assets::replace_or_write_generated(
            &project,
            "trial.csv",
            "text/csv",
            b"third-bytes",
            &author,
        )
        .unwrap();

        let store_files = || -> Vec<String> {
            let dir = project.paths.resolve(STORE_DIR).unwrap();
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };

        let mut before = list(&project, asset.id, DEFAULT_VERSION_LIMIT).unwrap();
        assert_eq!(before.versions.len(), 3);
        let original_id = before.versions[2].id;
        let second_id = before.versions[1].id;
        let blobs_before = store_files();

        let after = restore(
            &project,
            asset.id,
            original_id,
            &author,
            DEFAULT_VERSION_LIMIT,
        )
        .unwrap();
        let file = assets::file_path(&project, asset.id).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"original-bytes");
        assert_eq!(store_files(), blobs_before);
        assert_eq!(after.stored_bytes, before.stored_bytes);
        assert_eq!(after.versions.len(), 4);

        let restored = &after.versions[0];
        assert_eq!(restored.number, 4);
        assert!(restored.current);
        assert!(!restored.deleted);
        assert_eq!(restored.reason, "restored");
        assert_eq!(restored.restored_from, Some(1));
        assert_eq!(restored.author.as_ref(), Some(&author));
        assert_eq!(restored.size_bytes, b"original-bytes".len() as i64);

        before.versions[0].current = false;
        assert_eq!(&after.versions[1..], before.versions.as_slice());

        assert_eq!(
            restore(
                &project,
                asset.id,
                restored.id,
                &author,
                DEFAULT_VERSION_LIMIT,
            )
            .unwrap_err()
            .code,
            "invalid_input"
        );

        let repeat = restore(
            &project,
            asset.id,
            original_id,
            &author,
            DEFAULT_VERSION_LIMIT,
        )
        .unwrap();
        assert_eq!(repeat.versions.len(), 4);
        assert_eq!(std::fs::read(&file).unwrap(), b"original-bytes");

        project
            .lock()
            .conn
            .execute(
                "UPDATE asset_versions SET deleted_at = 1 WHERE id = ?1",
                params![second_id.to_string()],
            )
            .unwrap();
        assert_eq!(
            restore(
                &project,
                asset.id,
                second_id,
                &author,
                DEFAULT_VERSION_LIMIT,
            )
            .unwrap_err()
            .code,
            "invalid_input"
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"original-bytes");
    }

    #[test]
    fn deleting_versions_keeps_original_named_latest_and_shared_content() {
        let (_dir, project) = temp_project();
        let author = user();
        let contents: [&[u8]; 9] = [
            b"orig",
            b"unique-2",
            b"shared-self",
            b"named-4",
            b"unique-5",
            b"shared-other",
            b"keep-7",
            b"shared-self",
            b"keep-9",
        ];
        let mut asset_a = None;
        for bytes in contents {
            asset_a = Some(
                assets::replace_or_write_generated(
                    &project,
                    "trial.csv",
                    "text/csv",
                    bytes,
                    &author,
                )
                .unwrap(),
            );
        }
        let asset_a = asset_a.unwrap();
        let asset_b = assets::replace_or_write_generated(
            &project,
            "other.csv",
            "text/csv",
            b"shared-other",
            &author,
        )
        .unwrap();

        let blob = |bytes: &[u8]| {
            let hash = Hash::from_digest(Sha256::digest(bytes).into());
            content_path(&project, &hash).unwrap()
        };
        let version_id = |versions: &AssetVersions, number: i64| {
            versions
                .versions
                .iter()
                .find(|v| v.number == number)
                .unwrap()
                .id
        };

        let initial = list(&project, asset_a.id, DEFAULT_VERSION_LIMIT).unwrap();
        assert_eq!(initial.versions.len(), 9);
        project
            .lock()
            .conn
            .execute(
                "UPDATE asset_versions SET name = 'After cleaning' WHERE id = ?1",
                params![version_id(&initial, 4).to_string()],
            )
            .unwrap();

        assert_eq!(
            delete_version(
                &project,
                asset_a.id,
                version_id(&initial, 1),
                DEFAULT_VERSION_LIMIT,
            )
            .unwrap_err()
            .code,
            "invalid_input"
        );
        assert_eq!(
            delete_version(
                &project,
                asset_a.id,
                version_id(&initial, 9),
                DEFAULT_VERSION_LIMIT,
            )
            .unwrap_err()
            .code,
            "invalid_input"
        );

        let after_v2 = delete_version(
            &project,
            asset_a.id,
            version_id(&initial, 2),
            DEFAULT_VERSION_LIMIT,
        )
        .unwrap();
        assert_eq!(after_v2.versions.len(), 9);
        let v2_before = initial.versions.iter().find(|v| v.number == 2).unwrap();
        let v2_after = after_v2.versions.iter().find(|v| v.number == 2).unwrap();
        assert!(v2_after.deleted);
        assert_eq!(v2_after.id, v2_before.id);
        assert_eq!(v2_after.created_at, v2_before.created_at);
        assert_eq!(v2_after.size_bytes, v2_before.size_bytes);
        assert_eq!(v2_after.author, v2_before.author);
        assert_eq!(v2_after.reason, v2_before.reason);
        assert!(!blob(b"unique-2").exists());

        let after_v3 = delete_version(
            &project,
            asset_a.id,
            version_id(&initial, 3),
            DEFAULT_VERSION_LIMIT,
        )
        .unwrap();
        let v3_after = after_v3.versions.iter().find(|v| v.number == 3).unwrap();
        let v8_after = after_v3.versions.iter().find(|v| v.number == 8).unwrap();
        assert!(v3_after.deleted);
        assert!(!v8_after.deleted);
        assert!(blob(b"shared-self").is_file());
        let v8_copy = open_copy(&project, asset_a.id, v8_after.id).unwrap();
        assert_eq!(std::fs::read(&v8_copy).unwrap(), b"shared-self");
        clear_open_copies(&project);
        assert!(!v8_copy.exists());

        let after_older = delete_older(&project, asset_a.id, DEFAULT_VERSION_LIMIT).unwrap();
        assert_eq!(after_older.versions.len(), 9);
        let mut kept: Vec<i64> = after_older
            .versions
            .iter()
            .filter(|v| !v.deleted)
            .map(|v| v.number)
            .collect();
        kept.sort();
        assert_eq!(kept, vec![1, 4, 7, 8, 9]);
        let mut deleted: Vec<i64> = after_older
            .versions
            .iter()
            .filter(|v| v.deleted)
            .map(|v| v.number)
            .collect();
        deleted.sort();
        assert_eq!(deleted, vec![2, 3, 5, 6]);

        assert!(!blob(b"unique-5").exists());
        assert!(blob(b"shared-other").is_file());
        assert!(
            !list(&project, asset_b.id, DEFAULT_VERSION_LIMIT)
                .unwrap()
                .versions[0]
                .deleted
        );
        for surviving in [
            b"orig".as_slice(),
            b"named-4",
            b"keep-7",
            b"shared-self",
            b"keep-9",
        ] {
            assert!(blob(surviving).is_file());
        }
    }
}
