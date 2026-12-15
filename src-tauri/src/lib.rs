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
            ipc::list_projects,
            ipc::create_project,
            ipc::open_project,
            ipc::list_conversations,
            ipc::create_conversation,
            ipc::open_conversation,
            ipc::unsubscribe_conversation,
            ipc::reset_subscriptions,
            ipc::send_message,
            ipc::stop_reply,
            ipc::answer_approval,
            ipc::answer_code_run,
            ipc::list_paused_approvals,
            ipc::get_message_status,
            ipc::list_project_activity,
            ipc::subscribe_running_replies,
            ipc::import_assets,
            ipc::dataverse_search,
            ipc::dataverse_files,
            ipc::dataverse_download,
            ipc::import_pasted_image,
            ipc::import_dropped,
            ipc::resolve_import,
            ipc::relink_asset,
            ipc::read_image_asset,
            ipc::list_assets,
            ipc::list_project_files,
            ipc::asset_versions,
            ipc::restore_asset_version,
            ipc::open_asset_version,
            ipc::delete_asset_version,
            ipc::delete_older_asset_versions,
            ipc::keep_asset_versions,
            ipc::conversation_file_versions,
            ipc::name_asset_version,
            ipc::get_overview,
            ipc::feature_component,
            ipc::update_overview_summary,
            ipc::test_model,
            ipc::open_asset,
            ipc::save_table_csv,
            ipc::save_chart_svg,
            ipc::rename_asset,
            ipc::duplicate_asset,
            ipc::delete_asset,
            ipc::reveal_asset,
            ipc::get_debug_records,
            ipc::clear_debug_records,
            ipc::open_sidecar_log,
            ipc::get_third_party,
            ipc::rename_conversation,
            ipc::name_conversation,
            ipc::delete_conversation,
            ipc::rename_project,
            ipc::delete_project,
            ipc::create_document,
            ipc::read_document,
            ipc::save_document,
            ipc::create_thread,
            ipc::list_threads,
            ipc::set_thread_resolved,
            ipc::delete_thread,
            ipc::list_suggestions,
            ipc::accept_suggestion,
            ipc::discard_suggestion,
            ipc::draft_document,
            ipc::stop_draft,
            ipc::export_document_pdf,
            ipc::preview_document,
            ipc::quarto_status,
            ipc::recheck_quarto,
            ipc::set_quarto_path,
            ipc::subscribe_sidecar_status,
            ipc::subscribe_routing_warning,
            ipc::restart_sidecar,
            ipc::list_mini_mes,
            ipc::list_library,
            ipc::get_mini_me,
            ipc::save_mini_me,
            ipc::save_trait,
            ipc::delete_mini_me,
            ipc::delete_trait,
            ipc::get_user_profile,
            ipc::save_user_name,
            ipc::get_ai_settings,
            ipc::set_ai_model,
            ipc::save_api_key,
            ipc::remove_api_key,
            ipc::set_routing_threshold,
            ipc::set_show_debug,
            ipc::get_developer_mode,
            ipc::take_whats_new,
            ipc::get_onboarding_due,
            ipc::finish_onboarding,
            ipc::set_developer_mode,
            ipc::get_usage_sharing,
            ipc::set_share_usage_data,
            ipc::list_feature_flags,
            ipc::add_feature_flag,
            ipc::set_feature_flag,
            ipc::get_home_settings,
            ipc::get_code_approval,
            ipc::set_code_approval,
            ipc::get_files_settings,
            ipc::set_version_limit,
            ipc::set_show_home_mini_mes,
            ipc::ai2_start_sign_in,
            ipc::subscribe_ai2_status,
            ipc::ai2_sign_out,
            ipc::subscribe_update_status,
            ipc::restart_to_update,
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
