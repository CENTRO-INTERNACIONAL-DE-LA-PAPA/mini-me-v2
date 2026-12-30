use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::accounts::dataverse::{self, Dataset, DataverseFile, Search, SearchPage};
use crate::documents::comments;
use crate::error::{AppError, AppResult};
use crate::projects::assets::import::{Added, Incoming, TakenChoice};
use crate::projects::assets::{self, AssetOrigin};
use crate::projects::{pdf_library, versions};
use crate::protocol::{AssetRef, new_id};
use crate::sync::locked;

use super::{AppState, PendingImport, blocking};

impl AppState {
    fn start_import(&self) {
        locked(&self.pending_imports).clear();
    }

    fn hold(&self, project_id: Uuid, incoming: Incoming) -> TakenName {
        let pending_id = new_id();
        let name = incoming.name().to_string();
        locked(&self.pending_imports).insert(
            pending_id,
            PendingImport {
                project_id,
                incoming,
            },
        );
        TakenName { pending_id, name }
    }

    fn sort_added(&self, project_id: Uuid, added: Vec<Added>) -> Imported {
        let mut imported = Imported::default();
        for added in added {
            match added {
                Added::Stored(asset) => imported.assets.push(asset),
                Added::Taken(incoming) => imported.taken.push(self.hold(project_id, incoming)),
            }
        }
        imported
    }
}

/// A page of CIP Dataverse's datasets matching `search`.
#[tauri::command(rename_all = "snake_case")]
pub async fn dataverse_search(search: Search) -> AppResult<SearchPage> {
    dataverse::search(&search)
}

/// A file of a CIP Dataverse dataset, with the Asset it already is in the Project, if any.
#[derive(Debug, Serialize)]
pub struct DatasetFile {
    #[serde(flatten)]
    pub file: DataverseFile,
    pub asset: Option<AssetRef>,
}

/// Marks the files already in the Project.
#[tauri::command(rename_all = "snake_case")]
pub async fn dataverse_files(
    state: State<'_, AppState>,
    project_id: Uuid,
    dataset_id: String,
) -> AppResult<Vec<DatasetFile>> {
    let project = state.project(project_id)?;
    let files = dataverse::files(&dataset_id)?;
    let mut in_project = assets::import::dataverse_files(&project.lock())?;
    Ok(files
        .into_iter()
        .map(|file| DatasetFile {
            asset: in_project.remove(&file.id),
            file,
        })
        .collect())
}

#[derive(Debug, Deserialize)]
pub struct FileToDownload {
    pub id: u64,
    pub name: String,
}

/// What became of one file of a download: the Asset it is now, or why it failed.
#[derive(Debug, Serialize)]
pub struct Downloaded {
    pub file_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<AssetRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<TakenName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One at a time; a file that fails leaves the others downloaded.
#[tauri::command(rename_all = "snake_case")]
pub async fn dataverse_download(
    state: State<'_, AppState>,
    project_id: Uuid,
    dataset: Dataset,
    files: Vec<FileToDownload>,
) -> AppResult<Vec<Downloaded>> {
    let project = state.project(project_id)?;
    let user = state.user();
    state.start_import();
    let mut results = Vec::new();
    for file in files {
        let origin = AssetOrigin::Dataverse {
            file_id: file.id,
            dataset_id: dataset.id.clone(),
            title: dataset.title.clone(),
            url: dataset.url.clone(),
        };
        // Downloaded outside the Project first, so a failed download leaves nothing in it.
        let temporary = std::env::temp_dir().join(format!("mini-me-dataverse-{}", new_id()));
        let added = match dataverse::download(file.id, &temporary) {
            Ok(()) => {
                assets::import::import_downloaded(&project, temporary, &file.name, &user, origin)
            }
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                Err(error)
            }
        };
        let mut result = Downloaded {
            file_id: file.id,
            asset: None,
            taken: None,
            error: None,
        };
        match added {
            Ok(Added::Stored(asset)) => result.asset = Some(asset),
            Ok(Added::Taken(incoming)) => result.taken = Some(state.hold(project_id, incoming)),
            Err(error) => result.error = Some(error.message),
        }
        results.push(result);
    }
    Ok(results)
}

/// Paths come only from the native dialog, never the UI: the single exception to confinement.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_assets(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<Imported> {
    let project = state.project(project_id)?;
    let picked = blocking("storage", move || app.dialog().file().blocking_pick_files())
        .await?
        .unwrap_or_default();

    state.start_import();
    let mut added = Vec::new();
    for file in picked {
        let path = file
            .into_path()
            .map_err(|e| AppError::invalid_input(e.to_string()))?;
        added.push(assets::import::import(&project, &path, &state.user())?);
    }
    Ok(state.sort_added(project_id, added))
}

#[derive(Debug, Default, Serialize)]
pub struct Imported {
    pub assets: Vec<AssetRef>,
    pub taken: Vec<TakenName>,
}

#[derive(Debug, Serialize)]
pub struct TakenName {
    pub pending_id: Uuid,
    pub name: String,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn resolve_import(
    state: State<'_, AppState>,
    project_id: Uuid,
    pending_id: Uuid,
    choice: TakenChoice,
) -> AppResult<Option<AssetRef>> {
    let pending = locked(&state.pending_imports)
        .remove(&pending_id)
        .filter(|pending| pending.project_id == project_id)
        .ok_or_else(|| AppError::not_found("This file is no longer waiting to be added."))?;
    assets::import::resolve_taken(&*state.project(project_id)?, pending.incoming, choice)
}

/// Raw body bytes; headers carry `project-id`, `media-type` and a percent-encoded `name`.
#[tauri::command]
pub async fn import_pasted_image(
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> AppResult<AssetRef> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::invalid_input(
            "A pasted image is sent as raw bytes.",
        ));
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    };
    let project_id = Uuid::parse_str(header("project-id"))
        .map_err(|_| AppError::invalid_input("A pasted image needs its Project."))?;
    let name = percent_encoding::percent_decode_str(header("name")).decode_utf8_lossy();
    let media_type = header("media-type");
    let project = state.project(project_id)?;
    let name = assets::names::pasted_name(&name, media_type);
    assets::import::import_bytes(&project, &name, media_type, bytes, &state.user())
}

/// Only paths of the latest drop are accepted.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_dropped(
    state: State<'_, AppState>,
    project_id: Uuid,
    paths: Vec<PathBuf>,
) -> AppResult<Imported> {
    let dropped = locked(&state.dropped).clone();
    state.start_import();
    let added = assets::import::import_dropped(
        &*state.project(project_id)?,
        &paths,
        &dropped,
        &state.user(),
    )?;
    Ok(state.sort_added(project_id, added))
}

/// The bytes of an image Asset, for its thumbnail in the composer or an `image` component.
#[tauri::command(rename_all = "snake_case")]
pub async fn read_image_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<tauri::ipc::Response> {
    let (_, bytes) = assets::read_image(&*state.project(project_id)?, asset_id)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_assets(
    state: State<'_, AppState>,
    project_id: Uuid,
    query: Option<String>,
) -> AppResult<Vec<AssetRef>> {
    assets::list(&*state.project(project_id)?, query.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_project_files(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<Vec<assets::files::FileEntry>> {
    let project = state.project(project_id)?;
    let limit = state.settings().files.version_limit();
    blocking("storage", move || {
        assets::files::project_files(&project, limit)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_library_documents(
    state: State<'_, AppState>,
    project_id: Uuid,
) -> AppResult<Vec<pdf_library::LibraryDocument>> {
    let project = state.project(project_id)?;
    blocking("storage", move || {
        pdf_library::list(&project, None).map(|(docs, _)| docs)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn asset_versions(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<versions::AssetVersions> {
    let project = state.project(project_id)?;
    let limit = state.settings().files.version_limit();
    blocking("storage", move || versions::list(&project, asset_id, limit)).await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn restore_asset_version(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    version_id: Uuid,
) -> AppResult<versions::AssetVersions> {
    let project = state.project(project_id)?;
    let user = state.user();
    let limit = state.settings().files.version_limit();
    blocking("storage", move || {
        versions::restore(&project, asset_id, version_id, &user, limit)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_asset_version(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    version_id: Uuid,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    let path = blocking("storage", move || {
        versions::open_copy(&project, asset_id, version_id)
    })
    .await??;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_asset_version(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    version_id: Uuid,
) -> AppResult<versions::AssetVersions> {
    let project = state.project(project_id)?;
    let limit = state.settings().files.version_limit();
    blocking("storage", move || {
        versions::delete_version(&project, asset_id, version_id, limit)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_older_asset_versions(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<versions::AssetVersions> {
    let project = state.project(project_id)?;
    let limit = state.settings().files.version_limit();
    blocking("storage", move || {
        versions::delete_older(&project, asset_id, limit)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn keep_asset_versions(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<versions::AssetVersions> {
    let project = state.project(project_id)?;
    let limit = state.settings().files.version_limit();
    blocking("storage", move || {
        versions::keep_all(&project, asset_id, limit)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn conversation_file_versions(
    state: State<'_, AppState>,
    project_id: Uuid,
    conversation_id: Uuid,
) -> AppResult<Vec<versions::StaleFileRead>> {
    let project = state.project(project_id)?;
    blocking("storage", move || {
        versions::stale_reads(&project, conversation_id)
    })
    .await?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn name_asset_version(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    version_id: Uuid,
    name: String,
) -> AppResult<versions::AssetVersions> {
    let project = state.project(project_id)?;
    let limit = state.settings().files.version_limit();
    blocking("storage", move || {
        versions::name(&project, asset_id, version_id, &name, limit)
    })
    .await?
}

/// Keeps the extension.
#[tauri::command(rename_all = "snake_case")]
pub async fn rename_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
    name: String,
) -> AppResult<AssetRef> {
    assets::rename(&*state.project(project_id)?, asset_id, &name)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn relink_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<Option<AssetRef>> {
    let project = state.project(project_id)?;
    let assets_folder = project.paths.resolve("assets")?;
    let picked = blocking("storage", move || {
        app.dialog()
            .file()
            .set_directory(assets_folder)
            .blocking_pick_file()
    })
    .await?;
    let Some(file) = picked else { return Ok(None) };
    let path = file
        .into_path()
        .map_err(|e| AppError::invalid_input(e.to_string()))?;
    assets::relink(&project, asset_id, &path, &state.user()).map(Some)
}

/// Adds a copy of the file `asset_id` named "<name> copy".
#[tauri::command(rename_all = "snake_case")]
pub async fn duplicate_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<AssetRef> {
    assets::duplicate(&*state.project(project_id)?, asset_id, &state.user())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_asset(
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<()> {
    let project = state.project(project_id)?;
    for thread in comments::list(&project, asset_id)? {
        state.stop_replies(&project, thread.conversation_id)?;
        comments::delete(&project, thread.conversation_id)?;
    }
    blocking("storage", move || assets::delete(&project, asset_id)).await?
}

async fn checked_asset_path(
    state: &AppState,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<PathBuf> {
    let project = state.project(project_id)?;
    blocking("storage", move || -> AppResult<PathBuf> {
        let path = assets::file_path(&project, asset_id)?;
        versions::check(&project, asset_id)?;
        Ok(path)
    })
    .await?
}

/// In the system's file manager.
#[tauri::command(rename_all = "snake_case")]
pub async fn reveal_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<()> {
    let path = checked_asset_path(&state, project_id, asset_id).await?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Uuid,
    asset_id: Uuid,
) -> AppResult<()> {
    let path = checked_asset_path(&state, project_id, asset_id).await?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new("open_failed", e.to_string()))
}

/// `csv` is already written; the file is named after `title` and added by the user.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_table_csv(
    state: State<'_, AppState>,
    project_id: Uuid,
    title: String,
    csv: String,
) -> AppResult<AssetRef> {
    let project = state.project(project_id)?;
    let name = assets::names::table_file_name(&title);
    assets::import::import_bytes(&project, &name, "text/csv", csv.as_bytes(), &state.user())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_run_code(
    state: State<'_, AppState>,
    project_id: Uuid,
    code: String,
) -> AppResult<AssetRef> {
    let project = state.project(project_id)?;
    assets::import::import_bytes(
        &project,
        "script.py",
        "text/x-python",
        code.as_bytes(),
        &state.user(),
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_chart_svg(
    state: State<'_, AppState>,
    project_id: Uuid,
    title: String,
    svg: String,
) -> AppResult<AssetRef> {
    let project = state.project(project_id)?;
    let name = assets::names::chart_file_name(&title);
    assets::import::import_bytes(
        &project,
        &name,
        "image/svg+xml",
        svg.as_bytes(),
        &state.user(),
    )
}
