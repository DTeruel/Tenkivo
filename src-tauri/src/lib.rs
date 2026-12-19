use std::{fs, io::Write, path::Path};
#[tauri::command]
async fn generate_cloudflare_image(account: String, token: String, prompt: String) -> Result<String, String> {
    if account.len() != 32 || !account.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Enter a valid Cloudflare account ID.".into());
    }
    let url = format!("https://api.cloudflare.com/client/v4/accounts/{account}/ai/run/@cf/black-forest-labs/flux-1-schnell");
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(120)).build().map_err(|e| e.to_string())?;
    let response = client.post(url).bearer_auth(token).json(&serde_json::json!({"prompt":prompt}))
        .send().await.map_err(|_| "Could not reach Cloudflare. Check your connection and try again.")?;
    let status = response.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 | 403 => "Access denied. Check the account ID and Workers AI token permissions.".into(),
            429 => "Cloudflare quota or rate limit reached. Try again later.".into(),
            _ => format!("Cloudflare returned HTTP {status}. Check your account and model access."),
        });
    }
    let json: serde_json::Value = response.json().await.map_err(|_| "Unexpected Cloudflare response.")?;
    let image = json.pointer("/result/image").and_then(|v| v.as_str()).filter(|v| !v.is_empty())
        .ok_or("Cloudflare returned no image.")?;
    Ok(format!("data:image/jpeg;base64,{image}"))
}

mod app_data;
mod attachments;
mod page_storage;
mod history_cleanup;
mod diagnostics;
mod export;
mod updates;
#[cfg(windows)]
mod screen_picker;
mod online;
#[tauri::command]
async fn pick_screen_color() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        return tauri::async_runtime::spawn_blocking(screen_picker::pick).await.map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    Err("Screen color picking is unavailable on this platform.".into())
}
#[tauri::command]
fn update_status() -> bool {
    std::env::args().nth(1).as_deref() == Some("--update-failed")
}
#[tauri::command]
fn should_reset_opening_mode_prompt() -> bool {
    std::env::args_os().nth(1).is_some_and(|arg| arg == "--reset-opening-mode-prompt")
}
#[tauri::command]
fn restart_after_update(app: tauri::AppHandle) {
    app.exit(0);
}

fn project_file(path: &str) -> Result<&Path, String> {
    let file = Path::new(path);
    if file.is_absolute() && file.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("tkv")) {
        Ok(file)
    } else {
        Err("Choose a Tenkivo project file (.tkv).".into())
    }
}

#[tauri::command]
fn open_project_folder(path: String) -> Result<(), String> {
    let folder = project_file(&path)?.parent().filter(|folder| folder.is_dir())
        .ok_or("The project folder is unavailable.")?;
    attachments::system_open(folder)
}

#[tauri::command]
fn startup_project() -> Option<String> {
    let arg = std::env::args_os().nth(1)?;
    let path = std::path::absolute(arg).ok()?;
    let text = path.to_str()?;
    project_file(text).ok().map(|_| text.to_owned())
}

#[cfg(windows)]
fn register_project_files() -> std::io::Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    let exe = std::env::current_exe()?;
    let exe = dunce::simplified(&exe).display();
    let classes = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Classes")?.0;
    let prog_id = "Tenkivo.Project";
    let class = classes.create_subkey(prog_id)?.0;
    let command = class.create_subkey(r"shell\open\command")?.0;
    let extension = classes.create_subkey(".tkv")?.0;
    let open_command = format!(r#""{exe}" "%1""#);
    let current = extension.get_value::<String,_>("");
    if command.get_value::<String,_>("").ok().as_ref() == Some(&open_command) && current.is_ok() {
        return Ok(());
    }
    class.set_value("", &"Tenkivo Project")?;
    class.create_subkey("DefaultIcon")?.0.set_value("", &format!(r#""{exe}",0"#))?;
    command.set_value("", &open_command)?;
    extension.create_subkey("OpenWithProgids")?.0.set_value(prog_id, &"")?;
    if current.unwrap_or_default().is_empty() { extension.set_value("", &prog_id)?; }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); }
    Ok(())
}

#[cfg_attr(not(target_os = "android"), tauri::command)]
fn project_availability(path: String) -> Result<&'static str, String> {
    Ok(match fs::metadata(project_file(&path)?) {
        Ok(meta) if meta.is_file() => "Available",
        Ok(_) => "Missing",
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => "Missing",
        Err(error) => {
            diagnostics::error("Check project availability", error);
            "Unavailable"
        },
    })
}

#[cfg_attr(not(target_os = "android"), tauri::command)]
fn open_project(path: String) -> Result<String, String> {
    let target = project_file(&path)?;
    let raw = fs::read_to_string(target).map_err(|e| e.to_string())?;
    if let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(&raw) {
        if doc["version"] == 2 {
            page_storage::expand(&mut doc, |key| fs::read(target.with_extension("pages").join(format!("{key}.json"))).map_err(|e| e.to_string()))?;
            page_storage::local_images(&mut doc,&target.with_extension("pages"),false)?;
            return Ok(doc.to_string());
        }
    }
    Ok(raw)
}

#[cfg(test)]
mod project_tests {
    use super::*;
    #[test]
    fn migrate_move_and_reopen_shared_canvas_files() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Design.tkv");
        let page=serde_json::json!({"id":"p","items":[{"kind":"Image","source":"data:image/png;base64,YQ=="}]});
        let document=serde_json::json!({"version":1,"pages":[page],"pageHistory":[{"page":page}]});
        let raw=document.to_string();
        fs::write(&project,&raw).unwrap();
        save_project(project.to_str().unwrap().into(),raw.clone()).unwrap();
        assert_eq!(fs::read_to_string(project.with_extension("tkv.v1-backup")).unwrap(),raw);
        assert_eq!(fs::read_dir(project.with_extension("pages")).unwrap().filter_map(Result::ok).filter(|e|e.path().extension().is_some_and(|v|v!="lock")).count(),2);
        let output=open_project(project.to_str().unwrap().into()).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&output).unwrap(),document);
    }
    #[test]
    fn recent_file_can_be_reopened_and_saved_at_the_same_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Recent.tkv").to_str().unwrap().to_owned();
        assert_eq!(project_availability(path.clone()).unwrap(), "Missing");
        save_project(path.clone(), "original".into()).unwrap();
        assert_eq!(project_availability(path.clone()).unwrap(), "Available");
        assert_eq!(open_project(path.clone()).unwrap(), "original");
        save_project(path.clone(), "edited".into()).unwrap();
        assert_eq!(open_project(path.clone()).unwrap(), "edited");
        fs::remove_file(&path).unwrap();
        assert_eq!(project_availability(path).unwrap(), "Missing");
    }
}

#[cfg_attr(not(target_os = "android"), tauri::command)]
fn save_project(path: String, document: String) -> Result<(), String> {
    let target = project_file(&path)?;
    let parent = target.parent().ok_or("Invalid project location.")?;
    let _lock = history_cleanup::lock(target)?;
    let mut document = document;
    if let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(&document) {
        if doc["version"] == 1 && doc["pages"].is_array() {
            let folder = target.with_extension("pages");
            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            page_storage::local_images(&mut doc,&folder,true)?;
            for (key, bytes) in page_storage::split(&mut doc)? {
                let dest = folder.join(format!("{key}.json"));
                if fs::read(&dest).is_ok_and(|stored| stored == bytes) {continue;}
                let mut tmp = tempfile::NamedTempFile::new_in(&folder).map_err(|e| e.to_string())?;
                tmp.write_all(&bytes).and_then(|_| tmp.as_file().sync_all()).map_err(|e| e.to_string())?;
                tmp.persist(dest).map_err(|e| e.to_string())?;
            }
            if target.is_file() && !target.with_extension("tkv.v1-backup").exists() {
                let old = fs::read(target).map_err(|e| e.to_string())?;
                if serde_json::from_slice::<serde_json::Value>(&old).is_ok_and(|v| v["version"]==1) {
                    let mut backup = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
                    backup.write_all(&old).and_then(|_| backup.as_file().sync_all()).map_err(|e| e.to_string())?;
                    backup.persist_noclobber(target.with_extension("tkv.v1-backup")).map_err(|e| e.to_string())?;
                }
            }
            document=serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        }
    }
    let mut draft = tempfile::NamedTempFile::new_in(parent).map_err(|err| err.to_string())?;
    draft
        .write_all(document.as_bytes())
        .map_err(|err| err.to_string())?;
    draft.as_file().sync_all().map_err(|err| err.to_string())?;
    draft.persist(target).map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(target_os = "android")]
mod android_documents;
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if updates::apply_if_staged() {
        return;
    }
    updates::cleanup_after_update();
    #[cfg(windows)]
    {
        let register_only = std::env::args_os().nth(1).is_some_and(|arg| arg == "--register-project-files");
        if register_only || !cfg!(debug_assertions) {
            let result = register_project_files();
            if register_only { std::process::exit(if result.is_ok() { 0 } else { 1 }); }
            if let Err(error) = result {
                diagnostics::error("Register project file association", error);
            }
        }
    }
    #[cfg(target_os = "android")]
    use android_documents as documents;
    #[cfg(not(target_os = "android"))]
    use crate as documents;
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let window_flags = tauri_plugin_window_state::StateFlags::POSITION
        | tauri_plugin_window_state::StateFlags::MAXIMIZED
        | tauri_plugin_window_state::StateFlags::SIZE;
    #[cfg(desktop)]
    let builder = builder.plugin(
        tauri_plugin_window_state::Builder::default()
            .with_state_flags(window_flags)
            .skip_initial_state("main")
            .build(),
    );
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri::plugin::Builder::<tauri::Wry, ()>::new("reader-updater").setup(|app, api| {
        use tauri::Manager;
        app.manage(api.register_android_plugin("studio.gamedesign.workspace","ReaderUpdater")?);
        Ok(())
    }).build()).plugin(tauri_plugin_fs::init()).plugin(tauri_plugin_opener::init());
    builder
        .setup(move |app| {
            use tauri::Manager;
            let local_data = app.path().local_data_dir()?;
            diagnostics::start_trace(local_data.join("Tenkivo").join("Diagnostics"));
            let session_dir = app.path().app_local_data_dir()?;
            let cache_root = local_data.join("Tenkivo").join("Cache").join("Projects");
            app_data::migrate(&local_data, &session_dir, &cache_root);
            app.manage(online::Online::new(session_dir, cache_root));

            // Move the WebView profile before WebView2 opens its storage.
            let config = app.config().app.windows.first().ok_or("Missing main window config")?;
            let window_builder = tauri::WebviewWindowBuilder::from_config(app, config)?;
            #[cfg(desktop)]
            let window_builder = window_builder.visible(false);
            let window = window_builder.build()?;
            #[cfg(desktop)]
            {
                use tauri_plugin_window_state::WindowExt;
                if let Err(error) = window.restore_state(window_flags) {
                    diagnostics::error("Restore window placement", error);
                }
            }
            #[cfg(windows)]
            {
                use webview2_com::{
                    AcceleratorKeyPressedEventHandler,
                    Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3,
                };
                use windows::core::Interface;
                use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_J, VK_MENU, VK_SHIFT};
                window.with_webview(|view| unsafe {
                    if let Ok(webview)=view.controller().CoreWebView2(){
                        use webview2_com::Microsoft::Web::WebView2::Win32::*;
                        let failed=webview2_com::ProcessFailedEventHandler::create(Box::new(|_,args|{
                            let mut kind=COREWEBVIEW2_PROCESS_FAILED_KIND(-1);
                            let mut reason=COREWEBVIEW2_PROCESS_FAILED_REASON(-1);
                            let mut exit=0;
                            if let Some(args)=args{
                                let _=args.ProcessFailedKind(&mut kind);
                                if let Ok(detail)=args.cast::<ICoreWebView2ProcessFailedEventArgs2>(){
                                    let _=detail.Reason(&mut reason);
                                    let _=detail.ExitCode(&mut exit);
                                }
                            }
                            diagnostics::trace(&format!("WebView2 failure kind={} reason={} exit={exit}",kind.0,reason.0));
                            Ok(())
                        }));
                        let mut cookie=0;
                        if webview.add_ProcessFailed(&failed,&mut cookie).is_err(){diagnostics::trace("WebView2 monitor unavailable");}
                    }
                    let settings = view.controller().CoreWebView2()
                        .and_then(|webview| webview.Settings())
                        .and_then(|settings| settings.cast::<ICoreWebView2Settings3>())
                        .and_then(|settings| settings.SetAreBrowserAcceleratorKeysEnabled(false));
                    if let Err(error) = settings {
                        diagnostics::error("Disable browser shortcuts", error);
                    }
                    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(|_, args| {
                        if let Some(args) = args {
                            let mut key = 0;
                            args.VirtualKey(&mut key)?;
                            if key == u32::from(VK_J.0) && GetKeyState(VK_CONTROL.0.into()) < 0
                                && GetKeyState(VK_SHIFT.0.into()) >= 0 && GetKeyState(VK_MENU.0.into()) >= 0 {
                                args.SetHandled(true)?;
                            }
                        }
                        Ok(())
                    }));
                    let mut token = 0;
                    if let Err(error) = view.controller().add_AcceleratorKeyPressed(&handler, &mut token) {
                        diagnostics::error("Register downloads shortcut handler", error);
                    }
                })?;
            }
            #[cfg(desktop)]
            window.show()?;
            #[cfg(not(desktop))]
            let _ = window;
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            generate_cloudflare_image,
            diagnostics::take_native_diagnostics,
            diagnostics::memory_sample,
            online::files::store_canvas_image,
            online::github_client_id,
            online::online_sign_in,
            online::online_poll,
            online::online_restore,
            online::online_sign_out,
            online::online_open,
            online::online_canvas,
            online::online_save,
            online::history_file_sizes,
            history_cleanup::cleanup_local_history,
            online::open_project_cache,
            online::presence::online_page_presence,
            online::clear_project_cache,
            online::files::online_attachment_size,
            online::files::stage_online_attachment,
            online::files::online_attachment_path,
            online::files::save_online_project_locally,
            online::access::online_discover,
            online::access::online_stop_discovery,
            online::access::online_project_access,
            online::access::online_find_user,
            online::access::online_invite_collaborator,
            online::access::online_remove_editor,
            online::access::online_cancel_invitation,
            documents::open_project,
            startup_project,
            documents::project_availability,
            open_project_folder,
            export::export_zip,
            export::export_pdf,
            export::open_pdf_location,
            attachments::import_attachments,
            attachments::clipboard_attachment_path,
            attachments::canvas_image_bytes,
            attachments::attachment_image,
            attachments::read_markdown,
            attachments::save_markdown,
            attachments::create_note_file,
            online::files::stage_markdown,
            attachments::read_embedded_image,
            attachments::attachment_media,
            attachments::open_attachment,
            attachments::reveal_attachment,
            attachments::open_web,
            pick_screen_color,
            attachments::web_preview,
            documents::save_project,
            updates::check_update,
            updates::install_update,
            restart_after_update,
            update_status,
            should_reset_opening_mode_prompt
        ])
        .run(tauri::generate_context!())
        .expect("Could not start Tenkivo");
}
