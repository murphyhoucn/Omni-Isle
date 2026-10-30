mod catalog;
mod commands;
mod config;
mod java;
mod logging;
mod paths;
mod registry;
mod runner;
mod shell;
mod startup;
mod util;
mod window;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

use logging::{purge_old_logs, write_log};
use startup::{forward_startup_job, parse_startup_job_from_list, AppState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  purge_old_logs();
  write_log("INFO", "OmniIsle started");

  let args: Vec<String> = std::env::args().collect();
  let startup_job = parse_startup_job_from_list(&args);
  let silent_start = startup::is_silent_start(&args);
  let has_startup_job = startup_job.is_some();

  let app = tauri::Builder::default()
    .manage(AppState::new(startup_job.into_iter().collect()))
    .on_window_event(|window, event| {
      if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        if cfg!(debug_assertions) {
          write_log("INFO", "main window close requested in debug; allowing app exit");
          return;
        }
        api.prevent_close();
        let _ = window.hide();
        write_log("INFO", "main window close requested; hidden to tray");
      }
    })
    .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
      write_log(
        "INFO",
        &format!("single-instance callback argv={}", argv.join(" | ")),
      );
      let startup_job = parse_startup_job_from_list(&argv);
      forward_startup_job(app, startup_job);
      window::show_main_window(app);
    }))
    .invoke_handler(tauri::generate_handler![
      commands::run_script,
      commands::get_script_catalog,
      commands::create_script_item,
      commands::open_script_in_editor,
      commands::delete_script_item,
      commands::get_system_integration_config,
      commands::set_system_integration_config,
      commands::get_environment_configs,
      commands::set_environment_configs,
      commands::get_idle_hide_seconds,
      commands::set_idle_hide_seconds,
      commands::get_data_directory_info,
      commands::set_data_directory_root,
      commands::pick_data_directory,
      commands::pick_environment_executable,
      commands::open_url,
      commands::open_user_data_folder,
      commands::open_logs_folder,
      commands::write_app_log,
      commands::take_startup_job,
      window::sync_main_window_size
    ])
    .setup(move |app| {
      if let Some(main_window) = app.get_webview_window("main") {
        window::place_window_on_cursor_monitor_top_center(&main_window);
      }

      registry::refresh_context_menu_if_enabled();

      // The window is created hidden so an autostart launch (--silent) stays in
      // the tray. Normal launches and context-menu runs reveal it here.
      if !silent_start || has_startup_job {
        window::reveal_main_window(app.handle());
      }

      let show_item = MenuItem::with_id(app, "tray_show", "显示软件", true, None::<&str>)?;
      let quit_item = MenuItem::with_id(app, "tray_quit", "退出软件", true, None::<&str>)?;
      let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

      let icon = app.default_window_icon().ok_or("无法加载托盘图标")?.clone();

      let app_handle = app.handle().clone();
      TrayIconBuilder::with_id("main-tray")
        .menu(&tray_menu)
        .icon(icon)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |_tray, event| {
          if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
          } = event
          {
            window::show_main_window(&app_handle);
          }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
          "tray_show" => window::show_main_window(app),
          "tray_quit" => {
            write_log("INFO", "app exit from tray menu");
            runner::terminate_active_children();
            app.exit(0);
          }
          _ => {}
        })
        .build(app)?;

      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      Ok(())
    })
    .build(tauri::generate_context!())
    .expect("error while running tauri application");

  app.run(|_app_handle, event| {
    if let tauri::RunEvent::Exit = event {
      runner::terminate_active_children();
    }
  });
}
