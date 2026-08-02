#![allow(linker_messages)]

mod database;
mod ffmpeg;
mod videoserver;

use database::{Database, Project, TagButton, TagEvent, Botonera, DetalleDef};
use ffmpeg::{ClipExport, OverlaySegment, cut_clips_batch, overlay_image_on_video};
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let video_server = videoserver::VideoServer::start().expect("failed to start video server");
    let server_port = video_server.port;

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
            export_video_overlay,
            export_video_overlay_segments,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
