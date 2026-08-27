# Plan de Implementación: Sistema de Licencias y Activación para SCUA

## Resumen de Decisiones

| Decisión | Elección |
|----------|----------|
| Validación | Offline (criptografía Ed25519) |
| Vinculación a máquina | **No** — sin fingerprint de hardware |
| Modelo de claves | **Una clave por instalación** — cada clave es única y solo sirve una vez |
| Trial | 30 días, funcionalidad completa, sin clave (auto-activado) |
| Perpetua | Sin expiración, una clave por instalación |
| Subscripción | Con expiración, una clave por periodo, sin vinculación |
| UI | Banner discreto en HomeScreen + modal de activación |
| Generación de licencias | CLI local (usuario genera) |

## Formato de Licencia

```
SCUA-<payload_codificado_en_base32>
```

- **Payload Ed25519**: `{ product: "SCUA", type, expiry_timestamp, key_id, created_at }` firmado con clave privada
- **Clave pública** embebida en la app para verificación offline
- **Clave privada** solo en tu posesión (nunca en el binario)
- Cada payload incluye un `key_id` único (UUID) para detectar re-uso

---

## Fase 1: Backend — Sistema de Licencias Rust

**Archivos nuevos:**
- `src-tauri/src/license.rs` — Módulo principal de licencias

**Modificaciones:**
- `src-tauri/src/database.rs` — Nueva tabla `licenses`
- `src-tauri/src/lib.rs` — Nuevos comandos Tauri
- `src-tauri/Cargo.toml` — Nuevas dependencias

### 1.1 Nueva tabla `licenses` en SQLite

```sql
CREATE TABLE IF NOT EXISTS licenses (
    id TEXT PRIMARY KEY,
    license_key TEXT NOT NULL UNIQUE,
    license_type TEXT NOT NULL,          -- 'trial', 'perpetual', 'subscription'
    expires_at TEXT,                     -- NULL para perpetua
    activated_at TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS app_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```

- `licenses`: almacena las licencias activas. Cada `license_key` es UNIQUE — una clave solo puede activarse una vez.
- `app_meta`: almacena metadatos globales (ej: `trial_used` → `true/false`).

Migración: `database.rs` añade ambas tablas en `initialize()` con `CREATE TABLE IF NOT EXISTS`.

### 1.2 Estructura `LicensePayload` (firmada)

```rust
#[derive(Serialize, Deserialize)]
struct LicensePayload {
    product: String,        // "SCUA"
    license_type: String,   // "trial" | "perpetual" | "subscription"
    expiry: Option<i64>,    // Unix timestamp, None para perpetua
    key_id: String,         // UUID único de esta clave
    created_at: String,     // ISO 8601
}
```

**Flujo de activación:**
1. Usuario ingresa clave → app verifica firma Ed25519
2. Si la firma es válida, extrae el `key_id`
3. Busca en DB si ese `key_id` ya fue activado → si sí, rechaza ("Esta licencia ya ha sido utilizada")
4. Si no, almacena la licencia en la tabla `licenses`
5. A partir de ese momento, la licencia es válida

**Flujo de verificación (`check_license`):**
1. Buscar licencia activa (`is_active = 1`) en DB
2. Si no hay → `{ valid: false, trial_available: ¿trial_used = false? }`
3. Si hay:
   a. Verificar firma Ed25519 → inválida si falla
   b. Si tiene `expires_at` → verificar que no ha expirado
   c. Si todo OK → `{ valid: true, type, expires_at, days_remaining }`

### 1.3 Firma y Verificación (Ed25519)

Dependencias nuevas en `Cargo.toml`:
```toml
ed25519-dalek = { version = "2", features = ["std"] }
base32 = "0.4"
```

**Flujo de verificación de clave:**
1. Separar prefijo `SCUA-` del payload en base32
2. Decodificar base32 → bytes
3. Separar payload (primeros 32 bytes) y firma (últimos 64 bytes)
4. Verificar firma con clave pública embebida
5. Deserializar payload → `LicensePayload`
6. Verificar tipo y expiración

### 1.4 Comandos Tauri Nuevos

| Comando | Descripción |
|---------|-------------|
| `check_license` | Retorna estado actual: `{ valid, type, expires_at, days_remaining, trial_available }` |
| `activate_license(key: String)` | Valida firma, verifica que no fue usada, almacena. Retorna `{ success, message }` |
| `deactivate_license` | Desactiva la licencia actual (la marca `is_active = 0`, no la borra) |
| `start_trial` | Activa trial de 30 días (solo si `trial_used = false` en `app_meta`) |

### 1.5 Gestión del Trial

El trial NO usa una clave de licencia. Se activa con `start_trial()`:
1. Consulta `app_meta` → si `trial_used = true`, rechaza
2. Inserta en `licenses` un registro especial: `license_type = 'trial'`, `expires_at = now + 30 días`
3. Marca `trial_used = true` en `app_meta`
4. Trial es **único por instalación** — no se puede re-activar tras formateo si se copia la DB

---

## Fase 2: Frontend — UI de Licencias

**Archivos nuevos:**
- `src/lib/components/LicenseBanner.svelte` — Banner en HomeScreen
- `src/lib/components/ActivationModal.svelte` — Modal para ingresar código
- `src/lib/components/LicenseManager.svelte` — Vista de gestión de licencia
- `src/lib/stores/licenseStore.ts` — Store de estado de licencia

**Modificaciones:**
- `src/lib/components/HomeScreen.svelte` — Añadir banner + lógica de bloqueo
- `src/lib/components/PanelControlWindow.svelte` — Añadir item de menú para licencia

### 2.1 Store `licenseStore.ts`

```typescript
export const licenseStatus = createSyncedStore<{
  valid: boolean
  type: 'trial' | 'perpetual' | 'subscription' | null
  expires_at: string | null
  days_remaining: number | null
  trial_available: boolean
}>(/* initial */)
```

### 2.2 `LicenseBanner.svelte`

Posicionado en la parte superior del HomeScreen. Comportamiento según estado:

| Estado | Apariencia | Acción |
|--------|------------|--------|
| Sin licencia + trial disponible | 🟡 "Prueba gratuita disponible — 30 días" con botón "Activar prueba" | Click → `start_trial()` |
| Sin licencia + trial agotado | 🔴 "Sin licencia válida" con botón "Activar" | Click → abre ActivationModal |
| Trial activo ( >7 días) | 🟢 "Prueba activa — X días restantes" | Click → abre LicenseManager |
| Trial activo ( ≤7 días) | 🟡 "Prueba expira en X días" con botón "Activar licencia" | Click → abre ActivationModal |
| Licencia perpetual | 🟢 "Licencia activa — Perpetua" con enlace "Gestionar" | Click → abre LicenseManager |
| Subscripción activa | 🟢 "Subscripción activa — expira DD/MM/YYYY" con enlace "Gestionar" | Click → abre LicenseManager |
| Subscripción expirada | 🔴 "Subscripción expirada — funcionalidad bloqueada" con botón "Renovar" | Click → abre ActivationModal |

### 2.3 `ActivationModal.svelte`

Modal con:
- Campo de texto para pegar código de activación (`SCUA-XXXX-XXXX-XXXX-XXXX`)
- Botón "Activar"
- Mensaje de éxito/error
- Link a "Obtener licencia" (URL configurable)

### 2.4 `LicenseManager.svelte`

Vista con:
- Tipo de licencia actual
- Fecha de activación
- Fecha de expiración (si aplica)
- Botón "Desactivar" (marca `is_active = 0`, la clave queda como "usada" y no se puede re-usar)

---

## Fase 3: Herramienta CLI de Generación

**Directorio:** `keygen/` (Rust binario independiente)

```
keygen/
├── Cargo.toml
├── src/
│   └── main.rs
└── keys/
    ├── private.key    (NO en repo, en .gitignore)
    └── public.key     (embebido en la app)
```

### 3.1 Comandos del CLI

```bash
# Generar par de claves (una vez)
keygen generate-keys

# Generar licencia perpetual (una por instalación)
keygen issue --type perpetual

# Generar licencia de suscripción (una por periodo)
keygen issue --type subscription --expiry 2027-01-01

# Verificar una licencia
keygen verify <license_key>

# Listar claves generadas (historial)
keygen list
```

### 3.2 Flujo para el usuario final

**Perpetua:**
1. Abre SCUA → ve banner "Sin licencia válida"
2. Click "Activar" → abre modal
3. Envía solicitud al distribuidor (email, chat, etc.)
4. Distribuidor genera clave: `keygen issue --type perpetual`
5. Usuario pega la clave → app verifica y almacena

**Subscripción:**
1. Mismo flujo que perpetua, pero con `--expiry 2027-01-01`
2. Al expirar, la app muestra banner rojo y bloquea funcionalidad
3. Para renovar, distribuidor genera nueva clave con nueva fecha

---

## Fase 4: Integración y Bloqueo

### 4.1 Comportamiento según estado de licencia

| Estado | HomeScreen | Análisis | Exportación |
|--------|------------|----------|-------------|
| Sin licencia + trial disponible | ✅ Normal | ✅ Completo | ✅ Completo |
| Sin licencia + trial agotado | ⚠️ Banner rojo | ✅ Solo visualizar | ❌ Bloqueado |
| Trial activo | ✅ Normal | ✅ Completo | ✅ Completo |
| Licencia perpetual | ✅ Normal | ✅ Completo | ✅ Completo |
| Subscripción activa | ✅ Normal | ✅ Completo | ✅ Completo |
| Subscripción expirada | ⚠️ Banner rojo | ❌ Bloqueado | ❌ Bloqueado |

### 4.2 Startup check

En `App.svelte` o `main.ts`, al iniciar la app:
1. Llamar `check_license()`
2. Actualizar `licenseStore`
3. Si suscripción expirada → mostrar banner rojo persistente

---

## Fase 5: Seguridad y Hardening

| Medida | Detalle |
|--------|---------|
| Clave privada fuera del binario | Solo en tu máquina, nunca compilada |
| Clave pública embebida | Constante en `license.rs`, 32 bytes Ed25519 |
| Firma Ed25519 | Resistente a falsificación sin la clave privada |
| key_id único | UUID por clave — previene re-uso de la misma clave |
| UNIQUE en DB | `license_key TEXT UNIQUE` — la DB rechaza duplicados a nivel SQLite |
| Trial único | Flag `trial_used` en `app_meta` impide re-activar trial |
| Sin red | Toda la validación es offline |
| Ofuscación básica | Clave pública fragmentada en el binario (no string literal completo) |

### Persistencia de licencia ante reinstalación

La DB principal (`scua.db`) se almacena en `%LOCALAPPDATA%\com.scua.app\`. El desinstalador NSIS **no borra** esta carpeta (default `deleteAppDataOnUninstall: false`), por lo que la licencia sobrevive una reinstalación normal.

Para protección extra (si el usuario borra manualmente la carpeta o usa un limpiador), se almacena una **copia de respaldo** en `%PROGRAMDATA%\SCUA\license_backup.json`:

- **Al activar**: se guarda la licencia tanto en la DB principal como en el fichero de respaldo
- **Al arrancar la app** (`check_license`): si la DB no tiene licencia pero el fichero de respaldo existe → se restaura automáticamente
- **Al desactivar**: se borran ambos (DB + respaldo)
- `%PROGRAMDATA%` es a nivel de sistema y no se ve afectado por desinstaladores de usuario

Fichero de respaldo: JSON con `{ license_key, license_type, expires_at, activated_at }` en texto plano (sin firma — la firma ya está en la clave original).

### Limitación conocida (sin servidor)

Sin un servidor de validación, estas acciones son **técnicamente posibles** pero requieren conocimiento técnico:
- Copiar la DB a otra máquina → la licencia "funciona" en ambas (pero la clave no se falsifica)
- Editar la DB para borrar registros → la app "olvida" activaciones (pero el respaldo en %PROGRAMDATA% la restaura)

Para la mayoría de usuarios esto no es un problema. Si en el futuro se necesita un control más estricto, se puede añadir un servidor de validación sin cambiar la UI ni el formato de claves.

---

## Dependencias Nuevas

```toml
# src-tauri/Cargo.toml
ed25519-dalek = { version = "2", features = ["std"] }
base32 = "0.4"
```

## Archivos Afectados (resumen)

| Acción | Archivo |
|--------|---------|
| **Nuevo** | `src-tauri/src/license.rs` |
| **Nuevo** | `src/lib/stores/licenseStore.ts` |
| **Nuevo** | `src/lib/components/LicenseBanner.svelte` |
| **Nuevo** | `src/lib/components/ActivationModal.svelte` |
| **Nuevo** | `src/lib/components/LicenseManager.svelte` |
| **Nuevo** | `keygen/` (CLI completo) |
| **Nuevo** | `%PROGRAMDATA%/SCUA/license_backup.json` (respaldo de licencia, generado en runtime) |
| Modificar | `src-tauri/src/database.rs` — tablas `licenses` + `app_meta` |
| Modificar | `src-tauri/src/lib.rs` — comandos + startup check |
| Modificar | `src-tauri/Cargo.toml` — dependencias |
| Modificar | `src/lib/components/HomeScreen.svelte` — banner |
| Modificar | `src/lib/components/PanelControlWindow.svelte` — menú licencia |

---

## Orden de Ejecución

1. **Fase 1** (Backend): `license.rs` → database migration → comandos Tauri → `cargo check`
2. **Fase 3** (CLI): `keygen/` → generar claves de prueba → verificar con `cargo run`
3. **Fase 2** (Frontend): stores → Banner → ActivationModal → LicenseManager → integrar en HomeScreen
4. **Fase 4** (Bloqueo): Lógica de restricción por estado de licencia
5. **Fase 5** (Hardening): Ofuscación de clave, tests, edge cases
