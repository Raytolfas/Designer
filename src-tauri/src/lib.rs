use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult};

const APP_NAME: &str = "Raytolfas Designer";
const PROJECT_EXTENSION: &str = "rdesign";
const STYLE_EXTENSION: &str = "rdtxt";
const MAX_RECENT_PROJECTS: usize = 12;
const MAX_IMAGE_SIZE_BYTES: u64 = 20 * 1024 * 1024;

static CACHED_SYSTEM_FONTS: OnceLock<Vec<String>> = OnceLock::new();

#[derive(Default)]
struct ProjectCloseState {
    dirty: bool,
    has_content: bool,
}

struct AppState {
    allow_window_close: Mutex<bool>,
    project_close_state: Mutex<ProjectCloseState>,
    pending_open_path: Mutex<Option<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            allow_window_close: Mutex::new(false),
            project_close_state: Mutex::new(ProjectCloseState::default()),
            pending_open_path: Mutex::new(None),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct RecentProject {
    path: String,
    name: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct AppLink {
    label: String,
    url: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: String,
    version: String,
    links: Vec<AppLink>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapData {
    settings: Value,
    app_info: AppInfo,
    system_fonts: Vec<String>,
    recent_projects: Vec<RecentProject>,
    initial_project_path: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveResult {
    saved: bool,
    canceled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recent_projects: Option<Vec<RecentProject>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenProjectResult {
    content: String,
    file_path: String,
    project_name: String,
    recent_projects: Vec<RecentProject>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenFileResult {
    base64: String,
    mime: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenStyleResult {
    content: String,
    file_path: String,
}

fn default_settings() -> Value {
    json!({
        "defaultColor": "#A250FF",
        "showGrid": false,
        "gridSize": 24,
        "snapEnabled": true,
        "snapTolerance": 8,
        "brushSize": 4,
        "brushType": "standard",
        "brushSeed": 24091,
        "brushOpacity": 100,
        "brushSmoothing": 50,
        "recentFonts": [],
        "recentProjects": [],
        "sidebarWidth": 320,
        "layerPanelHeight": 320,
        "fontMenuHeight": 360,
        "stylePresets": [],
        "language": "en"
    })
}

fn default_links() -> Vec<AppLink> {
    vec![
        AppLink {
            label: "Website".to_string(),
            url: "https://designer.raytolfas.com".to_string(),
        },
        AppLink {
            label: "Raytolfas".to_string(),
            url: "https://raytolfas.com".to_string(),
        },
        AppLink {
            label: "GitHub".to_string(),
            url: "https://github.com/Raytolfas/Designer".to_string(),
        },
    ]
}

fn get_settings_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    if let Some(docs) = dirs::document_dir() {
        return docs.join("Raytolfas").join(APP_NAME);
    }
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(APP_NAME)
}

fn get_settings_path<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    get_settings_dir(app).join("settings.json")
}

fn ensure_storage<R: Runtime>(app: &AppHandle<R>) {
    let dir = get_settings_dir(app);
    let _ = fs::create_dir_all(dir);
}

fn merge_json_objects(base: Value, overlay: Value) -> Value {
    match (base, overlay) {
        (Value::Object(mut base_map), Value::Object(overlay_map)) => {
            for (k, v) in overlay_map {
                base_map.insert(k, v);
            }
            Value::Object(base_map)
        }
        (base_val, _) => base_val,
    }
}

fn read_settings<R: Runtime>(app: &AppHandle<R>) -> Value {
    ensure_storage(app);
    let path = get_settings_path(app);
    let defaults = default_settings();

    if !path.exists() {
        if let Ok(serialized) = serde_json::to_string_pretty(&defaults) {
            let _ = fs::write(&path, serialized);
        }
        return defaults;
    }

    match fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(parsed) => merge_json_objects(defaults, parsed),
            Err(_) => {
                if let Ok(serialized) = serde_json::to_string_pretty(&defaults) {
                    let _ = fs::write(&path, serialized);
                }
                defaults
            }
        },
        Err(_) => defaults,
    }
}

fn write_settings<R: Runtime>(app: &AppHandle<R>, settings: &Value) {
    ensure_storage(app);
    let path = get_settings_path(app);
    if let Ok(serialized) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, serialized);
    }
}

fn get_project_name_from_path(file_path: &str) -> String {
    Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("project")
        .to_string()
}

fn normalize_project_file_path(file_path: &str) -> String {
    let trimmed = file_path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let suffix = format!(".{PROJECT_EXTENSION}");
    if trimmed.to_lowercase().ends_with(&suffix) {
        trimmed.to_string()
    } else {
        format!("{trimmed}{suffix}")
    }
}

fn get_recent_projects_from_settings(settings: &Value) -> Vec<RecentProject> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();

    if let Some(arr) = settings.get("recentProjects").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(path_str) = item.as_str() {
                let trimmed = path_str.trim();
                if trimmed.is_empty() || !seen.insert(trimmed.to_string()) {
                    continue;
                }
                if Path::new(trimmed).exists() {
                    result.push(RecentProject {
                        path: trimmed.to_string(),
                        name: get_project_name_from_path(trimmed),
                    });
                    if result.len() >= MAX_RECENT_PROJECTS {
                        break;
                    }
                }
            }
        }
    }

    result
}

fn remember_recent_project<R: Runtime>(app: &AppHandle<R>, file_path: &str) -> Vec<RecentProject> {
    let normalized = normalize_project_file_path(file_path);
    if normalized.is_empty() {
        let current = read_settings(app);
        return get_recent_projects_from_settings(&current);
    }

    let mut current = read_settings(app);
    let mut next_list = vec![Value::String(normalized.clone())];

    if let Some(existing) = current.get("recentProjects").and_then(|v| v.as_array()) {
        for item in existing {
            if let Some(s) = item.as_str() {
                if s != normalized {
                    next_list.push(Value::String(s.to_string()));
                }
            }
            if next_list.len() >= MAX_RECENT_PROJECTS {
                break;
            }
        }
    }

    if let Some(obj) = current.as_object_mut() {
        obj.insert("recentProjects".to_string(), Value::Array(next_list));
    }

    write_settings(app, &current);
    get_recent_projects_from_settings(&current)
}

fn get_system_fonts() -> Vec<String> {
    CACHED_SYSTEM_FONTS
        .get_or_init(|| {
            let mut set: HashSet<String> = [
                "Arial",
                "Calibri",
                "Courier New",
                "Georgia",
                "Inter",
                "Roboto",
                "Segoe UI",
                "Tahoma",
                "Times New Roman",
                "Verdana",
            ]
            .into_iter()
            .map(String::from)
            .collect();

            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            for face in db.faces() {
                for (family, _) in &face.families {
                    let trimmed = family.trim();
                    if !trimmed.is_empty() && trimmed.chars().any(|c| c.is_alphabetic()) {
                        set.insert(trimmed.to_string());
                    }
                }
            }

            let mut fonts: Vec<String> = set.into_iter().collect();
            fonts.sort_by_key(|a| a.to_lowercase());
            fonts
        })
        .clone()
}

fn extract_project_path_from_args<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let suffix = format!(".{PROJECT_EXTENSION}");
    for arg in args {
        let s = arg.as_ref();
        if !s.starts_with("--") && s.to_lowercase().ends_with(&suffix) && Path::new(s).exists() {
            return Some(s.to_string());
        }
    }
    None
}

#[cfg(all(windows, not(debug_assertions)))]
fn register_windows_file_association() {
    use winreg::enums::*;
    use winreg::RegKey;

    let exe = match std::env::var("PORTABLE_EXECUTABLE_FILE") {
        Ok(p) if !p.is_empty() => p,
        _ => match std::env::current_exe() {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(_) => return,
        },
    };

    let prog_id = "Raytolfas.Designer.Project";
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = match hkcu.open_subkey_with_flags("Software\\Classes", KEY_WRITE) {
        Ok(k) => k,
        Err(_) => return,
    };

    if let Ok((ext_key, _)) = classes.create_subkey(format!(".{PROJECT_EXTENSION}")) {
        let _ = ext_key.set_value("", &prog_id);
    }
    if let Ok((prog_key, _)) = classes.create_subkey(prog_id) {
        let _ = prog_key.set_value("", &"Raytolfas Design File");
        if let Ok((icon_key, _)) = prog_key.create_subkey("DefaultIcon") {
            let _ = icon_key.set_value("", &format!("\"{exe}\",0"));
        }
        if let Ok((cmd_key, _)) = prog_key.create_subkey("shell\\open\\command") {
            let _ = cmd_key.set_value("", &format!("\"{exe}\" \"%1\""));
        }
    }
}

#[cfg(not(all(windows, not(debug_assertions))))]
fn register_windows_file_association() {}

#[tauri::command]
fn get_bootstrap_data<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> BootstrapData {
    let initial_project_path = state
        .pending_open_path
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());

    let settings = read_settings(&app);
    let recent_projects = get_recent_projects_from_settings(&settings);
    let version = app.package_info().version.to_string();

    BootstrapData {
        settings,
        app_info: AppInfo {
            name: APP_NAME.to_string(),
            version,
            links: default_links(),
        },
        system_fonts: get_system_fonts(),
        recent_projects,
        initial_project_path,
    }
}

#[tauri::command]
fn save_settings<R: Runtime>(app: AppHandle<R>, next_settings: Value) -> Value {
    let current = read_settings(&app);
    let existing_recent = current
        .get("recentProjects")
        .cloned()
        .unwrap_or_else(|| Value::Array(vec![]));

    let mut safe_next = match next_settings {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    safe_next.remove("recentProjects");

    let mut merged = merge_json_objects(current, Value::Object(safe_next));
    if let Some(obj) = merged.as_object_mut() {
        obj.insert("recentProjects".to_string(), existing_recent);
    }

    write_settings(&app, &merged);
    merged
}

#[tauri::command]
async fn save_image<R: Runtime>(
    app: AppHandle<R>,
    format: Option<String>,
    bytes: Option<Vec<u8>>,
    base64_data: Option<String>,
) -> Result<SaveResult, String> {
    let fmt = format.unwrap_or_else(|| "png".to_string()).to_lowercase();
    let (label, ext, exts): (&str, &str, Vec<&str>) = match fmt.as_str() {
        "jpeg" | "jpg" => ("JPEG", "jpg", vec!["jpg", "jpeg"]),
        "svg" => ("SVG", "svg", vec!["svg"]),
        "pdf" => ("PDF", "pdf", vec!["pdf"]),
        _ => ("PNG", "png", vec!["png"]),
    };

    let buffer = if let Some(b) = bytes {
        b
    } else if let Some(b64) = base64_data {
        let stripped = b64
            .split_once(",")
            .map(|(_, data)| data)
            .unwrap_or(&b64);
        BASE64.decode(stripped).map_err(|e| e.to_string())?
    } else {
        return Ok(SaveResult {
            saved: false,
            canceled: false,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: Some("Missing image data.".to_string()),
        });
    };

    if buffer.is_empty() {
        return Ok(SaveResult {
            saved: false,
            canceled: false,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: Some("Missing image data.".to_string()),
        });
    }

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let default_name = format!("design-{ts}.{ext}");
    let label_owned = label.to_string();
    let exts_owned: Vec<String> = exts.into_iter().map(String::from).collect();

    let app_clone = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        let ext_refs: Vec<&str> = exts_owned.iter().map(String::as_str).collect();
        app_clone
            .dialog()
            .file()
            .set_title("Export Image")
            .set_file_name(&default_name)
            .add_filter(&label_owned, &ext_refs)
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_path) = chosen.and_then(|fp| fp.into_path().ok()) else {
        return Ok(SaveResult {
            saved: false,
            canceled: true,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: None,
        });
    };

    fs::write(&file_path, &buffer).map_err(|e| e.to_string())?;
    Ok(SaveResult {
        saved: true,
        canceled: false,
        file_path: Some(file_path.to_string_lossy().to_string()),
        project_name: None,
        recent_projects: None,
        error: None,
    })
}

#[tauri::command]
async fn save_project<R: Runtime>(
    app: AppHandle<R>,
    json_string: String,
    file_path: Option<String>,
) -> Result<SaveResult, String> {
    if json_string.is_empty() {
        return Ok(SaveResult {
            saved: false,
            canceled: true,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: None,
        });
    }

    let target_path = if let Some(p) = file_path.filter(|s| !s.trim().is_empty()) {
        normalize_project_file_path(&p)
    } else {
        let app_clone = app.clone();
        let chosen = tauri::async_runtime::spawn_blocking(move || {
            app_clone
                .dialog()
                .file()
                .set_title("Save Project")
                .set_file_name(&format!("project.{PROJECT_EXTENSION}"))
                .add_filter("Raytolfas Design", &[PROJECT_EXTENSION])
                .blocking_save_file()
        })
        .await
        .map_err(|e| e.to_string())?;

        match chosen.and_then(|fp| fp.into_path().ok()) {
            Some(path) => normalize_project_file_path(&path.to_string_lossy()),
            None => {
                return Ok(SaveResult {
                    saved: false,
                    canceled: true,
                    file_path: None,
                    project_name: None,
                    recent_projects: None,
                    error: None,
                })
            }
        }
    };

    if let Err(err) = fs::write(&target_path, json_string.as_bytes()) {
        return Ok(SaveResult {
            saved: false,
            canceled: true,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: Some(err.to_string()),
        });
    }

    let project_name = get_project_name_from_path(&target_path);
    let recent_projects = remember_recent_project(&app, &target_path);

    Ok(SaveResult {
        saved: true,
        canceled: false,
        file_path: Some(target_path),
        project_name: Some(project_name),
        recent_projects: Some(recent_projects),
        error: None,
    })
}

#[tauri::command]
async fn open_project<R: Runtime>(
    app: AppHandle<R>,
    requested_path: Option<String>,
) -> Result<Option<OpenProjectResult>, String> {
    let target_path = if let Some(p) = requested_path.filter(|s| !s.trim().is_empty()) {
        p
    } else {
        let app_clone = app.clone();
        let chosen = tauri::async_runtime::spawn_blocking(move || {
            app_clone
                .dialog()
                .file()
                .set_title("Open Project")
                .add_filter("Raytolfas Design", &[PROJECT_EXTENSION])
                .blocking_pick_file()
        })
        .await
        .map_err(|e| e.to_string())?;

        match chosen.and_then(|fp| fp.into_path().ok()) {
            Some(path) => path.to_string_lossy().to_string(),
            None => return Ok(None),
        }
    };

    if !Path::new(&target_path).exists() {
        return Ok(None);
    }

    let content = match fs::read_to_string(&target_path) {
        Ok(c) => c,
        Err(_) => return Ok(None),
    };

    let project_name = get_project_name_from_path(&target_path);
    let recent_projects = remember_recent_project(&app, &target_path);

    Ok(Some(OpenProjectResult {
        content,
        file_path: target_path,
        project_name,
        recent_projects,
    }))
}

#[tauri::command]
async fn open_file<R: Runtime>(app: AppHandle<R>) -> Result<Option<OpenFileResult>, String> {
    let app_clone = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title("Open Image")
            .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_path) = chosen.and_then(|fp| fp.into_path().ok()) else {
        return Ok(None);
    };

    let meta = fs::metadata(&file_path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_IMAGE_SIZE_BYTES {
        let mb = meta.len() as f64 / (1024.0 * 1024.0);
        let app_warn = app.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            app_warn
                .dialog()
                .message(format!(
                    "Maximum image size is 20 MB. Selected file: {mb:.1} MB."
                ))
                .title(APP_NAME)
                .kind(MessageDialogKind::Warning)
                .blocking_show();
        })
        .await;
        return Ok(None);
    }

    let bytes = fs::read(&file_path).map_err(|e| e.to_string())?;
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase();
    let mime_sub = match ext.as_str() {
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        _ => "png",
    };

    Ok(Some(OpenFileResult {
        base64: BASE64.encode(bytes),
        mime: format!("image/{mime_sub}"),
    }))
}

#[tauri::command]
async fn save_style_file<R: Runtime>(
    app: AppHandle<R>,
    json_string: String,
    name: Option<String>,
) -> Result<SaveResult, String> {
    if json_string.is_empty() {
        return Ok(SaveResult {
            saved: false,
            canceled: true,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: None,
        });
    }

    let style_name = name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "style".to_string());
    let default_name = format!("{style_name}.{STYLE_EXTENSION}");
    let app_clone = app.clone();

    let chosen = tauri::async_runtime::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title("Save Style")
            .set_file_name(&default_name)
            .add_filter("Raytolfas Text Style", &[STYLE_EXTENSION])
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_path) = chosen.and_then(|fp| fp.into_path().ok()) else {
        return Ok(SaveResult {
            saved: false,
            canceled: true,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: None,
        });
    };

    if let Err(err) = fs::write(&file_path, json_string.as_bytes()) {
        return Ok(SaveResult {
            saved: false,
            canceled: true,
            file_path: None,
            project_name: None,
            recent_projects: None,
            error: Some(err.to_string()),
        });
    }

    Ok(SaveResult {
        saved: true,
        canceled: false,
        file_path: Some(file_path.to_string_lossy().to_string()),
        project_name: None,
        recent_projects: None,
        error: None,
    })
}

#[tauri::command]
async fn open_style_file<R: Runtime>(app: AppHandle<R>) -> Result<Option<OpenStyleResult>, String> {
    let app_clone = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title("Open Style")
            .add_filter("Raytolfas Text Style", &[STYLE_EXTENSION])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_path) = chosen.and_then(|fp| fp.into_path().ok()) else {
        return Ok(None);
    };

    let content = match fs::read_to_string(&file_path) {
        Ok(c) => c,
        Err(_) => return Ok(None),
    };

    Ok(Some(OpenStyleResult {
        content,
        file_path: file_path.to_string_lossy().to_string(),
    }))
}

#[tauri::command]
fn project_state_changed(state: State<'_, AppState>, dirty: bool, has_content: bool) {
    if let Ok(mut close_state) = state.project_close_state.lock() {
        close_state.dirty = dirty;
        close_state.has_content = has_content;
    }
}

#[tauri::command]
fn confirm_app_close<R: Runtime>(window: tauri::WebviewWindow<R>, state: State<'_, AppState>) {
    if let Ok(mut allow) = state.allow_window_close.lock() {
        *allow = true;
    }
    let _ = window.close();
}

#[tauri::command]
fn cancel_app_close(state: State<'_, AppState>) {
    if let Ok(mut allow) = state.allow_window_close.lock() {
        *allow = false;
    }
}

pub fn run() {
    let initial_path = extract_project_path_from_args(std::env::args().skip(1));
    let app_state = AppState::default();
    if let Some(p) = initial_path {
        if let Ok(mut guard) = app_state.pending_open_path.lock() {
            *guard = Some(p);
        }
    }

    let app = tauri::Builder::default()
        .manage(app_state)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.set_focus();
                if let Some(file_path) = extract_project_path_from_args(argv.iter().skip(1)) {
                    let _ = win.emit("open-file-path", file_path);
                }
            }
        }))
        .setup(|app| {
            ensure_storage(app.handle());
            register_windows_file_association();
            let _ = read_settings(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let allow = state.allow_window_close.lock().map(|g| *g).unwrap_or(false);
                if allow {
                    return;
                }

                let should_prompt = state
                    .project_close_state
                    .lock()
                    .map(|g| g.dirty && g.has_content)
                    .unwrap_or(false);

                if !should_prompt {
                    return;
                }

                api.prevent_close();

                let win = window.clone();
                std::thread::spawn(move || {
                    let result = win
                        .app_handle()
                        .dialog()
                        .message("Save project before closing? Unsaved changes will be lost.")
                        .title(APP_NAME)
                        .kind(MessageDialogKind::Warning)
                        .buttons(MessageDialogButtons::YesNoCancelCustom(
                            "Save".to_string(),
                            "Don't Save".to_string(),
                            "Cancel".to_string(),
                        ))
                        .blocking_show_with_result();

                    match result {
                        MessageDialogResult::Custom(ref label) if label == "Save" => {
                            let _ = win.emit("app-close-requested", ());
                        }
                        MessageDialogResult::Yes => {
                            let _ = win.emit("app-close-requested", ());
                        }
                        MessageDialogResult::Custom(ref label) if label == "Don't Save" => {
                            if let Ok(mut allow_guard) =
                                win.state::<AppState>().allow_window_close.lock()
                            {
                                *allow_guard = true;
                            }
                            let _ = win.close();
                        }
                        MessageDialogResult::No => {
                            if let Ok(mut allow_guard) =
                                win.state::<AppState>().allow_window_close.lock()
                            {
                                *allow_guard = true;
                            }
                            let _ = win.close();
                        }
                        _ => {}
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_data,
            save_settings,
            save_image,
            save_project,
            open_project,
            open_file,
            save_style_file,
            open_style_file,
            project_state_changed,
            confirm_app_close,
            cancel_app_close,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { ref urls } = event {
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    let path_str = path.to_string_lossy().to_string();
                    if path_str
                        .to_lowercase()
                        .ends_with(&format!(".{PROJECT_EXTENSION}"))
                    {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.emit("open-file-path", path_str);
                        } else if let Ok(mut guard) =
                            app_handle.state::<AppState>().pending_open_path.lock()
                        {
                            *guard = Some(path_str);
                        }
                        break;
                    }
                }
            }
        }
        let _ = (app_handle, event);
    });
}
