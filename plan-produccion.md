# Plan de Producción y Comercialización — SCUA

## 1 — Seguridad

| # | Acción | Archivos afectados | Severidad |
|---|--------|-------------------|-----------|
| 1 | **CSP habilitado**: Reemplazar `"csp": null` por una política restrictiva | `src-tauri/tauri.conf.json` | 🔴 Alta |
| 2 | **Path traversal en servidor HTTP**: Sanitizar `path` en `extract_path_param`, restringir a un directorio base permitido | `src-tauri/src/videoserver.rs` | 🔴 Alta |
| 3 | **Comandos `read_file`, `write_export_file`, `write_base64_file` sin restricción**: Limitar rutas a directorios temporales o del proyecto | `src-tauri/src/lib.rs` | 🟠 Media |
| 4 | **Comandos FFmpeg con rutas de usuario**: Validar/sanitizar paths antes de pasarlos a `Command::new("ffmpeg")` | `src-tauri/src/ffmpeg.rs` | 🟠 Media |
| 5 | **Eliminar CORS `*`** del video server (no necesita CORS al ser same-origin) | `src-tauri/src/videoserver.rs` | 🟢 Baja |
| 6 | **Ventana flotante sin restricciones**: Evaluar si necesita permisos `core:window:allow-create` | `capabilities/default.json` | 🟢 Baja |

## 2 — Producción (build, distribución, actualizaciones)

| # | Acción | Detalle |
|---|--------|---------|
| 7 | **Auto-updater**: Integrar `tauri-plugin-updater` con un servidor de actualizaciones (GitHub Releases) | Nuevo plugin + infraestructura |
| 8 | **Firmado de código**: Configurar certificados para Windows (Authenticode) y macOS (Developer ID) | Bundle config |
| 9 | **CI/CD**: Crear pipeline GitHub Actions que compile para Windows, macOS, Linux y suba a GitHub Releases | `.github/workflows/release.yml` |
| 10 | **Versionado**: Definir estrategia SemVer y actualizar `Cargo.toml` + `package.json` + `tauri.conf.json` | Múltiples archivos |
| 11 | **Licencia**: Definir licencia comercial o EULA | `Cargo.toml` + `LICENSE` |
| 12 | **Logging en producción**: Reemplazar `cfg!(debug_assertions)` por logging configurable (archivo rotativo) | `src-tauri/src/lib.rs:180-186` |
| 13 | **Iconos y assets**: Verificar todos los formatos requeridos en `tauri.conf.json` | `src-tauri/icons/` |
| 14 | **Soporte mínimo de SO**: Definir versiones mínimas de Windows/macOS/Linux | `tauri.conf.json` |

## 3 — Calidad de Código y Testing

| # | Acción | Detalle |
|---|--------|---------|
| 15 | **Tests unitarios del backend Rust**: Cubrir `database.rs`, `ffmpeg.rs`, `videoserver.rs` | Nuevos archivos `*_test.rs` |
| 16 | **Tests del frontend**: Configurar Vitest + testing-library para Svelte | `package.json` + tests |
| 17 | **Linting/formatting**: Añadir `rustfmt`, `clippy`, ESLint al pipeline | Varios |
| 18 | **Manejo de errores**: Unificar errores con tipos propios en vez de `Result<(), String>` | `src-tauri/src/lib.rs` |

## 4 — UX / Comercial

| # | Acción | Detalle |
|---|--------|---------|
| 19 | **Pantalla de bienvenida/carga** (splashscreen) | Tauri plugin |
| 20 | **Onboarding**: Tutorial interactivo primer uso | Frontend Svelte |
| 21 | **Licencia de activación** (opcional si es pago) | Sistema de licencias |
