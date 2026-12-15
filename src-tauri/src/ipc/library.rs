use tauri::State;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::library::user_library::{Skipped, TraitDraft};
use crate::library::{MiniMe, MiniMeSummary, TraitSummary};

use super::{AppState, active_flags};

#[tauri::command(rename_all = "snake_case")]
pub async fn list_mini_mes(state: State<'_, AppState>) -> AppResult<Vec<MiniMeSummary>> {
    let settings = state.settings();
    let on = active_flags(&settings, state.is_canary);
    Ok(state.library.current().summaries(&on))
}

/// Everything the Library view shows.
#[derive(serde::Serialize)]
pub struct LibraryView {
    mini_mes: Vec<MiniMeSummary>,
    traits: Vec<TraitSummary>,
    /// User-made entries left out because they break a rule.
    skipped: Vec<Skipped>,
    /// Why `library.json` could not be read; user-made definitions are read-only while set.
    unreadable: Option<String>,
}

fn library_view(state: &AppState) -> LibraryView {
    let settings = state.settings();
    let on = active_flags(&settings, state.is_canary);
    let library = state.library.current();
    LibraryView {
        mini_mes: library.summaries(&on),
        traits: library.trait_summaries(&on),
        skipped: state.library.skipped(),
        unreadable: state.library.unreadable(),
    }
}

/// A saved definition's ID, with the library as it now is.
#[derive(serde::Serialize)]
pub struct Saved {
    id: Uuid,
    library: LibraryView,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_library(state: State<'_, AppState>) -> AppResult<LibraryView> {
    Ok(library_view(&state))
}

/// A Mini-Me with its Workflow, for its editor.
#[derive(serde::Serialize)]
pub struct MiniMeDetail {
    #[serde(flatten)]
    mini_me: MiniMe,
    built_in: bool,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_mini_me(state: State<'_, AppState>, id: Uuid) -> AppResult<MiniMeDetail> {
    let library = state.library.current();
    let mini_me = library
        .mini_me(id)
        .ok_or_else(|| AppError::not_found("Mini-Me not found"))?;
    Ok(MiniMeDetail {
        mini_me: mini_me.clone(),
        built_in: library.is_built_in(id),
    })
}

/// A nil ID creates; any other replaces.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_mini_me(state: State<'_, AppState>, mini_me: MiniMe) -> AppResult<Saved> {
    let id = state.library.save_mini_me(mini_me)?.id;
    Ok(Saved {
        id,
        library: library_view(&state),
    })
}

/// A nil ID creates; any other replaces.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_trait(state: State<'_, AppState>, draft: TraitDraft) -> AppResult<Saved> {
    let id = state.library.save_trait(draft)?.id;
    Ok(Saved {
        id,
        library: library_view(&state),
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_mini_me(state: State<'_, AppState>, id: Uuid) -> AppResult<LibraryView> {
    state.library.delete_mini_me(id)?;
    Ok(library_view(&state))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_trait(state: State<'_, AppState>, id: Uuid) -> AppResult<LibraryView> {
    state.library.delete_trait(id)?;
    Ok(library_view(&state))
}
