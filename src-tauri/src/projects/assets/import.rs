use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::projects::store::{Project, ProjectState};
use crate::protocol::{AssetRef, Author, new_id};

use super::names::{check_name, free_name};
use super::{
    AssetOrigin, AssetSource, is_present, media_type_of, named, refill, register, rel_path, store,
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
    refill(project, existing, |to| std::fs::copy(&incoming.source, to))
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
    let size_bytes = std::fs::copy(&incoming.source, &destination)? as i64;
    let media_type = media_type_of(&name);
    let asset = AssetRef {
        id: new_id(),
        name,
        media_type,
        size_bytes,
    };
    let source = (incoming.kind, &incoming.author);
    register(
        project,
        asset,
        source,
        &rel_path,
        incoming.origin.as_ref(),
        false,
    )
    .inspect_err(|_| {
        let _ = std::fs::remove_file(&destination);
    })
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
