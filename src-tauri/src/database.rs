use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::path::{Path, PathBuf};
use chrono::Utc;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TagEvent {
    pub id: String,
    pub project_id: String,
    pub code: String,
    pub label: String,
    pub color: String,
    pub mode: String,
    pub start_time: f64,
    pub end_time: f64,
    pub created_at: String,
    #[serde(default)]
    pub detalle_values: Option<String>,
    #[serde(default)]
    pub flagged: Option<bool>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub start_action: Option<String>,
    #[serde(default)]
    pub end_action: Option<String>,
    #[serde(default)]
    pub start_detalles: Option<String>,
    #[serde(default)]
    pub end_detalles: Option<String>,
    #[serde(default)]
    pub fav_order: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TagButton {
    pub id: String,
    pub botonera_id: String,
    pub code: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub accion: Option<String>,
    pub color: String,
    pub mode: String,
    pub pre_seconds: f64,
    pub post_seconds: f64,
    pub atajo: String,
    pub links: String,
    #[serde(default)]
    pub detalles: String,
    #[serde(default)]
    pub detalle_mode: String,
    #[serde(default)]
    pub detalle_order: Option<String>,
    #[serde(default)]
    pub detalle_zone_names: String,
    #[serde(default)]
    pub detalle_atajos: String,
    #[serde(default = "one_f64")]
    pub width: f64,
    #[serde(default = "one_f64")]
    pub height: f64,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub sort_order: Option<i64>,
}

fn one_f64() -> f64 { 1.0 }

fn is_valid_json_array(s: &str) -> bool {
    serde_json::from_str::<Vec<serde_json::Value>>(s).is_ok()
}

fn apply_pragmas(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA busy_timeout=5000;
         PRAGMA synchronous=FULL;
         PRAGMA foreign_keys=ON;",
    )?;
    Ok(())
}

fn integrity_ok(conn: &Connection) -> bool {
    conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
        .map(|res| res.trim().to_lowercase() == "ok")
        .unwrap_or(false)
}

fn copy_db(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::copy(src, dst).map(|_| ())
}

fn restore_from_backup(db_path: &Path, backup_path: &Path) -> bool {
    if !backup_path.exists() { return false }
    copy_db(backup_path, db_path).is_ok()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LicenseRecord {
    pub id: String,
    pub license_key: String,
    pub license_type: String,
    pub expires_at: Option<String>,
    pub activated_at: String,
    pub is_active: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DetalleDef {
    pub id: String,
    pub botonera_id: String,
    pub name: String,
    pub options: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Botonera {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub video_path: String,
    pub created_at: String,
    pub season: Option<String>,
    pub comments: Option<String>,
    pub botonera_id: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default)]
    pub home_team: Option<String>,
    #[serde(default)]
    pub away_team: Option<String>,
    #[serde(default)]
    pub match_date: Option<String>,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub competition: Option<String>,
    #[serde(default)]
    pub matchday: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub created_at: String,
    #[serde(default)]
    pub parent_id: Option<String>,
}

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn new(app_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
        let db_path = app_dir.join("scua.db");
        let backup_path = app_dir.join("scua.backup.db");

        let mut conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
        apply_pragmas(&conn).map_err(|e| e.to_string())?;

        if !integrity_ok(&conn) {
            drop(conn);
            if restore_from_backup(&db_path, &backup_path) {
                conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
                apply_pragmas(&conn).map_err(|e| e.to_string())?;
            } else {
                return Err(format!(
                    "La base de datos está corrupta y no se pudo restaurar desde el respaldo ({}).",
                    db_path.display()
                ));
            }
        }

        let db = Database { conn: Mutex::new(conn) };
        db.initialize().map_err(|e| e.to_string())?;

        // Refresh the backup copy after a successful startup + migration
        {
            let conn = db.conn.lock().unwrap();
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            let _ = copy_db(&db_path, &backup_path);
        }

        Ok(db)
    }

    fn initialize(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch("
            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                video_path TEXT NOT NULL,
                created_at TEXT NOT NULL,
                season TEXT,
                comments TEXT,
                botonera_id TEXT,
                home_team TEXT,
                away_team TEXT,
                match_date TEXT,
                result TEXT,
                competition TEXT,
                matchday TEXT
            );
            CREATE TABLE IF NOT EXISTS tag_buttons (
                id TEXT PRIMARY KEY,
                code TEXT NOT NULL,
                label TEXT NOT NULL DEFAULT '',
                accion TEXT DEFAULT '',
                color TEXT NOT NULL DEFAULT '#3b82f6',
                mode TEXT NOT NULL DEFAULT 'auto',
                pre_seconds REAL NOT NULL DEFAULT 3.0,
                post_seconds REAL NOT NULL DEFAULT 1.0,
                atajo TEXT NOT NULL DEFAULT '',
                links TEXT NOT NULL DEFAULT '[]',
                botonera_id TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS tag_events (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                code TEXT NOT NULL,
                label TEXT NOT NULL,
                color TEXT NOT NULL DEFAULT '#3b82f6',
                mode TEXT NOT NULL DEFAULT 'auto',
                start_time REAL NOT NULL,
                end_time REAL NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id)
            );
            CREATE TABLE IF NOT EXISTS drawings (
                project_id TEXT PRIMARY KEY,
                strokes_json TEXT NOT NULL DEFAULT '[]',
                FOREIGN KEY (project_id) REFERENCES projects(id)
            );
            CREATE TABLE IF NOT EXISTS botoneras (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS detalle_defs (
                id TEXT PRIMARY KEY,
                botonera_id TEXT NOT NULL,
                name TEXT NOT NULL,
                options TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS licenses (
                id TEXT PRIMARY KEY,
                license_key TEXT NOT NULL UNIQUE,
                license_type TEXT NOT NULL,
                expires_at TEXT,
                activated_at TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE IF NOT EXISTS app_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS folders (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL,
                parent_id TEXT
            );
        ")?;
        // Migrate legacy column names (subtag→detalle, hotkey→atajo) in existing DBs
        Self::rename_column(&conn, "tag_buttons", "hotkey", "atajo")?;
        Self::rename_column(&conn, "tag_buttons", "subtags", "detalles")?;
        Self::rename_column(&conn, "tag_buttons", "subtag_mode", "detalle_mode")?;
        Self::rename_column(&conn, "tag_buttons", "subtag_order", "detalle_order")?;
        Self::rename_column(&conn, "tag_buttons", "subtag_zone_names", "detalle_zone_names")?;
        Self::rename_column(&conn, "tag_buttons", "subtag_hotkeys", "detalle_atajos")?;
        Self::rename_column(&conn, "tag_events", "subtag_values", "detalle_values")?;
        Self::rename_column(&conn, "tag_events", "start_subtags", "start_detalles")?;
        Self::rename_column(&conn, "tag_events", "end_subtags", "end_detalles")?;
        Self::rename_table(&conn, "subtag_defs", "detalle_defs")?;
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN mode TEXT NOT NULL DEFAULT 'auto'", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN mode TEXT NOT NULL DEFAULT 'auto'", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN links TEXT NOT NULL DEFAULT '[]'", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN botonera_id TEXT NOT NULL DEFAULT ''", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN label TEXT NOT NULL DEFAULT ''", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN width REAL NOT NULL DEFAULT 1.0", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN height REAL NOT NULL DEFAULT 1.0", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN x REAL NOT NULL DEFAULT 0.0", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN y REAL NOT NULL DEFAULT 0.0", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN detalles TEXT NOT NULL DEFAULT '[]'", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN detalle_mode TEXT NOT NULL DEFAULT 'none'", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN detalle_order TEXT", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN detalle_zone_names TEXT NOT NULL DEFAULT '{}'", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN sort_order INTEGER", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN divider INTEGER", []).ok();
        conn.execute("ALTER TABLE tag_buttons ADD COLUMN accion TEXT", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN detalle_values TEXT", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN flagged INTEGER", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN comment TEXT", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN start_action TEXT", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN start_detalles TEXT", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN end_action TEXT", []).ok();
        conn.execute("ALTER TABLE tag_events ADD COLUMN end_detalles TEXT", []).ok();

        // Recreate tag_buttons without UNIQUE constraint on code if it exists
        let has_unique: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE sql LIKE '%UNIQUE%' AND name = 'tag_buttons'",
            [], |row| row.get(0)
        ).unwrap_or(0);
        if has_unique > 0 {
            conn.execute_batch("
                CREATE TABLE tag_buttons_v2 (
                    id TEXT PRIMARY KEY,
                    code TEXT NOT NULL,
                    label TEXT NOT NULL DEFAULT '',
                    accion TEXT DEFAULT '',
                    color TEXT NOT NULL DEFAULT '#3b82f6',
                    mode TEXT NOT NULL DEFAULT 'auto',
                    pre_seconds REAL NOT NULL DEFAULT 3.0,
                    post_seconds REAL NOT NULL DEFAULT 1.0,
                    atajo TEXT NOT NULL DEFAULT '',
                    links TEXT NOT NULL DEFAULT '[]',
                    botonera_id TEXT NOT NULL DEFAULT '',
                    detalles TEXT NOT NULL DEFAULT '[]',
                    width REAL NOT NULL DEFAULT 1.0,
                    height REAL NOT NULL DEFAULT 1.0,
                    x REAL NOT NULL DEFAULT 0.0,
                    y REAL NOT NULL DEFAULT 0.0,
                    sort_order INTEGER,
                    divider INTEGER,
                    detalle_mode TEXT NOT NULL DEFAULT 'none',
                    detalle_order TEXT,
                    detalle_zone_names TEXT NOT NULL DEFAULT '{}'
                );
                INSERT INTO tag_buttons_v2 SELECT id, code, COALESCE(label, ''), NULLIF(accion, ''), color, COALESCE(mode, 'auto'), pre_seconds, post_seconds, atajo, COALESCE(links, '[]'), COALESCE(botonera_id, ''), COALESCE(detalles, '[]'), COALESCE(width, 1.0), COALESCE(height, 1.0), COALESCE(x, 0.0), COALESCE(y, 0.0), NULL, NULL, COALESCE(detalle_mode, 'none'), detalle_order, COALESCE(detalle_zone_names, '{}') FROM tag_buttons;
                DROP TABLE tag_buttons;
                ALTER TABLE tag_buttons_v2 RENAME TO tag_buttons;
            ")?;
        }

        let _ = conn.execute("ALTER TABLE projects ADD COLUMN season TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN comments TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN botonera_id TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN source_type TEXT NOT NULL DEFAULT 'file'", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN home_team TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN away_team TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN match_date TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN result TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN competition TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN matchday TEXT", []);
        let _ = conn.execute("ALTER TABLE projects ADD COLUMN folder_id TEXT", []);
        let _ = conn.execute("ALTER TABLE tag_events ADD COLUMN fav_order INTEGER", []);

        conn.execute("ALTER TABLE tag_buttons ADD COLUMN detalle_atajos TEXT NOT NULL DEFAULT '{}'", []).ok();

        let default_id = "bot-default";
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM botoneras", [], |row| row.get(0))?;
        if count == 0 {
            conn.execute(
                "INSERT OR IGNORE INTO botoneras (id, name, created_at) VALUES (?1, ?2, ?3)",
                params![default_id, "Por defecto", Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string()],
            )?;
            conn.execute("UPDATE tag_buttons SET botonera_id = ?1 WHERE botonera_id = '' OR botonera_id IS NULL", params![default_id])?;
        }

        // Prune orphaned detalle references (IDs that no longer exist in detalle_defs)
        Self::prune_orphan_detalles(&conn)?;

        // Normalize legacy JSON array fields: empty or invalid values become '[]'
        {
            let mut stmt = conn.prepare("SELECT id, links, detalles, detalle_mode, detalle_zone_names FROM tag_buttons")?;
            let rows: Vec<(String, String, String, Option<String>, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?
                .collect::<Result<_, _>>()?;
            drop(stmt);
            for (id, links, detalles, detalle_mode, detalle_zone_names) in rows {
                let new_links = if is_valid_json_array(&links) { links.clone() } else { "[]".to_string() };
                let new_detalles = if is_valid_json_array(&detalles) { detalles.clone() } else { "[]".to_string() };
                let mode = detalle_mode.unwrap_or_default();
                let new_mode = if mode == "zones" || mode == "none" { mode.clone() } else { "none".to_string() };
                let new_zone_names = if serde_json::from_str::<serde_json::Value>(&detalle_zone_names).map(|v| v.is_object()).unwrap_or(false) { detalle_zone_names.clone() } else { "{}".to_string() };
                if new_links != links || new_detalles != detalles || new_mode != mode || new_zone_names != detalle_zone_names {
                    conn.execute(
                        "UPDATE tag_buttons SET links = ?1, detalles = ?2, detalle_mode = ?3, detalle_zone_names = ?4 WHERE id = ?5",
                        params![new_links, new_detalles, new_mode, new_zone_names, id],
                    )?;
                }
            }
        }

        Ok(())
    }

    fn column_exists(conn: &Connection, table: &str, column: &str) -> bool {
        conn.prepare(&format!("PRAGMA table_info({})", table))
            .and_then(|mut stmt| {
                let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
                Ok(rows.filter_map(|r| r.ok()).any(|name| name == column))
            })
            .unwrap_or(false)
    }

    fn table_exists(conn: &Connection, table: &str) -> bool {
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0
    }

    fn rename_column(conn: &Connection, table: &str, from: &str, to: &str) -> Result<(), rusqlite::Error> {
        if Self::column_exists(conn, table, from) && !Self::column_exists(conn, table, to) {
            conn.execute_batch(&format!("ALTER TABLE {} RENAME COLUMN {} TO {}", table, from, to))?;
        }
        Ok(())
    }

    fn rename_table(conn: &Connection, from: &str, to: &str) -> Result<(), rusqlite::Error> {
        if Self::table_exists(conn, from) {
            if Self::table_exists(conn, to) {
                conn.execute_batch(&format!("DROP TABLE {}", to))?;
            }
            conn.execute_batch(&format!("ALTER TABLE {} RENAME TO {}", from, to))?;
        }
        Ok(())
    }

    fn prune_orphan_detalles(conn: &Connection) -> Result<(), rusqlite::Error> {
        // Collect all valid detalle definition IDs
        let mut def_stmt = conn.prepare("SELECT id FROM detalle_defs")?;
        let valid_ids: Vec<String> = def_stmt
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        drop(def_stmt);
        let valid: std::collections::HashSet<String> = valid_ids.into_iter().collect();

        let mut stmt = conn.prepare("SELECT id, detalles, detalle_mode FROM tag_buttons")?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<_, _>>()?;
        drop(stmt);

        for (id, detalles, detalle_mode) in rows {
            let parsed: Vec<String> = if is_valid_json_array(&detalles) {
                serde_json::from_str::<Vec<String>>(&detalles).unwrap_or_default()
            } else {
                Vec::new()
            };
            let kept: Vec<String> = parsed.into_iter().filter(|d| valid.contains(d)).collect();
            let kept_len = kept.len();
            let new_detalles = serde_json::to_string(&kept).unwrap_or_else(|_| "[]".to_string());
            let change_mode = kept_len == 0 && detalle_mode == "zones";
            let new_mode = if change_mode { "none".to_string() } else { detalle_mode.clone() };
            if new_detalles != detalles || new_mode != detalle_mode {
                conn.execute(
                    "UPDATE tag_buttons SET detalles = ?1, detalle_mode = ?2 WHERE id = ?3",
                    params![new_detalles, new_mode, id],
                )?;
            }
        }
        Ok(())
    }

    pub fn create_project(&self, project: &Project) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let source_type = project.source_type.clone().unwrap_or_else(|| "file".to_string());
        conn.execute(
            "INSERT INTO projects (id, name, video_path, created_at, season, comments, botonera_id, source_type, home_team, away_team, match_date, result, competition, matchday, folder_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![project.id, project.name, project.video_path, project.created_at, project.season, project.comments, project.botonera_id, source_type, project.home_team, project.away_team, project.match_date, project.result, project.competition, project.matchday, project.folder_id],
        )?;
        Ok(())
    }

    pub fn get_projects(&self) -> Result<Vec<Project>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, video_path, created_at, season, comments, botonera_id, source_type, home_team, away_team, match_date, result, competition, matchday, folder_id FROM projects ORDER BY created_at DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Project {
                id: row.get(0)?,
                name: row.get(1)?,
                video_path: row.get(2)?,
                created_at: row.get(3)?,
                season: row.get(4)?,
                comments: row.get(5)?,
                botonera_id: row.get(6)?,
                source_type: row.get(7)?,
                home_team: row.get(8)?,
                away_team: row.get(9)?,
                match_date: row.get(10)?,
                result: row.get(11)?,
                competition: row.get(12)?,
                matchday: row.get(13)?,
                folder_id: row.get(14)?,
            })
        })?;
        let mut projects = Vec::new();
        for row in rows {
            projects.push(row?);
        }
        Ok(projects)
    }

    pub fn get_project(&self, project_id: &str) -> Result<Option<Project>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, video_path, created_at, season, comments, botonera_id, source_type, home_team, away_team, match_date, result, competition, matchday, folder_id FROM projects WHERE id = ?1")?;
        let mut rows = stmt.query_map(params![project_id], |row| {
            Ok(Project {
                id: row.get(0)?,
                name: row.get(1)?,
                video_path: row.get(2)?,
                created_at: row.get(3)?,
                season: row.get(4)?,
                comments: row.get(5)?,
                botonera_id: row.get(6)?,
                source_type: row.get(7)?,
                home_team: row.get(8)?,
                away_team: row.get(9)?,
                match_date: row.get(10)?,
                result: row.get(11)?,
                competition: row.get(12)?,
                matchday: row.get(13)?,
                folder_id: row.get(14)?,
            })
        })?;
        match rows.next() {
            Some(Ok(p)) => Ok(Some(p)),
            _ => Ok(None),
        }
    }

    pub fn set_project_recording_result(&self, project_id: &str, video_path: &str, source_type: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE projects SET video_path = ?1, source_type = ?2 WHERE id = ?3",
            params![video_path, source_type, project_id],
        )?;
        Ok(())
    }

    pub fn add_event(&self, event: &TagEvent) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO tag_events (id, project_id, code, label, color, mode, start_time, end_time, created_at, detalle_values, flagged, comment, start_action, start_detalles, end_action, end_detalles, fav_order) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![event.id, event.project_id, event.code, event.label, event.color, event.mode, event.start_time, event.end_time, event.created_at, event.detalle_values, event.flagged, event.comment, event.start_action, event.start_detalles, event.end_action, event.end_detalles, event.fav_order],
        )?;
        Ok(())
    }

    pub fn get_events(&self, project_id: &str) -> Result<Vec<TagEvent>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, project_id, code, label, color, mode, start_time, end_time, created_at, detalle_values, flagged, comment, start_action, start_detalles, end_action, end_detalles, fav_order FROM tag_events WHERE project_id = ?1 ORDER BY start_time ASC"
        )?;
        let rows = stmt.query_map(params![project_id], |row| {
            Ok(TagEvent {
                id: row.get(0)?,
                project_id: row.get(1)?,
                code: row.get(2)?,
                label: row.get(3)?,
                color: row.get(4)?,
                mode: row.get(5)?,
                start_time: row.get(6)?,
                end_time: row.get(7)?,
                created_at: row.get(8)?,
                detalle_values: row.get(9)?,
                flagged: row.get(10)?,
                comment: row.get(11)?,
                start_action: row.get(12)?,
                start_detalles: row.get(13)?,
                end_action: row.get(14)?,
                end_detalles: row.get(15)?,
                fav_order: row.get(16)?,
            })
        })?;
        let mut events = Vec::new();
        for row in rows {
            events.push(row?);
        }
        Ok(events)
    }

    pub fn delete_event(&self, event_id: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM tag_events WHERE id = ?1", params![event_id])?;
        Ok(())
    }

    pub fn save_buttons(&self, botonera_id: &str, buttons: &[TagButton]) -> Result<(), rusqlite::Error> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM tag_buttons WHERE botonera_id = ?1", params![botonera_id])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO tag_buttons (id, botonera_id, code, label, accion, color, mode, pre_seconds, post_seconds, atajo, links, detalles, detalle_mode, detalle_order, detalle_zone_names, detalle_atajos, width, height, x, y, sort_order) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)"
            )?;
            for (i, btn) in buttons.iter().enumerate() {
                stmt.execute(params![btn.id, botonera_id, btn.code, btn.label, btn.accion, btn.color, btn.mode, btn.pre_seconds, btn.post_seconds, btn.atajo, btn.links, btn.detalles, btn.detalle_mode, btn.detalle_order, btn.detalle_zone_names, btn.detalle_atajos, btn.width, btn.height, btn.x, btn.y, i as i64])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_buttons(&self, botonera_id: &str) -> Result<Vec<TagButton>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, botonera_id, code, label, accion, color, mode, pre_seconds, post_seconds, atajo, links, detalles, detalle_mode, detalle_order, detalle_zone_names, detalle_atajos, width, height, x, y, sort_order FROM tag_buttons WHERE botonera_id = ?1 ORDER BY sort_order ASC")?;
        let rows = stmt.query_map(params![botonera_id], |row| {
            Ok(TagButton {
                id: row.get(0)?,
                botonera_id: row.get(1)?,
                code: row.get(2)?,
                label: row.get(3)?,
                accion: row.get(4)?,
                color: row.get(5)?,
                mode: row.get(6)?,
                pre_seconds: row.get(7)?,
                post_seconds: row.get(8)?,
                atajo: row.get(9)?,
                links: row.get(10)?,
                detalles: row.get(11)?,
                detalle_mode: row.get(12)?,
                detalle_order: row.get(13)?,
                detalle_zone_names: row.get(14)?,
                detalle_atajos: row.get(15)?,
                width: row.get(16)?,
                height: row.get(17)?,
                x: row.get(18)?,
                y: row.get(19)?,
                sort_order: row.get(20)?,
            })
        })?;
        let mut buttons = Vec::new();
        for row in rows {
            buttons.push(row?);
        }
        Ok(buttons)
    }

    pub fn create_botonera(&self, name: &str) -> Result<Botonera, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let id = format!("bot-{}", uuid::Uuid::new_v4());
        let now = Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        conn.execute(
            "INSERT INTO botoneras (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![id, name, now],
        )?;
        Ok(Botonera { id, name: name.to_string(), created_at: now })
    }

    pub fn get_botoneras(&self) -> Result<Vec<Botonera>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, created_at FROM botoneras ORDER BY created_at ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Botonera {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row?);
        }
        Ok(list)
    }

    pub fn delete_botonera(&self, botonera_id: &str) -> Result<(), rusqlite::Error> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM tag_buttons WHERE botonera_id = ?1", params![botonera_id])?;
        tx.execute("DELETE FROM detalle_defs WHERE botonera_id = ?1", params![botonera_id])?;
        tx.execute("DELETE FROM botoneras WHERE id = ?1", params![botonera_id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn save_detalle_defs(&self, botonera_id: &str, defs: &[DetalleDef]) -> Result<(), rusqlite::Error> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM detalle_defs WHERE botonera_id = ?1", params![botonera_id])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO detalle_defs (id, botonera_id, name, options) VALUES (?1, ?2, ?3, ?4)"
            )?;
            for d in defs {
                stmt.execute(params![d.id, botonera_id, d.name, d.options])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_detalle_defs(&self, botonera_id: &str) -> Result<Vec<DetalleDef>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, botonera_id, name, options FROM detalle_defs WHERE botonera_id = ?1 ORDER BY name ASC")?;
        let rows = stmt.query_map(params![botonera_id], |row| {
            Ok(DetalleDef {
                id: row.get(0)?,
                botonera_id: row.get(1)?,
                name: row.get(2)?,
                options: row.get(3)?,
            })
        })?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row?);
        }
        Ok(list)
    }

    pub fn rename_botonera(&self, botonera_id: &str, name: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute("UPDATE botoneras SET name = ?1 WHERE id = ?2", params![name, botonera_id])?;
        Ok(())
    }

    pub fn get_default_botonera_id(&self) -> Result<String, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let id: String = conn.query_row(
            "SELECT id FROM botoneras ORDER BY created_at ASC LIMIT 1",
            [],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn save_drawing(&self, project_id: &str, strokes_json: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO drawings (project_id, strokes_json) VALUES (?1, ?2)",
            params![project_id, strokes_json],
        )?;
        Ok(())
    }

    pub fn get_drawing(&self, project_id: &str) -> Result<Option<String>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT strokes_json FROM drawings WHERE project_id = ?1")?;
        let mut rows = stmt.query_map(params![project_id], |row| row.get::<_, String>(0))?;
        match rows.next() {
            Some(Ok(json)) => Ok(Some(json)),
            _ => Ok(None),
        }
    }

    pub fn delete_project(&self, project_id: &str) -> Result<(), rusqlite::Error> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM tag_events WHERE project_id = ?1", params![project_id])?;
        tx.execute("DELETE FROM drawings WHERE project_id = ?1", params![project_id])?;
        tx.execute("DELETE FROM projects WHERE id = ?1", params![project_id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn update_project(&self, project: &Project) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let source_type = project.source_type.clone().unwrap_or_else(|| "file".to_string());
        conn.execute(
            "UPDATE projects SET name = ?1, video_path = ?2, season = ?3, comments = ?4, botonera_id = ?5, source_type = ?6, home_team = ?7, away_team = ?8, match_date = ?9, result = ?10, competition = ?11, matchday = ?12, folder_id = ?13 WHERE id = ?14",
            params![project.name, project.video_path, project.season, project.comments, project.botonera_id, source_type, project.home_team, project.away_team, project.match_date, project.result, project.competition, project.matchday, project.folder_id, project.id],
        )?;
        Ok(())
    }

    pub fn create_folder(&self, name: &str, parent_id: Option<&str>) -> Result<Folder, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        if let Some(pid) = parent_id {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM folders WHERE id = ?1",
                params![pid],
                |row| row.get(0),
            )?;
            if count == 0 {
                return Err(rusqlite::Error::InvalidParameterName("parent_id".to_string()));
            }
        }
        let id = format!("fol-{}", uuid::Uuid::new_v4());
        let now = Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        conn.execute(
            "INSERT INTO folders (id, name, created_at, parent_id) VALUES (?1, ?2, ?3, ?4)",
            params![id, name, now, parent_id],
        )?;
        Ok(Folder { id, name: name.to_string(), created_at: now, parent_id: parent_id.map(|s| s.to_string()) })
    }

    pub fn get_folders(&self) -> Result<Vec<Folder>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, created_at, parent_id FROM folders ORDER BY name ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Folder {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
                parent_id: row.get(3)?,
            })
        })?;
        let mut folders = Vec::new();
        for row in rows {
            folders.push(row?);
        }
        Ok(folders)
    }

    pub fn rename_folder(&self, folder_id: &str, name: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE folders SET name = ?1 WHERE id = ?2",
            params![name, folder_id],
        )?;
        Ok(())
    }

    pub fn delete_folder(&self, folder_id: &str) -> Result<(), rusqlite::Error> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let mut all: Vec<(String, Option<String>)> = {
            let mut stmt = tx.prepare("SELECT id, parent_id FROM folders")?;
            let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            list
        };
        all.retain(|(id, _)| id != folder_id);

        let mut to_delete = vec![folder_id.to_string()];
        let mut changed = true;
        while changed {
            changed = false;
            for (id, parent) in &all {
                if to_delete.iter().any(|d| parent.as_deref() == Some(d.as_str())) {
                    if !to_delete.contains(id) {
                        to_delete.push(id.clone());
                        changed = true;
                    }
                }
            }
        }

        let placeholders = to_delete.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql_delete = format!("DELETE FROM folders WHERE id IN ({})", placeholders);
        let sql_release = format!("UPDATE projects SET folder_id = NULL WHERE folder_id IN ({})", placeholders);
        let params: Vec<&str> = to_delete.iter().map(|s| s.as_str()).collect();
        tx.execute(&sql_release, rusqlite::params_from_iter(params.iter().copied()))?;
        tx.execute(&sql_delete, rusqlite::params_from_iter(params.iter().copied()))?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_project_folder(&self, project_id: &str, folder_id: Option<&str>) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        if let Some(fid) = folder_id {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM folders WHERE id = ?1",
                params![fid],
                |row| row.get(0),
            )?;
            if count == 0 {
                return Err(rusqlite::Error::InvalidParameterName("folder_id".to_string()));
            }
        }
        conn.execute(
            "UPDATE projects SET folder_id = ?1 WHERE id = ?2",
            params![folder_id, project_id],
        )?;
        Ok(())
    }

    pub fn get_active_license(&self) -> Result<Option<LicenseRecord>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, license_key, license_type, expires_at, activated_at, is_active FROM licenses WHERE is_active = 1 ORDER BY activated_at DESC LIMIT 1"
        )?;
        let mut rows = stmt.query_map([], |row| {
            Ok(LicenseRecord {
                id: row.get(0)?,
                license_key: row.get(1)?,
                license_type: row.get(2)?,
                expires_at: row.get(3)?,
                activated_at: row.get(4)?,
                is_active: row.get::<_, i64>(5)? != 0,
            })
        })?;
        match rows.next() {
            Some(Ok(lic)) => Ok(Some(lic)),
            _ => Ok(None),
        }
    }

    pub fn license_key_exists(&self, key: &str) -> Result<bool, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM licenses WHERE license_key = ?1",
            params![key],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn insert_license(&self, record: &LicenseRecord) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO licenses (id, license_key, license_type, expires_at, activated_at, is_active) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![record.id, record.license_key, record.license_type, record.expires_at, record.activated_at, record.is_active as i64],
        )?;
        Ok(())
    }

    pub fn deactivate_all_licenses(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute("UPDATE licenses SET is_active = 0", [])?;
        Ok(())
    }

    pub fn set_app_meta(&self, key: &str, value: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO app_meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_app_meta(&self, key: &str) -> Result<Option<String>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM app_meta WHERE key = ?1")?;
        let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
        match rows.next() {
            Some(Ok(v)) => Ok(Some(v)),
            _ => Ok(None),
        }
    }

    pub fn restore_license_from_backup(&self, key: &str, license_type: &str, expires_at: Option<&str>, activated_at: &str) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let exists: bool = conn.query_row(
            "SELECT COUNT(*) FROM licenses WHERE license_key = ?1",
            params![key],
            |row| row.get::<_, i64>(0),
        )? > 0;
        if exists {
            conn.execute(
                "UPDATE licenses SET is_active = 1 WHERE license_key = ?1",
                params![key],
            )?;
        } else {
            let id = format!("lic-{}", uuid::Uuid::new_v4());
            conn.execute(
                "INSERT INTO licenses (id, license_key, license_type, expires_at, activated_at, is_active) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                params![id, key, license_type, expires_at, activated_at],
            )?;
        }
        Ok(())
    }
}
