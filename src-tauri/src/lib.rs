pub mod commands;
pub mod coordinator;
pub mod models;
pub mod services;

use std::sync::Arc;
use tauri::{Manager, WindowEvent};

use crate::coordinator::AppCoordinator;
use crate::services::{tray, updater, uxplay};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let start_minimized = std::env::args().any(|a| a.eq_ignore_ascii_case("--minimized"));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::restore_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            // Clean up any orphaned temp snapshot/metadata folders and old self-updated binaries
            std::thread::spawn(|| {
                uxplay::cleanup_orphaned_temp_directories();
                updater::cleanup_old_binary();
            });

            let app_handle = app.handle().clone();
            let coordinator = AppCoordinator::new(app_handle.clone());
            app.manage(coordinator.clone());

            // Apply transparent WebView2 background + Windows Liquid Glass backdrop
            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                tray::apply_backdrop_to_window(
                    &main_win,
                    coordinator.is_effective_dark_mode(),
                    coordinator.glass_opacity(),
                );

                let main_app = app_handle.clone();
                let main_coord = coordinator.clone();
                main_win.on_window_event(move |event| match event {
                    WindowEvent::Resized(_) => {
                        main_coord.sync_display_window_layout();
                        if let Some(w) = main_app.get_webview_window("main") {
                            main_coord.schedule_persist_window_bounds(&w);
                        }
                    }
                    WindowEvent::Moved(_) => {
                        if let Some(w) = main_app.get_webview_window("main") {
                            main_coord.schedule_persist_window_bounds(&w);
                        }
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        // Pressing X hides to System Tray instead of quitting
                        api.prevent_close();
                        if let Some(w) = main_app.get_webview_window("main") {
                            let _ = w.set_skip_taskbar(true);
                            let _ = w.hide();
                        }
                    }
                    _ => {}
                });
            }

            if let Some(flyout_win) = app.get_webview_window("tray-flyout") {
                let _ = flyout_win.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                tray::apply_backdrop_to_window(
                    &flyout_win,
                    coordinator.is_effective_dark_mode(),
                    coordinator.glass_opacity(),
                );

                let flyout_app = app_handle.clone();
                flyout_win.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        tray::mark_flyout_blurred();
                        tray::hide_tray_flyout(&flyout_app);
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        tray::hide_tray_flyout(&flyout_app);
                    }
                    _ => {}
                });
            }

            tray::setup_tray(&app_handle)?;

            // Show main window unless launched with --minimized
            if !start_minimized {
                if let Some(main_win) = app.get_webview_window("main") {
                    coordinator.restore_main_window_bounds(&main_win);
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
            } else if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.set_skip_taskbar(true);
                let _ = main_win.hide();
            }

            // Run startup diagnostics and auto-start receiver if enabled
            let boot_coord = coordinator.clone();
            tauri::async_runtime::spawn(async move {
                let diag = boot_coord.refresh_diagnostics().await;
                let auto_start = boot_coord.snapshot().settings.auto_start_receiver;
                if (start_minimized || auto_start) && diag.engine_found {
                    let _ = boot_coord.start_receiver().await;
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::get_display_state,
            commands::get_logs,
            commands::get_diagnostic_report,
            commands::clear_logs,
            commands::update_settings,
            commands::set_run_at_startup,
            commands::toggle_receiver,
            commands::start_receiver,
            commands::stop_receiver,
            commands::refresh_diagnostics,
            commands::download_engine,
            commands::set_custom_engine_path,
            commands::configure_firewall,
            commands::open_recordings_folder,
            commands::open_bonjour_page,
            commands::hide_main_to_tray,
            commands::open_main_window,
            commands::hide_tray_flyout,
            commands::exit_application,
            commands::display_set_mode,
            commands::display_toggle_always_on_top,
            commands::display_toggle_pause,
            commands::display_get_default_screenshot_path,
            commands::display_save_screenshot,
            commands::display_hide,
            commands::display_sync_layout,
            commands::display_set_overlay_open,
            commands::set_glass_opacity_live,
            commands::set_accent_color_live,
            commands::set_stream_volume,
            commands::toggle_stream_mute,
            commands::clear_recent_devices,
            commands::check_for_updates,
            commands::install_available_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building CastPlay application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit = event {
                if let Some(coord) = app_handle.try_state::<Arc<AppCoordinator>>() {
                    coord.video_host.destroy_container();
                    crate::services::power_sleep::restore_default();
                }
                let _ = uxplay::kill_all_lingering_uxplay(400);
            }
        });
}
