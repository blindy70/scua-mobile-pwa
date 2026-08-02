# Plan ejecutado: Robustez del almacenado de datos

**Fecha:** 2026-08-01
**Objetivo:** garantizar que los datos de análisis ya guardados (eventos, dibujos, configuración de botoneras) no se pierdan ni se corrompan.

Checks finales en verde:
- `npm run check` → 0 errores / 0 warnings
- `cargo check` → Finished (dev profile)

---

## 1. Diagnóstico inicial (riesgos detectados)

| # | Riesgo | Gravedad |
|---|--------|----------|
| 1 | `save_buttons`, `save_subtag_defs`, `delete_botonera`, `delete_project` sin transacción (DELETE + INSERT en autocommit) → pérdida parcial ante fallo a mitad | ALTO |
| 2 | Migración legacy `tag_buttons_v2` recreaba la tabla sin `subtag_mode` / `subtag_order` / `subtag_zone_names` → pérdida silenciosa de config de subtags en BDs antiguas | ALTO |
| 3 | Guardados optimistas con errores tragados (`console.error` / `catch {}`) → el usuario cree que guardó pero se pierde al reiniciar | ALTO |
| 4 | Restauración de sesión solo con `sessionStorage` (se borra al cerrar) → "parece" que no hay datos al reabrir | MEDIO-ALTO |
| 5 | Sin PRAGMAs de robustez (WAL, `busy_timeout`, `synchronous`, `foreign_keys`) → fallos "database is locked" al instante | MEDIO |
| 6 | Sin copia de seguridad de `scua.db` | BAJO-MEDIO |
| 7 | Varias instancias de la app con estado en memoria independiente | BAJO |

---

## 2. Cambios realizados

### Fase 1 — Backend

**Archivo:** `src-tauri/src/database.rs`

- **Transacciones reales** (rusqlite `conn.transaction()` → `COMMIT` / rollback automático):
  - `save_buttons`
  - `save_subtag_defs`
  - `delete_botonera`
  - `delete_project`
- **Fix migración `tag_buttons_v2`**: añadidas `subtag_mode`, `subtag_order`, `subtag_zone_names` al `CREATE TABLE` y al `SELECT` de copia.
- **PRAGMAs** aplicados al abrir (`apply_pragmas`):
  - `PRAGMA journal_mode=WAL`
  - `PRAGMA busy_timeout=5000`
  - `PRAGMA synchronous=FULL`
  - `PRAGMA foreign_keys=ON`
- **Respaldo automático** en `Database::new`:
  1. Abre `scua.db` y aplica PRAGMAs.
  2. `integrity_check` → si NO es `ok`, intenta restaurar desde `scua.backup.db` y reabre.
  3. Si no hay respaldo válido → error explícito al iniciar.
  4. Tras `initialize()`: `wal_checkpoint(TRUNCATE)` y copia `scua.db` → `scua.backup.db`.
  - La firma de `Database::new` pasa a `Result<Self, String>`.

**Archivo:** `src-tauri/src/lib.rs`

- Registrado **`tauri-plugin-single-instance`**: al lanzar una segunda instancia, enfoca la ventana `main`.

**Archivo:** `src-tauri/Cargo.toml`

- Añadida dependencia `tauri-plugin-single-instance = "2"`.

### Fase 2 — Frontend: guardado robusto + aviso visible

**Archivo nuevo:** `src/lib/stores/persistence.ts`

- Cola de persistencia por ventana con **3 reintentos** (backoff 600 ms).
- Deduplicación por clave (si se re-guarda el mismo evento, solo queda la última versión).
- Store `saveStatus` → `{ failed, retrying, lastError }`.
- API exportada:
  - `saveEvent(event)`, `removeEventPersist(id)`
  - `saveProject(proj)`, `deleteProjectPersist(id)`
  - `saveDrawing(projectId, strokesJson)`
  - `saveButtons(...)`, `saveSubtagDefs(...)`, `deleteBotoneraPersist(id)`
  - `dismissSaveError()`, `flushQueue(timeoutMs)`, `getPendingCount()`

**Archivo nuevo:** `src/lib/components/SaveErrorBadge.svelte`

- Banner rojo fijo (arriba-centro) cuando `saveStatus.failed` es true, con botón para descartar.

**Call sites refactorizados para usar la cola (se eliminan los errores tragados):**
- `ButtonPanel.svelte` → `saveEvent`, `saveProject` (add_event x3, update_project).
- `PanelControlWindow.svelte` → `saveEvent`, `saveProject` (aliased `persistSaveProject`), `deleteProjectPersist`.
- `Timeline.svelte` → `saveEvent` (tras arrastre de borde), `removeEventPersist` (borrado).
- `EventListPanel.svelte` → `saveEvent` (subtag, favorito, comentario, cambio de código).
- `App.svelte` → `saveDrawing`, `saveProject` (aliased `persistProject`), `deleteProjectPersist`.
- `VisorWindow.svelte` → `saveDrawing`.

**Banner visible añadido en:**
- `PanelControlWindow.svelte`
- `App.svelte` (ventana principal)

**Flush de cola al cerrar** (`src/lib/stores/windowMonitor.ts`):
- `setupQuitEmitter` → `await flushQueue(4000)` antes de emitir `EVT_APP_QUIT`.
- `setupMainWindowQuitHandler` → `await flushQueue(4000)` antes de cerrar ventanas.

### Fase 3 — Restauración de sesión (preguntar al abrir)

- `App.svelte`:
  - `loadProject` guarda `localStorage['scua:lastProjectId']` además de `sessionStorage['currentProjId']`.
  - `onMount`: si no hay sesión restaurada y existe `lastProjectId`, pregunta con `confirm()` «¿Reabrir el último proyecto?»; si acepta, restaura `screen='analysis'`, carga el proyecto y abre las ventanas de análisis.
- `PanelControlWindow.svelte`:
  - `onMount` usa `sessionStorage` con fallback a `localStorage['scua:lastProjectId']`.
  - `loadProject` también persiste `lastProjectId`.

### Fase 4 — Verificación

- `npm run check` → 0 errores / 0 warnings.
- `cargo check` → Finished.

---

## 3. Archivos modificados / creados

**Modificados:**
- `src-tauri/src/database.rs`
- `src-tauri/src/lib.rs`
- `src-tauri/Cargo.toml`
- `src/lib/stores/windowMonitor.ts`
- `src/lib/components/ButtonPanel.svelte`
- `src/lib/components/PanelControlWindow.svelte`
- `src/lib/components/Timeline.svelte`
- `src/lib/components/EventListPanel.svelte`
- `src/lib/components/VisorWindow.svelte`
- `src/App.svelte`

**Creados:**
- `src/lib/stores/persistence.ts`
- `src/lib/components/SaveErrorBadge.svelte`

---

## 4. Notas

- El primer arranque en desarrollo tarda algo más: compila el nuevo plugin Rust (`tauri-plugin-single-instance`); luego queda cacheado.
- `save_buttons` / `save_subtag_defs` / `delete_botonera` en `ButtonManager` / `BotoneraWindow` mantienen el `invoke` directo con su propio feedback de error (ahora ya son transaccionales en backend).
- La cola de persistencia es **por ventana** (cada WebView carga su propio módulo), por lo que el banner refleja los fallos de guardado de esa ventana; todas escriben a la misma BD compartida.
