mod accounts;
mod app;
mod code_runs;
mod conversations;
mod documents;
mod error;
#[cfg(feature = "eval-loader")]
pub mod eval_loader;
mod ipc;
mod library;
mod projects;
mod protocol;
mod sidecar;
mod sync;

use tauri::{DragDropEvent, Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let state = ipc::AppState::init(app.handle())?;
            let developer_mode = state.developer_mode();
            app.manage(state);
            // The window is made here rather than from the config so the web inspector exists
            // only in Developer mode; a change to it applies from the next launch.
            let window = app
                .config()
                .app
                .windows
                .first()
                .cloned()
                .ok_or("the Tauri config defines no window")?;
            tauri::WebviewWindowBuilder::from_config(app.handle(), &window)?
                .devtools(developer_mode)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event
                && let Some(state) = window.try_state::<ipc::AppState>()
            {
                state.record_drop(paths.clone());
            }
        })
        .invoke_handler(tauri::generate_handler![
            ipc::projects::list_projects,
            ipc::projects::create_project,
            ipc::projects::open_project,
            ipc::conversations::list_conversations,
            ipc::conversations::create_conversation,
            ipc::conversations::open_conversation,
            ipc::conversations::unsubscribe_conversation,
            ipc::conversations::reset_subscriptions,
            ipc::conversations::send_message,
            ipc::replies::stop_reply,
            ipc::replies::answer_approval,
            ipc::replies::answer_code_run,
            ipc::replies::list_paused_approvals,
            ipc::replies::get_message_status,
            ipc::projects::list_project_activity,
            ipc::replies::subscribe_running_replies,
            ipc::assets::import_assets,
            ipc::assets::dataverse_search,
            ipc::assets::dataverse_files,
            ipc::assets::dataverse_download,
            ipc::assets::import_pasted_image,
            ipc::assets::import_dropped,
            ipc::assets::resolve_import,
            ipc::assets::relink_asset,
            ipc::assets::read_image_asset,
            ipc::assets::list_assets,
            ipc::assets::list_project_files,
            ipc::assets::list_library_documents,
            ipc::assets::asset_versions,
            ipc::assets::restore_asset_version,
            ipc::assets::open_asset_version,
            ipc::assets::delete_asset_version,
            ipc::assets::delete_older_asset_versions,
            ipc::assets::keep_asset_versions,
            ipc::assets::conversation_file_versions,
            ipc::assets::name_asset_version,
            ipc::projects::get_overview,
            ipc::projects::feature_component,
            ipc::projects::update_overview_summary,
            ipc::accounts::test_model,
            ipc::accounts::list_models,
            ipc::assets::open_asset,
            ipc::assets::save_table_csv,
            ipc::assets::save_chart_svg,
            ipc::assets::save_run_code,
            ipc::assets::rename_asset,
            ipc::assets::duplicate_asset,
            ipc::assets::delete_asset,
            ipc::assets::reveal_asset,
            ipc::app::get_debug_records,
            ipc::app::clear_debug_records,
            ipc::app::open_sidecar_log,
            ipc::app::save_file_as,
            ipc::app::get_third_party,
            ipc::conversations::rename_conversation,
            ipc::conversations::name_conversation,
            ipc::conversations::delete_conversation,
            ipc::projects::rename_project,
            ipc::projects::delete_project,
            ipc::documents::create_document,
            ipc::documents::list_document_templates,
            ipc::documents::read_document,
            ipc::documents::save_document,
            ipc::documents::create_thread,
            ipc::documents::list_threads,
            ipc::documents::set_thread_resolved,
            ipc::documents::delete_thread,
            ipc::documents::list_suggestions,
            ipc::documents::accept_suggestion,
            ipc::documents::discard_suggestion,
            ipc::documents::draft_document,
            ipc::documents::stop_draft,
            ipc::documents::export_document_pdf,
            ipc::documents::preview_document,
            ipc::documents::quarto_status,
            ipc::documents::recheck_quarto,
            ipc::documents::set_quarto_path,
            ipc::app::subscribe_sidecar_status,
            ipc::app::subscribe_routing_warning,
            ipc::app::restart_sidecar,
            ipc::library::list_mini_mes,
            ipc::library::list_library,
            ipc::library::get_mini_me,
            ipc::library::save_mini_me,
            ipc::library::save_trait,
            ipc::library::delete_mini_me,
            ipc::library::delete_trait,
            ipc::accounts::get_user_profile,
            ipc::accounts::save_user_name,
            ipc::accounts::get_ai_settings,
            ipc::accounts::set_ai_model,
            ipc::accounts::save_api_key,
            ipc::accounts::remove_api_key,
            ipc::settings::set_routing_threshold,
            ipc::settings::set_show_debug,
            ipc::settings::get_developer_mode,
            ipc::settings::take_whats_new,
            ipc::settings::get_onboarding_due,
            ipc::settings::finish_onboarding,
            ipc::settings::set_developer_mode,
            ipc::settings::get_usage_sharing,
            ipc::settings::set_share_usage_data,
            ipc::settings::list_feature_flags,
            ipc::settings::add_feature_flag,
            ipc::settings::set_feature_flag,
            ipc::settings::get_home_settings,
            ipc::settings::get_code_approval,
            ipc::settings::set_code_approval,
            ipc::settings::get_files_settings,
            ipc::settings::set_version_limit,
            ipc::settings::set_show_home_mini_mes,
            ipc::accounts::ai2_start_sign_in,
            ipc::accounts::subscribe_ai2_status,
            ipc::accounts::ai2_sign_out,
            ipc::app::subscribe_update_status,
            ipc::app::restart_to_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(state) = app.try_state::<ipc::AppState>()
            {
                state.sidecar.shutdown();
                // After the sidecar stops, so the installer can replace its files.
                state.updates.install_pending();
            }
        });
}
