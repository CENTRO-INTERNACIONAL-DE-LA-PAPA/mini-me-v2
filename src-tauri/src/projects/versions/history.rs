//! Listing, restoring, naming, pruning and summarising an Asset's version history.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::accounts::settings::MIN_VERSION_LIMIT;
use crate::error::{AppError, AppResult};
use crate::projects::store::{Project, ProjectState, parse_id};
use crate::protocol::{Author, now_ms};

use super::check::{check, check_before_write};
use super::{
    AssetVersion, AssetVersions, Hash, StoredContent, VersionReason, VersionSummary, VersionTarget,
    content_path, existing_blob, file_mtime, load_version_target, parse_author, record,
    remove_unused_files, unreferenced_hashes, visible_asset_name, visible_rel_path,
};

const KEEP_LATEST_VERSIONS: usize = 3;
const MAX_VERSION_NAME_CHARS: usize = 60;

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
    let asset_name = visible_asset_name(&project.lock().conn, asset_id)?;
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
            author: parse_author(row.author_kind, row.author_id),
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
        asset_name,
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

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::super::{STORE_DIR, clear_open_copies, open_copy};
    use super::*;
    use crate::accounts::settings::DEFAULT_VERSION_LIMIT;
    use crate::projects::assets;
    use crate::projects::test_support::{temp_project, user};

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
