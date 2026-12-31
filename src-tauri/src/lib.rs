pub mod classification;
pub mod copy_export_naming;
pub mod copy_export_plan;
pub mod copy_export_runner;
pub mod copy_export_service;
pub mod copy_export_time;
pub mod db;
pub mod error;
pub mod export_file_safety;
pub mod gpu;
pub mod imaging;
#[cfg(feature = "desktop")]
pub mod ipc;
pub mod local_maintenance;
pub mod models;
pub mod organization;
pub mod paths;
pub mod person_verify;
pub mod photo_session;
pub mod places365;
pub mod scanner;
pub mod semantic;
pub mod semantic_tasks;
pub mod source_identity;
pub mod subject;
pub mod tasks;
pub mod topics;
#[cfg(windows)]
mod wic_thumbnail;
pub mod workflow;

#[cfg(feature = "desktop")]
use tauri::Manager;

#[cfg(feature = "desktop")]
use std::path::PathBuf;

#[cfg(feature = "desktop")]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Stdout,
                ))
                .level(log::LevelFilter::Info)
                .build(),
        )
        .setup(|app| {
            let data_dir = std::env::var_os("PHOTO_ORGANIZER_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or(app.path().app_data_dir()?);
            let resource_dir = app.path().resource_dir()?;
            let paths = paths::AppPaths::initialize_with_resources(data_dir, resource_dir)?;
            let catalog_readiness = db::CatalogReadiness::initializing();
            let repository = db::Repository::new_with_startup_readiness(
                &paths.database_path,
                catalog_readiness.clone(),
            );
            // Model sessions and catalog recovery run only after the state is
            // installed and the WebView can be created, so they cannot hold
            // up the first workspace frame.
            let semantic: std::sync::Arc<dyn semantic::SemanticClassifier> =
                std::sync::Arc::new(semantic::UnavailableClassifier::default());
            let subject: std::sync::Arc<dyn subject::SubjectClassifier> =
                std::sync::Arc::new(subject::UnavailableSubjectClassifier::default());
            log::info!(
                "PhotoOrganizer data directory: {}",
                paths.data_dir.display()
            );
            let state = ipc::AppState::new(repository, paths, semantic, subject);
            app.manage(state);
            // The manual acceptance config sets `create: false` so the script
            // can provide an isolated, per-session WebView2 profile. The
            // packaged/default config still creates its `main` window before
            // setup and therefore takes this branch only when it is absent.
            if app.get_webview_window("main").is_none() {
                let window_config = app
                    .config()
                    .app
                    .windows
                    .iter()
                    .find(|window| window.label == "main")
                    .ok_or(tauri::Error::WindowNotFound)?;
                let mut window_builder =
                    tauri::WebviewWindowBuilder::from_config(app.handle(), window_config)?;
                if let Some(data_directory) = std::env::var_os("PHOTO_ORGANIZER_WEBVIEW_DATA_DIR") {
                    window_builder = window_builder.data_directory(PathBuf::from(data_directory));
                }
                window_builder.build()?;
            }
            let startup_repository = app.state::<ipc::AppState>().repository.clone();
            let startup_readiness = catalog_readiness.clone();
            let startup_app = app.handle().clone();
            if let Err(error) = std::thread::Builder::new()
                .name("photo-organizer-catalog-startup".into())
                .spawn(move || match startup_repository.initialize() {
                    Ok(()) => {
                        startup_readiness.mark_ready();
                        let state = startup_app.state::<ipc::AppState>();
                        ipc::prepare_bundled_models(startup_app.clone(), state.inner());
                    }
                    Err(error) => {
                        let message = error.to_string();
                        log::error!("could not initialize the photo catalog: {message}");
                        startup_readiness.mark_failed(message);
                    }
                })
            {
                let message = format!("could not start catalog initialization thread: {error}");
                log::error!("{message}");
                catalog_readiness.mark_failed(message);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::wait_for_catalog_ready,
            ipc::get_catalog_id,
            ipc::open_photo_session,
            ipc::save_photo_session,
            ipc::preview_local_backup,
            ipc::preview_local_restore,
            ipc::execute_local_maintenance,
            ipc::list_libraries,
            ipc::list_assets,
            ipc::query_assets,
            ipc::query_capture_metadata_options,
            ipc::query_matching_asset_ids,
            ipc::query_subject_counts,
            ipc::query_asset_membership,
            ipc::query_asset_position,
            ipc::query_asset_neighbor,
            ipc::query_asset_groups,
            ipc::query_assets_in_group,
            ipc::get_classification_registry,
            ipc::get_asset_detail,
            ipc::update_classification_override,
            ipc::update_asset_rating,
            ipc::apply_batch_rating,
            ipc::update_asset_color_label,
            ipc::update_tag_override,
            ipc::restore_auto_classification,
            ipc::batch_update_classification,
            ipc::set_library_parent,
            ipc::assign_asset_to_library,
            ipc::relink_library,
            ipc::start_scan,
            ipc::rescan_library,
            ipc::cancel_scan,
            ipc::get_thumbnail_data_url,
            ipc::get_preview_data_url,
            ipc::remove_library,
            ipc::open_library_in_explorer,
            ipc::get_semantic_status,
            ipc::get_gpu_capabilities,
            ipc::prepare_semantic_model,
            ipc::get_semantic_catalog,
            ipc::get_subject_status,
            ipc::prepare_subject_model,
            ipc::clear_subject_data,
            ipc::list_library_folders,
            ipc::list_semantic_groups,
            ipc::get_semantic_progress,
            ipc::start_semantic_analysis,
            ipc::start_semantic_analysis_selected,
            ipc::reanalyze_asset,
            ipc::pause_semantic_analysis,
            ipc::resume_semantic_analysis,
            ipc::cancel_semantic_analysis,
            ipc::validate_organization_rules,
            ipc::preview_organization_plan,
            ipc::get_organization_plan,
            ipc::list_organization_issues,
            ipc::export_organization_manifest,
            ipc::discard_organization_plan,
            ipc::grant_organization_target_parent,
            ipc::preview_copy_export_names,
            ipc::list_copy_export_name_presets,
            ipc::save_copy_export_name_presets,
            ipc::create_organization_plan_v2,
            ipc::read_organization_plan_v2,
            ipc::list_recent_organization_plans,
            ipc::copy_export_preflight,
            ipc::copy_export_start,
            ipc::copy_export_get_job,
            ipc::copy_export_list_recent_jobs,
            ipc::copy_export_cancel,
            ipc::copy_export_runtime_status,
            ipc::copy_export_resume_preview,
            ipc::copy_export_resume,
            ipc::copy_export_reconcile_item,
            ipc::copy_export_rollback_preview,
            ipc::copy_export_confirm_rollback,
            ipc::list_favorite_asset_ids,
            ipc::list_favorite_assets,
            ipc::set_asset_favorite,
            ipc::list_collections,
            ipc::list_browse_nodes,
            ipc::create_collection,
            ipc::rename_collection,
            ipc::move_collection,
            ipc::delete_collection,
            ipc::get_collection,
            ipc::add_assets_to_collection,
            ipc::add_assets_to_collections,
            ipc::remove_assets_from_collection,
            ipc::move_assets_between_collections,
            ipc::list_duplicate_groups,
            ipc::search_local_images,
            ipc::find_similar_assets,
            ipc::search_similar_assets,
            ipc::build_similarity_clusters,
            ipc::get_face_feature_status,
            ipc::clear_face_data,
            ipc::render_edit_preview,
            ipc::preview_edit_export,
            ipc::execute_edit_export,
            ipc::preview_edit_rollback,
            ipc::execute_edit_rollback,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run PhotoOrganizer");
}
