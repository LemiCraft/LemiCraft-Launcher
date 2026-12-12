mod auth;
mod http;
mod auth_ely;
mod config;
mod crash_analysis;
mod discord_rpc;
#[cfg(windows)]
mod dpapi;
mod game;
mod map;
mod mods;
mod mrpack;
mod news;
mod entry_points;
mod notify;
mod profile;
mod provider_status;
mod rules;
#[cfg(not(windows))]
mod secret;
mod server_list;
mod server_status;
mod settings;
mod shell;
mod site_auth;
mod skin;
mod skin_elyby;
mod update;
mod violations;
mod window_effect;

use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_deep_link::DeepLinkExt;

// A link that arrives before the page can listen for events waits here; once the page has asked for it, links are emitted live
#[derive(Default)]
struct DeepLinkState {
    page_ready: bool,
    pending: Option<String>,
}

#[derive(Default)]
struct PendingDeepLink(std::sync::Mutex<DeepLinkState>);

#[tauri::command]
fn take_pending_deep_link(state: tauri::State<PendingDeepLink>) -> Option<String> {
    let mut guard = state.0.lock().ok()?;
    guard.page_ready = true;
    guard.pending.take()
}

fn deliver_deep_link(app: &tauri::AppHandle, url: String) {
    let live = match app.state::<PendingDeepLink>().0.lock() {
        Ok(mut guard) if !guard.page_ready => {
            guard.pending = Some(url.clone());
            false
        }
        _ => true,
    };
    if live {
        let _ = app.emit("deep-link-url", url);
    }
}

// Must build on the main thread; this fn must stay async or it can deadlock on Windows
#[tauri::command]
async fn open_logs_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("logs") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let app_handle = app.clone();
    app
        .run_on_main_thread(move || {
            let result = (|| {
                let builder = WebviewWindowBuilder::new(&app_handle, "logs", WebviewUrl::App("index.html".into()))
                    .title("Логи игры — LemiCraft")
                    .inner_size(640.0, 480.0)
                    .decorations(false);
                // the webview is white until the page's styles load; the same colour as the main window
                #[cfg(not(target_os = "macos"))]
                let builder = builder.background_color(tauri::window::Color(20, 19, 23, 255));
                #[cfg(target_os = "macos")]
                let builder = builder.transparent(true).shadow(true);
                builder.build().map_err(|err| err.to_string())?;
                Ok(())
            })();
            let _ = tx.send(result);
        })
        .map_err(|err| err.to_string())?;

    rx.await.map_err(|_| "Канал закрылся до ответа от главного потока".to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .manage(game::GameProcess::default())
    .manage(game::GameLogBuffer::default())
    .manage(discord_rpc::DiscordRpc::default())
    .manage(PendingDeepLink::default())
    .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
      if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
      }
    }))
    .plugin(tauri_plugin_deep_link::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_notification::init())
    .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![notify::AUTOSTART_ARG])))
    // Blocks WebView2 shortcuts (Ctrl+R, Ctrl+W...); PlatformOptions is the only part that works on Windows
    .plugin({
      let builder = tauri_plugin_prevent_default::Builder::new().with_flags(tauri_plugin_prevent_default::Flags::all());
      #[cfg(windows)]
      let builder = builder.platform(
        tauri_plugin_prevent_default::PlatformOptions::new()
          .browser_accelerator_keys(false)
          .default_context_menus(false),
      );
      builder.build()
    })
    .on_window_event(|window, event| {
      if matches!(event, tauri::WindowEvent::Focused(false) | tauri::WindowEvent::CloseRequested { .. }) && window.label() == "main" {
        shell::release_cursor(window.app_handle());
      }
    })
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }

      // macOS registers the scheme in Info.plist at bundle time; Windows/Linux need this at runtime (also for the portable exe)
      #[cfg(any(windows, target_os = "linux"))]
      let _ = app.deep_link().register_all();

      let handle = app.handle().clone();
      app.deep_link().on_open_url(move |event| {
        if let Some(url) = event.urls().into_iter().next() {
          deliver_deep_link(&handle, url.to_string());
        }
      });

      // Cold start via URL (app wasn't running yet): on_open_url alone won't cover this, and an event now would be lost
      if let Ok(Some(urls)) = app.deep_link().get_current() {
        if let Some(url) = urls.into_iter().next() {
          deliver_deep_link(app.handle(), url.to_string());
        }
      }

      #[cfg(not(windows))]
      app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;

      discord_rpc::start(app.handle().clone());
      #[cfg(windows)]
      notify::register_app_identity(app.handle());

      // Built in code, not from tauri.conf.json: only platforms with a window backdrop get a transparent window
      let main_config = app.config().app.windows.iter().find(|w| w.label == "main").cloned().ok_or("в tauri.conf.json нет окна main")?;
      let saved = settings::load();
      let translucent = saved.translucent && window_effect::is_supported();
      let mut builder = WebviewWindowBuilder::from_config(app.handle(), &main_config)?
        .transparent(window_effect::is_supported())
        // the map page of the site is not sandboxed, so the window itself must not be led away from the app
        .on_navigation(shell::navigation_allowed);
      // words of letters and underscores; anything else is dropped before it reaches the script
      let word = |text: &str| -> String { text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect() };
      let mut script = format!("window.__LC_ACCENT__ = '{}'; window.__LC_GLASS__ = {};", word(&saved.accent), saved.glass.min(100));
      if translucent {
        script.push_str(&format!(" window.__LC_TRANSLUCENT__ = true; window.__LC_MATERIAL__ = '{}';", word(&saved.window_material)));
      }
      builder = builder.initialization_script(script);
      #[cfg(target_os = "macos")]
      {
        builder = builder.shadow(true);
      }
      let main_window = builder.build()?;
      if notify::started_by_system() {
        let _ = main_window.minimize();
      }
      window_effect::apply(app.handle(), translucent, &saved.window_material);

      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      game::play,
      game::stop_game,
      game::is_game_running,
      game::read_current_log,
      game::get_log_buffer,
      discord_rpc::set_discord_page,
      game::move_game_files,
      auth::login_microsoft,
      auth::cancel_microsoft_login,
      auth_ely::login_elyby,
      auth_ely::cancel_elyby_login,
      auth::get_current_account,
      auth::logout,
      server_status::get_server_status,
      server_status::get_cached_server_status,
      mrpack::stage_mrpack,
      mrpack::preview_mrpack,
      mrpack::apply_mrpack,
      mrpack::stage_modrinth_pack,
      mrpack::check_modrinth_pack_update,
      mrpack::recheck_modrinth_pack,
      mrpack::installed_pack,
      profile::get_profile,
      profile::get_cached_profile,
      notify::show_news_toast,
      notify::show_launcher_notification,
      notify::get_autostart,
      notify::set_autostart,
      profile::get_player_profile,
      profile::get_online_players,
      entry_points::get_entry_routes,
      entry_points::probe_entry_points,
      entry_points::get_cached_entry_points,
      settings::get_settings,
      settings::save_settings,
      news::get_news,
      news::get_cached_news,
      news::get_more_news,
      shell::open_external,
      game::open_game_folder,
      game::get_default_game_dir,
      game::is_game_installed,
      settings::get_total_ram_gb,
      map::get_my_claims,
      shell::hold_cursor,
      window_effect::get_translucency_support,
      window_effect::get_window_materials,
      window_effect::apply_window_effect,
      skin::fetch_skin_data_uri,
      skin::get_current_account_skins,
      skin::get_cached_current_account_skins,
      skin::upload_current_account_skin,
      skin::apply_current_account_skin,
      skin::delete_current_account_skin,
      skin_elyby::has_elyby_skin_session,
      skin_elyby::clear_elyby_skin_session,
      skin_elyby::open_elyby_web_login,
      skin_elyby::finish_elyby_web_login,
      skin_elyby::get_elyby_skins,
      skin_elyby::get_cached_elyby_skins,
      skin_elyby::wear_elyby_skin,
      skin_elyby::take_off_elyby_skin,
      skin_elyby::delete_elyby_skin,
      skin_elyby::upload_elyby_skin,
      update::check_for_update,
      update::download_and_install_update,
      update::install_update_in_app,
      mods::get_cached_mod_catalog,
      mods::get_mod_catalog,
      mods::get_installed_mods,
      mods::export_mod_selection,
      mods::preview_import_code,
      mods::install_mods,
      mods::apply_import_bundle,
      mods::uninstall_import_bundle,
      mods::get_installed_import_bundle,
      mods::uninstall_mod,
      mods::get_official_pack,
      mods::get_installed_official_pack_version,
      mods::apply_official_pack,
      mods::uninstall_official_pack,
      rules::get_cached_rules,
      rules::get_rules,
      violations::get_violations,
      provider_status::check_provider_status,
      take_pending_deep_link,
      open_logs_window
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
