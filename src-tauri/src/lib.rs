#![allow(linker_messages)]

mod database;
mod ffmpeg;
mod videoserver;
mod license;

use database::{Database, Project, TagButton, TagEvent, Botonera, DetalleDef, LicenseRecord, Folder};
use ffmpeg::{ClipExport, OverlaySegment, FreezeSegment, cut_clips_batch, overlay_image_on_video, finalize_live_segments};
use tauri::Manager;
use std::sync::Mutex;
use std::path::PathBuf;

struct AppState {
    db: Database,
    video_server_port: Mutex<u16>,
    resource_dir: PathBuf,
}

#[tauri::command]
fn create_project(state: tauri::State<AppState>, project: Project) -> Result<(), String> {
    state.db.create_project(&project).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_projects(state: tauri::State<AppState>) -> Result<Vec<Project>, String> {
    state.db.get_projects().map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_project(state: tauri::State<AppState>, project_id: String) -> Result<(), String> {
    state.db.delete_project(&project_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_project(state: tauri::State<AppState>, project: Project) -> Result<(), String> {
    state.db.update_project(&project).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_folder(state: tauri::State<AppState>, name: String, parent_id: Option<String>) -> Result<Folder, String> {
    state.db.create_folder(&name, parent_id.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_folders(state: tauri::State<AppState>) -> Result<Vec<Folder>, String> {
    state.db.get_folders().map_err(|e| e.to_string())
}

#[tauri::command]
fn rename_folder(state: tauri::State<AppState>, folder_id: String, name: String) -> Result<(), String> {
    state.db.rename_folder(&folder_id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_folder(state: tauri::State<AppState>, folder_id: String) -> Result<(), String> {
    state.db.delete_folder(&folder_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_project_folder(state: tauri::State<AppState>, project_id: String, folder_id: Option<String>) -> Result<(), String> {
    state.db.set_project_folder(&project_id, folder_id.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn path_exists(path: String) -> Result<bool, String> {
    Ok(std::path::Path::new(&path).exists())
}

#[tauri::command]
fn add_event(state: tauri::State<AppState>, event: TagEvent) -> Result<(), String> {
    state.db.add_event(&event).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_events(state: tauri::State<AppState>, project_id: String) -> Result<Vec<TagEvent>, String> {
    state.db.get_events(&project_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_event(state: tauri::State<AppState>, event_id: String) -> Result<(), String> {
    state.db.delete_event(&event_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_buttons(state: tauri::State<AppState>, botonera_id: String, buttons: Vec<TagButton>) -> Result<(), String> {
    state.db.save_buttons(&botonera_id, &buttons).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_buttons(state: tauri::State<AppState>, botonera_id: String) -> Result<Vec<TagButton>, String> {
    state.db.get_buttons(&botonera_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_botonera(state: tauri::State<AppState>, name: String) -> Result<Botonera, String> {
    state.db.create_botonera(&name).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_botoneras(state: tauri::State<AppState>) -> Result<Vec<Botonera>, String> {
    state.db.get_botoneras().map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_botonera(state: tauri::State<AppState>, botonera_id: String) -> Result<(), String> {
    state.db.delete_botonera(&botonera_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn rename_botonera(state: tauri::State<AppState>, botonera_id: String, name: String) -> Result<(), String> {
    state.db.rename_botonera(&botonera_id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_default_botonera_id(state: tauri::State<AppState>) -> Result<String, String> {
    state.db.get_default_botonera_id().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_detalle_defs(state: tauri::State<AppState>, botonera_id: String, defs: Vec<DetalleDef>) -> Result<(), String> {
    state.db.save_detalle_defs(&botonera_id, &defs).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_detalle_defs(state: tauri::State<AppState>, botonera_id: String) -> Result<Vec<DetalleDef>, String> {
    state.db.get_detalle_defs(&botonera_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn probe_video(state: tauri::State<AppState>, path: String) -> Result<String, String> {
    ffmpeg::probe_video(&path, &state.resource_dir)
}

#[tauri::command]
fn export_clips(state: tauri::State<AppState>, clips: Vec<ClipExport>) -> Result<Vec<String>, String> {
    cut_clips_batch(&clips, &state.resource_dir)
}

#[tauri::command]
fn merge_clips(state: tauri::State<AppState>, clips: Vec<ClipExport>, output_path: String) -> Result<String, String> {
    ffmpeg::merge_clips_batch(&clips, &output_path, &state.resource_dir)
}

#[tauri::command]
fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Error al leer archivo: {}", e))
}

#[tauri::command]
fn write_export_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, &content).map_err(|e| format!("Error al escribir archivo: {}", e))
}

#[tauri::command]
fn write_base64_file(path: String, base64: String) -> Result<(), String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&base64)
        .map_err(|e| format!("Error decoding base64: {}", e))?;
    std::fs::write(&path, &bytes).map_err(|e| format!("Error al escribir archivo: {}", e))
}

#[tauri::command]
fn save_drawing(state: tauri::State<AppState>, project_id: String, strokes_json: String) -> Result<(), String> {
    state.db.save_drawing(&project_id, &strokes_json).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_drawing(state: tauri::State<AppState>, project_id: String) -> Result<Option<String>, String> {
    state.db.get_drawing(&project_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_video_url(state: tauri::State<AppState>, path: String) -> Result<String, String> {
    let port = state.video_server_port.lock().unwrap();
    Ok(format!("http://127.0.0.1:{}/video?path={}", port, url_encode(&path)))
}

fn live_dir_for(app: &tauri::AppHandle, project_id: &str) -> Result<PathBuf, String> {
    if project_id.is_empty() || project_id.contains("..") || project_id.contains('/') || project_id.contains('\\') {
        return Err("Identificador de proyecto no válido".into());
    }
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("live").join(project_id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Error al crear directorio de grabación: {}", e))?;
    Ok(dir)
}

#[tauri::command]
fn get_live_dir(app: tauri::AppHandle, project_id: String) -> Result<String, String> {
    let dir = live_dir_for(&app, &project_id)?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
fn append_live_chunk(app: tauri::AppHandle, project_id: String, file_name: String, data_b64: String) -> Result<(), String> {
    use base64::Engine as _;
    if file_name.contains("..") || file_name.contains('/') || file_name.contains('\\') {
        return Err("Nombre de segmento no válido".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&data_b64)
        .map_err(|e| format!("Error decoding base64: {}", e))?;
    if bytes.is_empty() {
        return Ok(());
    }
    let dir = live_dir_for(&app, &project_id)?;
    let path = dir.join(&file_name);
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)
        .map_err(|e| format!("Error al abrir archivo de grabación: {}", e))?;
    file.write_all(&bytes).map_err(|e| format!("Error al escribir chunk: {}", e))
}

#[tauri::command]
async fn finalize_live_recording(app: tauri::AppHandle, state: tauri::State<'_, AppState>, project_id: String) -> Result<Project, String> {
    let resource_dir = state.resource_dir.clone();
    let pid = project_id.clone();
    let output: PathBuf = tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf, String> {
        let dir = live_dir_for(&app, &pid)?;
        let mut segments: Vec<PathBuf> = Vec::new();
        let entries = std::fs::read_dir(&dir).map_err(|e| e.to_string())?;
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() { continue }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !name.starts_with("seg") { continue }
            let ext_ok = name.ends_with(".webm") || name.ends_with(".mp4");
            if ext_ok { segments.push(p); }
        }
        segments.sort();
        if segments.is_empty() {
            return Err("No se encontraron segmentos de grabación para finalizar".into());
        }
        let ext = segments[0].extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "webm".into());
        let output = dir.join(format!("partido-final.{}", ext));
        finalize_live_segments(&segments, &output, &resource_dir)?;
        // Clean up raw segments only after a successful concat
        for seg in &segments {
            let _ = std::fs::remove_file(seg);
        }
        Ok(output)
    })
    .await
    .map_err(|e| format!("Error en tarea de finalización: {}", e))??;

    state.db.set_project_recording_result(&project_id, &output.to_string_lossy(), "file").map_err(|e| e.to_string())?;
    state.db.get_project(&project_id).map_err(|e| e.to_string())?
        .ok_or_else(|| "Proyecto no encontrado tras finalizar".into())
}

#[tauri::command]
fn discard_live_recording(app: tauri::AppHandle, project_id: String) -> Result<(), String> {
    let dir = live_dir_for(&app, &project_id)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("Error al eliminar la grabación: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
fn get_app_temp_dir(app: tauri::AppHandle) -> Result<String, String> {
    let dir = app.path().temp_dir().map_err(|e| e.to_string())?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
fn export_video_overlay(state: tauri::State<AppState>, video_path: String, overlay_path: String, output_path: String) -> Result<String, String> {
    overlay_image_on_video(&video_path, &overlay_path, &output_path, &state.resource_dir)
}

#[tauri::command]
fn export_video_overlay_segments(state: tauri::State<AppState>, video_path: String, overlays: Vec<OverlaySegment>, output_path: String, video_start_time: f64, video_end_time: f64, output_width: i32, output_height: i32) -> Result<String, String> {
    ffmpeg::overlay_images_with_timeline(&video_path, &overlays, &output_path, &state.resource_dir, video_start_time, video_end_time, output_width, output_height)
}

#[tauri::command]
fn export_video_freeze(state: tauri::State<AppState>, video_path: String, overlays: Vec<FreezeSegment>, start_time: f64, end_time: f64, output_path: String, output_width: i32, output_height: i32) -> Result<String, String> {
    ffmpeg::export_video_freeze(&video_path, &overlays, start_time, end_time, &output_path, &state.resource_dir, output_width, output_height)
}

fn url_encode(s: &str) -> String {
    let mut result = String::new();
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(byte as char);
            }
            b' ' => result.push_str("%20"),
            _ => result.push_str(&format!("%{:02X}", byte)),
        }
    }
    result
}

#[tauri::command]
fn check_license(state: tauri::State<AppState>) -> Result<license::LicenseStatus, String> {
    // Check if there's an active license in DB
    let active = state.db.get_active_license().map_err(|e| e.to_string())?;

    // If no active license in DB, try restoring from backup
    let active = match active {
        Some(lic) => Some(lic),
        None => {
            if let Some(backup) = license::read_backup() {
                let _ = state.db.restore_license_from_backup(
                    &backup.license_key,
                    &backup.license_type,
                    backup.expires_at.as_deref(),
                    &backup.activated_at,
                );
                state.db.get_active_license().map_err(|e| e.to_string())?
            } else {
                None
            }
        }
    };

    let trial_used = state.db.get_app_meta("trial_used").map_err(|e| e.to_string())?
        .map(|v| v == "true")
        .unwrap_or(false);

    match active {
        None => Ok(license::LicenseStatus {
            valid: false,
            license_type: None,
            expires_at: None,
            days_remaining: None,
            trial_available: !trial_used,
        }),
        Some(lic) => {
            // Trial licenses are locally generated — skip signature verification
            if lic.license_type == "trial" {
                if let Some(ref exp) = lic.expires_at {
                    let exp_ts = chrono::NaiveDateTime::parse_from_str(exp, "%Y-%m-%dT%H:%M:%S")
                        .and_then(|ndt| Ok(chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(ndt, chrono::Utc)))
                        .ok();
                    if let Some(exp_dt) = exp_ts {
                        let now = chrono::Utc::now();
                        if now > exp_dt {
                            return Ok(license::LicenseStatus {
                                valid: false,
                                license_type: Some(lic.license_type),
                                expires_at: lic.expires_at,
                                days_remaining: Some(0),
                                trial_available: false,
                            });
                        }
                        let days = (exp_dt - now).num_days();
                        return Ok(license::LicenseStatus {
                            valid: true,
                            license_type: Some(lic.license_type),
                            expires_at: lic.expires_at,
                            days_remaining: Some(days),
                            trial_available: false,
                        });
                    }
                }
                return Ok(license::LicenseStatus {
                    valid: true,
                    license_type: Some(lic.license_type),
                    expires_at: lic.expires_at,
                    days_remaining: None,
                    trial_available: false,
                });
            }

            // Verify signature — if key is corrupted/invalid, treat as no license
            let payload = match license::verify_and_extract(&lic.license_key) {
                Ok(p) => p,
                Err(_) => {
                    return Ok(license::LicenseStatus {
                        valid: false,
                        license_type: None,
                        expires_at: None,
                        days_remaining: None,
                        trial_available: !trial_used,
                    });
                }
            };

            // Check expiry
            if let Some(expiry_ts) = payload.expiry {
                let now = chrono::Utc::now().timestamp();
                if now > expiry_ts {
                    return Ok(license::LicenseStatus {
                        valid: false,
                        license_type: Some(lic.license_type),
                        expires_at: lic.expires_at,
                        days_remaining: Some(0),
                        trial_available: !trial_used,
                    });
                }
                let days = (expiry_ts - now) / 86400;
                Ok(license::LicenseStatus {
                    valid: true,
                    license_type: Some(lic.license_type),
                    expires_at: lic.expires_at,
                    days_remaining: Some(days),
                    trial_available: !trial_used,
                })
            } else {
                // Perpetual
                Ok(license::LicenseStatus {
                    valid: true,
                    license_type: Some(lic.license_type),
                    expires_at: None,
                    days_remaining: None,
                    trial_available: !trial_used,
                })
            }
        }
    }
}

#[tauri::command]
fn activate_license(state: tauri::State<AppState>, key: String) -> Result<(bool, String), String> {
    let payload = license::verify_and_extract(&key).map_err(|e| e.to_string())?;

    if state.db.license_key_exists(&key).map_err(|e| e.to_string())? {
        return Ok((false, "Esta licencia ya ha sido utilizada".into()));
    }

    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let expires_at = payload.expiry.map(|ts| {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|dt| dt.format("%Y-%m-%dT%H:%M:%S").to_string())
            .unwrap_or_default()
    });

    // Deactivate any existing license first
    state.db.deactivate_all_licenses().map_err(|e| e.to_string())?;

    let record = LicenseRecord {
        id: format!("lic-{}", uuid::Uuid::new_v4()),
        license_key: key.clone(),
        license_type: payload.license_type.clone(),
        expires_at: expires_at.clone(),
        activated_at: now.clone(),
        is_active: true,
    };
    state.db.insert_license(&record).map_err(|e| e.to_string())?;

    // Save backup to %PROGRAMDATA%
    let _ = license::save_backup(&key, &payload, &now);

    Ok((true, "Licencia activada correctamente".into()))
}

#[tauri::command]
fn deactivate_license(state: tauri::State<AppState>) -> Result<(), String> {
    state.db.deactivate_all_licenses().map_err(|e| e.to_string())?;
    license::delete_backup().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn start_trial(state: tauri::State<AppState>) -> Result<(bool, String), String> {
    let trial_used = state.db.get_app_meta("trial_used").map_err(|e| e.to_string())?
        .map(|v| v == "true")
        .unwrap_or(false);

    if trial_used {
        return Ok((false, "La prueba gratuita ya ha sido utilizada en esta instalación".into()));
    }

    let now = chrono::Utc::now();
    let expires = now + chrono::Duration::days(30);
    let now_str = now.format("%Y-%m-%dT%H:%M:%S").to_string();
    let expires_str = expires.format("%Y-%m-%dT%H:%M:%S").to_string();

    // Deactivate any existing license
    state.db.deactivate_all_licenses().map_err(|e| e.to_string())?;

    let record = LicenseRecord {
        id: format!("lic-{}", uuid::Uuid::new_v4()),
        license_key: String::new(),
        license_type: "trial".into(),
        expires_at: Some(expires_str),
        activated_at: now_str,
        is_active: true,
    };
    state.db.insert_license(&record).map_err(|e| e.to_string())?;
    state.db.set_app_meta("trial_used", "true").map_err(|e| e.to_string())?;

    Ok((true, "Prueba activada correctamente — 30 días".into()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let video_server = videoserver::VideoServer::start().expect("failed to start video server");
    let server_port = video_server.port;

    // Auto-grant camera/microphone permission prompts inside WebView2 (needed for live capture).
    // Preserves any browser args already configured by the user.
    #[cfg(target_os = "windows")]
    {
        const FLAG: &str = "--use-fake-ui-for-media-stream";
        let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
        if !existing.contains(FLAG) {
            let merged = if existing.is_empty() { FLAG.to_string() } else { format!("{} {}", existing, FLAG) };
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", merged);
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_focus();
            }
        }))
        .setup(move |app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let app_dir = app.path().app_data_dir().expect("failed to get app data dir");
            let db = Database::new(app_dir).expect("failed to initialize database");
            let resource_dir = app.path().resource_dir().expect("failed to get resource dir");

            app.manage(AppState {
                db,
                video_server_port: Mutex::new(server_port),
                resource_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            create_project,
            get_projects,
            delete_project,
            update_project,
            create_folder,
            get_folders,
            rename_folder,
            delete_folder,
            set_project_folder,
            path_exists,
            add_event,
            get_events,
            delete_event,
            save_buttons,
            get_buttons,
            create_botonera,
            get_botoneras,
            delete_botonera,
            rename_botonera,
            get_default_botonera_id,
            save_detalle_defs,
            get_detalle_defs,
            probe_video,
            read_file,
            export_clips,
            merge_clips,
            write_export_file,
            write_base64_file,
            save_drawing,
            get_drawing,
            get_video_url,
            get_app_temp_dir,
            get_live_dir,
            append_live_chunk,
            finalize_live_recording,
            discard_live_recording,
            export_video_overlay,
            export_video_overlay_segments,
            export_video_freeze,
            check_license,
            activate_license,
            deactivate_license,
            start_trial,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
