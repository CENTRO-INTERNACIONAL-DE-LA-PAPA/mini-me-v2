//! Content-addressed version store (`assets/.versions/<hash>`) and per-Asset version history.

mod check;
mod history;
mod reads;

pub use check::{check, check_before_write, clear_open_copies, clear_open_copies_in, open_copy};
pub use history::{delete_older, delete_version, keep_all, list, name, restore, summaries};
pub use reads::{record_read, stale_reads};

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::store::Project;
use crate::protocol::{Author, AuthorKind, new_id, now_ms};

const STORE_DIR: &str = "assets/.versions";
const HASH_HEX_LEN: usize = 64;
const CHUNK_BYTES: usize = 64 * 1024;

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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StaleFileRead {
    pub message_id: Uuid,
    pub asset_id: Uuid,
    pub asset_name: String,
    pub version_id: Uuid,
    pub version_number: i64,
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

/// Stores the size and modified time of the Asset's file, so a later check can tell it changed.
pub fn keep_checked(
    conn: &Connection,
    asset_id: Uuid,
    size_bytes: i64,
    modified_at: Option<i64>,
) -> AppResult<()> {
    conn.execute(
        "UPDATE assets SET size_bytes = ?1, checked_modified_at = ?2 WHERE id = ?3",
        params![size_bytes, modified_at, asset_id.to_string()],
    )?;
    Ok(())
}

/// `keep_checked` and `record` for a file that now holds `stored`.
pub fn record_file(
    conn: &Connection,
    asset_id: Uuid,
    stored: &StoredContent,
    modified_at: Option<i64>,
    author: Option<&Author>,
    reason: VersionReason,
) -> AppResult<()> {
    keep_checked(conn, asset_id, stored.size_bytes, modified_at)?;
    record(conn, asset_id, stored, author, reason)
}

/// Appends the next version unless `stored` matches the Asset's latest.
pub fn record(
    conn: &Connection,
    asset_id: Uuid,
    stored: &StoredContent,
    author: Option<&Author>,
    reason: VersionReason,
) -> AppResult<()> {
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
        Some((_, hash)) if hash == stored.hash.as_str() => return Ok(()),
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
    Ok(())
}

fn parse_author(kind: Option<String>, id: Option<String>) -> Option<Author> {
    Some(Author {
        kind: AuthorKind::parse(&kind?)?,
        id: id?,
    })
}

struct VisibleAsset {
    name: String,
    rel_path: String,
}

fn visible_asset(conn: &Connection, asset_id: Uuid) -> AppResult<VisibleAsset> {
    conn.query_row(
        "SELECT name, rel_path FROM assets WHERE id = ?1 AND hidden = 0",
        params![asset_id.to_string()],
        |row| {
            Ok(VisibleAsset {
                name: row.get(0)?,
                rel_path: row.get(1)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("That file is not part of this Project."))
}

fn require_visible(conn: &Connection, asset_id: Uuid) -> AppResult<()> {
    visible_asset(conn, asset_id).map(|_| ())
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

#[cfg(test)]
mod tests {
    use super::*;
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
        drop(state);
        let recorded = |content: &StoredContent, reason: VersionReason| -> i64 {
            let state = project.lock();
            record(&state.conn, asset_id, content, Some(&author), reason).unwrap();
            state
                .conn
                .query_row(
                    "SELECT MAX(number) FROM asset_versions WHERE asset_id = ?1",
                    params![asset_id.to_string()],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(recorded(&stored, VersionReason::Added), 1);
        assert_eq!(recorded(&stored, VersionReason::Replaced), 1);
        let updated = keep(&project, b"next content".as_slice()).unwrap();
        assert_eq!(recorded(&updated, VersionReason::Replaced), 2);
    }
}
