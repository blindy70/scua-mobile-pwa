# SCUA — Generador de Licencias (CLI keygen)

Herramienta de línea de comandos para generar, emitir y verificar licencias de SCUA. Basada en firmas Ed25519 (offline, sin servidor).

---

## Ubicación y ejecución

El keygen está integrado como binario dentro de `src-tauri`. Se ejecuta desde el directorio `src-tauri/`:

```bash
cargo run --bin keygen -- <comando> [opciones]
```

Todas las claves generadas se guardan en el directorio `keys/` (dentro de `src-tauri/`).

---

## Comandos

### `generate-keys`

Genera un par de claves Ed25519 (privada + pública). Solo se ejecuta una vez.

```bash
cargo run --bin keygen -- generate-keys
```

**Resultado:**
- `keys/private.key` — Clave privada (32 bytes binarios). **NUNCA compartir ni subir al repositorio.**
- `keys/public.key` — Clave pública (32 bytes binarios). Se embebe en la app para verificación.
- Imprime en pantalla la clave pública en hexadecimal (para copiar a `license.rs`).

**Si ya existen claves**, el comando se niega a regenerar. Para regenerar, borra manualmente la carpeta `keys/`.

> **Nota:** Tras generar claves nuevas, copia el valor hex de la pública a `src-tauri/src/license.rs` dentro de la función `get_public_key_bytes()` (actualizar las constantes `ENC_A`, `ENC_B`, `MASK_A`, `MASK_B` para que el XOR reconstruya la nueva clave).

---

### `issue`

Emite una licencia firmada con la clave privada.

```bash
# Licencia perpetua (sin expiración)
cargo run --bin keygen -- issue -t perpetual

# Licencia de suscripción (con expiración)
cargo run --bin keygen -- issue -t subscription -e 2027-12-31
```

**Opciones:**

| Opción | Alias | Descripción | Obligatorio |
|--------|-------|-------------|-------------|
| `-t <tipo>` | `--type <tipo>` | Tipo de licencia: `perpetual` o `subscription` | Sí |
| `-e <fecha>` | `--expiry <fecha>` | Fecha de expiración en formato `YYYY-MM-DD` | Solo para `subscription` |

**Formato de fecha aceptado:**
- `YYYY-MM-DD` (ej: `2027-12-31`)
- `YYYY-MM-DDTHH:MM:SS` (ej: `2027-12-31T23:59:59`)

**Resultado:**
- Imprime en pantalla la clave de licencia completa (`SCUA-XXXX...`) lista para copiar y entregar al usuario.
- Registra la licencia en `keys/history.json` con su `key_id`, tipo y fecha.

**Ejemplo de salida:**
```
Licencia generada:
  Tipo: subscription
  Expira: 2027-12-31
  Clave: SCUA-MFQWYZDAOFXS2...
```

**Flujo para generar una licencia de prueba:**
1. Ejecutar `generate-keys` (solo la primera vez).
2. Ejecutar `issue -t perpetual` o `issue -t subscription -e <fecha>`.
3. Copiar la clave generada y compartirla con el usuario.
4. El usuario la introduce en SCUA > Modal de activación.

---

### `verify`

Verifica que una clave de licencia es válida (firma Ed25519 correcta) y muestra sus detalles.

```bash
cargo run --bin keygen -- verify "SCUA-MFQWYZDAOFXS2..."
```

**Resultado:**
- Si la firma es válida: muestra producto, tipo, expiración, días restantes y `key_id`.
- Si la firma es inválida: muestra error.
- Detecta automáticamente si la licencia está expirada.

**Ejemplo de salida válida:**
```
Firma VALIDA
  Producto: SCUA
  Tipo: subscription
  Expira: 2027-12-31 00:00:00
  Dias restantes: 943
  Key ID: a1b2c3d4-e5f6-7890-abcd-ef1234567890
```

**Ejemplo de salida expirada:**
```
Firma VALIDA
  Producto: SCUA
  Tipo: subscription
  Expira: 2024-01-01 00:00:00
  Estado: EXPIRADA
  Key ID: a1b2c3d4-e5f6-7890-abcd-ef1234567890
```

> **Nota:** Las comillas alrededor de la clave son opcionales, pero recomendadas en PowerShell para evitar que el shell interprete caracteres especiales.

---

### `list`

Lista todas las licencias emitidas (historial).

```bash
cargo run --bin keygen -- list
```

**Resultado:**
```
Claves generadas (5):

  1. [perpetual] SCUA-MFQWYZDAOFXS2TBO... — a1b2c3d4-e5f6-7890-abcd-ef1234567890
  2. [subscription] SCUA-NB3WY2LFOBWG4... — b2c3d4e5-f6a7-8901-bcde-f12345678901
  ...
```

El historial se almacena en `keys/history.json`. Cada registro contiene:
- `key_id` — UUID único de la licencia
- `license_type` — `perpetual` o `subscription`
- `key` — Clave completa (`SCUA-...`)
- `created_at` — Fecha de creación (ISO 8601)

---

## Comandos de ayuda

```bash
# Mostrar ayuda
cargo run --bin keygen -- --help
cargo run --bin keygen -- -h
cargo run --bin keygen -- help
```

---

## Seguridad

| Concepto | Detalle |
|----------|---------|
| **Clave privada** | Solo en `keys/private.key`. Nunca se comparte ni se sube al repositorio. Añadir `keys/` a `.gitignore`. |
| **Clave pública** | Se embebe en `src-tauri/src/license.rs` (ofuscada con XOR). Verifica licencias offline. |
| **key_id** | UUID único por licencia. Previene re-uso de la misma clave. |
| **Firma Ed25519** | No se puede falsificar sin la clave privada. |
| **Formato de clave** | `SCUA-<payload_en_base32>` — payload JSON firmado + 64 bytes de firma, codificado en base32. |

### Cada clave es única por instalación

Cada ejecución de `issue` genera una clave con un `key_id` nuevo. La app SCUA almacena la clave en SQLite con `UNIQUE` constraint — una misma clave no puede activarse dos veces. Si el usuario intenta reutilizar una clave, la app responde: *"Esta licencia ya ha sido utilizada"*.

---

## Estructura de archivos

```
src-tauri/
├── keys/                          # Generado por keygen (NO en repositorio)
│   ├── private.key                # Clave privada Ed25519 (32 bytes binarios)
│   ├── public.key                 # Clave pública Ed25519 (32 bytes binarios)
│   └── history.json               # Historial de licencias emitidas
├── src/
│   ├── bin/keygen.rs              # Código fuente del CLI keygen
│   └── license.rs                 # Verificación de licencias en la app
```
