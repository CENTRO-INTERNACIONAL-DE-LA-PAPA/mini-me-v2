//! The Mini-Me Data folder and Project folders: creating, listing and opening Projects.

pub mod approvals;
pub mod assets;
pub mod db;
pub mod overview;
pub mod paths;
pub mod project_activity;
pub mod store;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use uuid::Uuid;

use crate::accounts::settings::Consent;
use crate::conversations;
use crate::documents::quarto;
use crate::error::{AppError, AppResult};
use crate::projects::paths::ProjectPaths;
use crate::projects::store::Project;
use crate::protocol::{Origin, new_id, now_ms};

pub const DATA_FOLDER_NAME: &str = "Mini-Me Data";
/// Mini-Me Canary's Projects folder, kept apart from Mini-Me's.
const CANARY_DATA_FOLDER_NAME: &str = "Mini-Me Data (Canary)";
const MAX_NAME_CHARS: usize = 100;
/// How long a read-only read waits while the Project's own connection is writing.
const READ_BUSY_TIMEOUT: Duration = Duration::from_millis(500);
const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectSummary {
    pub id: Uuid,
    pub name: String,
    pub created_at: i64,
    #[serde(skip)]
    pub folder: PathBuf,
}

/// Mini-Me Canary is the app that development and beta testing run as, kept apart from Mini-Me.
pub fn is_canary(identifier: &str) -> bool {
    identifier.ends_with(".canary")
}

/// The Projects folder's name for the app with this identifier.
pub fn data_folder_name(identifier: &str) -> &'static str {
    if is_canary(identifier) {
        CANARY_DATA_FOLDER_NAME
    } else {
        DATA_FOLDER_NAME
    }
}

/// Creates `<documents>/<folder>` if needed and returns it.
pub fn ensure_data_root(documents: &Path, folder: &str) -> AppResult<PathBuf> {
    let root = documents.join(folder);
    std::fs::create_dir_all(&root)?;
    Ok(root)
}

pub fn validate_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    let length = trimmed.chars().count();
    if length == 0 {
        return Err(AppError::new("invalid_name", "The Project name cannot be empty."));
    }
    if length > MAX_NAME_CHARS {
        return Err(AppError::new(
            "invalid_name",
            format!("The Project name must be at most {MAX_NAME_CHARS} characters."),
        ));
    }
    Ok(trimmed.to_string())
}

/// A name valid for a file or folder on Windows, macOS and Linux; documents are named this way too.
pub fn folder_name(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let mut folder = replaced.trim().trim_end_matches(['.', ' ']).to_string();
    if folder.is_empty() {
        folder = "Project".to_string();
    }
    let stem = folder.split('.').next().unwrap_or_default().to_ascii_uppercase();
    if WINDOWS_RESERVED.contains(&stem.as_str()) {
        folder.push('_');
    }
    folder
}

/// Creates a Project named `name` in a folder named by its ID, so the folder never changes when
/// the Project is renamed and never collides with another.
pub fn create(data_root: &Path, name: &str) -> AppResult<ProjectSummary> {
    let name = validate_name(name)?;
    let id = new_id();
    let folder = data_root.join(id.to_string());
    std::fs::create_dir(&folder)?;
    std::fs::create_dir(folder.join("assets"))?;

    let summary = ProjectSummary {
        id,
        name,
        created_at: now_ms(),
        folder: folder.clone(),
    };
    let conn = db::open(&folder.join("project.sqlite"))?;
    conn.execute(
        "INSERT INTO project (id, name, created_at) VALUES (?1, ?2, ?3)",
        params![summary.id.to_string(), summary.name, summary.created_at],
    )?;
    Ok(summary)
}

/// Waits up to `limit` until only `project` holds the Project, so dropping it closes the database;
/// a cancelled run holds it until it ends. Returns whether that happened.
pub fn wait_until_alone(project: &Arc<Project>, limit: Duration) -> bool {
    let started = Instant::now();
    while Arc::strong_count(project) > 1 {
        if started.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Running replies must be stopped and the Project closed first.
pub fn delete(folder: &Path) -> AppResult<()> {
    Ok(std::fs::remove_dir_all(folder)?)
}

/// Whether `folder` is still a Project rather than what a part-finished removal left: removing a
/// folder is not one step, and a failure after the database has gone leaves something `list`
/// passes over and nothing can open again.
pub fn is_whole(folder: &Path) -> bool {
    folder.join("project.sqlite").is_file()
}

/// Reads a folder's Project metadata without migrating or writing anything.
fn read_summary(folder: &Path) -> Option<ProjectSummary> {
    let database = folder.join("project.sqlite");
    if !database.is_file() {
        return None;
    }
    let conn = db::open_read_only(&database).ok()?;
    let (id, name, created_at): (String, String, i64) = conn
        .query_row("SELECT id, name, created_at FROM project LIMIT 1", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()
        .ok()??;
    Some(ProjectSummary {
        id: Uuid::parse_str(&id).ok()?,
        name,
        created_at,
        folder: folder.to_path_buf(),
    })
}

/// Lists Projects in `data_root`, most recently opened first, then newest first. Folders
/// without a readable `project.sqlite` are ignored.
pub fn list(
    data_root: &Path,
    recent: &std::collections::HashMap<Uuid, i64>,
) -> AppResult<Vec<ProjectSummary>> {
    let mut projects = Vec::new();
    for entry in std::fs::read_dir(data_root)? {
        let path = entry?.path();
        if path.is_dir() {
            if let Some(summary) = read_summary(&path) {
                projects.push(summary);
            }
        }
    }
    projects.sort_by_key(|p| {
        std::cmp::Reverse((recent.get(&p.id).copied().unwrap_or(0), p.created_at))
    });
    Ok(projects)
}

/// Merges what `read` returns for every Project, each opened read-only so nothing is migrated or
/// written; a Project that cannot be read, or is from a newer app, is left out.
pub fn read_each<T>(
    data_root: &Path,
    read: impl Fn(&ProjectSummary, &Connection) -> AppResult<Vec<T>>,
) -> AppResult<Vec<T>> {
    let read_one = |project: &ProjectSummary| -> AppResult<Vec<T>> {
        let conn = db::open_read_only(&project.folder.join("project.sqlite"))?;
        conn.busy_timeout(READ_BUSY_TIMEOUT)?;
        if db::is_newer(&conn)? {
            return Ok(Vec::new());
        }
        read(project, &conn)
    };
    Ok(list(data_root, &Default::default())?
        .iter()
        .filter_map(|project| read_one(project).ok())
        .flatten()
        .collect())
}

/// Opens a Project for use: migrates its database and marks interrupted replies as failed.
pub fn open(
    summary: &ProjectSummary,
    origin: Origin,
    consent: Arc<Mutex<Consent>>,
) -> AppResult<Project> {
    let paths = ProjectPaths::new(&summary.folder)?;
    let conn = db::open(&paths.database())?;
    let project = Project::new(summary.id, paths, conn, origin, consent);
    // Before the replies: a reply swept here has its own model calls already resolved.
    conversations::usage::recover_interrupted_calls(&project)?;
    conversations::recover_interrupted(&project)?;
    quarto::remove_stale_renders(&project);
    Ok(project)
}

#[cfg(test)]
pub mod test_support {
    use super::*;

    pub fn origin() -> Origin {
        Origin {
            installation_id: new_id(),
            user_id: new_id(),
        }
    }

    /// The user, as the author of the files tests import.
    pub fn user() -> crate::protocol::Author {
        crate::protocol::Author { kind: crate::protocol::AuthorKind::User, id: "u".into() }
    }

    /// A freshly created and opened Project inside a temporary Mini-Me Data folder, sharing
    /// nothing.
    pub fn temp_project() -> (tempfile::TempDir, Project) {
        temp_project_sharing(Arc::new(Mutex::new(Consent::default())))
    }

    /// The same, holding `consent` -- which the caller keeps, so changing it reaches the Project
    /// exactly as a consent toggle does.
    pub fn temp_project_sharing(consent: Arc<Mutex<Consent>>) -> (tempfile::TempDir, Project) {
        let dir = tempfile::tempdir().unwrap();
        let root = ensure_data_root(dir.path(), DATA_FOLDER_NAME).unwrap();
        let summary = create(&root, "Test Project").unwrap();
        let project = open(&summary, origin(), consent).unwrap();
        (dir, project)
    }
}
