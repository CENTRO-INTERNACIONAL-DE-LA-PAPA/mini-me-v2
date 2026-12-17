use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::store::{Project, ProjectState};
use crate::projects::versions;
use crate::protocol::{AssetRef, Author, new_id};

use super::names::{check_name, free_name};
use super::{
    AssetOrigin, AssetSource, Content, is_present, media_type_of, named, refill, register,
    rel_path, store,
};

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
    register_copy(project, incoming, name, &rel_path).inspect_err(|_| {
        let _ = std::fs::remove_file(&destination);
    })
}

fn register_copy(
    project: &Project,
    incoming: &Incoming,
    name: String,
    rel_path: &str,
) -> AppResult<AssetRef> {
    let path = project.paths.resolve(rel_path)?;
    let stored = versions::keep_file(project, &path)?;
    let mtime = versions::file_mtime(&path);
    let asset = AssetRef {
        id: new_id(),
        media_type: media_type_of(&name),
        name,
        size_bytes: stored.size_bytes,
    };
    register(
        project,
        asset,
        (incoming.kind, &incoming.author),
        rel_path,
        incoming.origin.as_ref(),
        false,
        (&stored, mtime),
    )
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

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::super::{file_path, replace_or_write_generated};
    use super::*;
    use crate::projects::test_support::{temp_project, user};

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
