# Plan: 4 ventanas simultáneas

## Objetivo

Al acceder a "Análisis" desde la pantalla de inicio, se abren simultáneamente
**4 ventanas OS independientes**: visor, botonera, lista de eventos y panel de
control. Todas sincronizadas en tiempo real mediante eventos Tauri.

---

## Ventanas

| Ventana           | Componentes                                      | Comportamiento al cerrar                       |
|-------------------|--------------------------------------------------|------------------------------------------------|
| **Panel de control** | Cabecera (proyecto + botones) + Timeline + Export | **Cierra toda la app** (ventana principal)     |
| **Visor**         | `VideoPlayer` + `DrawingOverlay`                 | Auto-reabrir                                   |
| **Eventos**       | `EventListPanel` (solo lista, sin cabecera extra) | Auto-reabrir                                   |
| **Botonera**      | `FloatingBotonera` (idéntica a la actual)        | Auto-reabrir                                   |

### Flujo de apertura

1. HomeScreen (`App.svelte`, layout completo)
2. Usuario hace clic en "Analizar" → HomeScreen **se cierra**
3. Se abren las 4 ventanas con posiciones/tamaños por defecto
4. Al cerrar el Panel de control → se cierran las otras 3 y se vuelve a HomeScreen

### Flujo de cierre

- **Cerrar Panel de control** → `emit('app:quit')` → todas las ventanas se cierran,
  se vuelve a HomeScreen
- **Cerrar Visor / Eventos / Botonera** → las otras ventanas detectan la pérdida
  (polling cada 3s, como ya hace botonera) y la reabren automáticamente

---

## Layout por defecto (1920×1080)

```
┌──────────────────────────────────────┬──────────────┐
│                                      │   Eventos    │
│             Visor                    │  320w × 100% │
│    (video + dibujo)                  │              │
│                                      │              │
├──────────────────────────────────────┴──────────────┤
│               Panel de control                      │
│   [SCUA / Análisis]  [Proyecto: X]  [Botones]      │
│   ═══════════════════timeline════════════════════   │
│   [Exportar]                                        │
└─────────────────────────────────────────────────────┘

  Botonera: ventana flotante independiente (posición libre)
```

Para resoluciones menores (1280×800) las ventanas se escalan proporcionalmente.

---

## Diseño de cada ventana

### Panel de control (ventana principal)
- **Sin botones "Botonera" ni "Timeline"** — esos paneles son ventanas separadas
- Cabecera: "SCUA / Análisis" + selector de proyecto + botones de acción
- Timeline (la existente)
- Botón "Exportar" / manejo de exportación
- Título de ventana: "SCUA - Análisis"
- Tamaño por defecto: 1280×280, posición (0, 740) — barra horizontal abajo

### Visor
- `decorations: false` — sin barra de título nativa
- **Custom title bar**: solo un delgado `<div data-tauri-drag-region>` para
  arrastrar la ventana (~24px), sin cabecera de proyecto ni botones
- Ocupa el máximo espacio posible con el video
- Título de ventana: "Visor"
- Tamaño por defecto: 960×740, posición (320, 0) — ocupa el centro

### Eventos
- Ventana vertical con `EventListPanel` sin modificar (ya es solo la lista)
- Sin cabecera adicional
- Título de ventana: "Eventos"
- Tamaño por defecto: 320×740, posición (0, 0) — a la izquierda

### Botonera
- Idéntica a `FloatingBotonera.svelte` actual
- Sin cambios funcionales ni visuales
- Título de ventana: "Botonera"
- Tamaño por defecto: 480×400, posición (100, 100) — flotante

---

## Arquitectura actual

- Tauri v2, Svelte SPA (sin router)
- `App.svelte` bifurca por `window.label` usando el mismo `index.html`
- La botonera ya es una ventana separada con comunicación `emit`/`listen`
- `ButtonPanel.svelte` gestiona la creación de la ventana de botonera

### Stores existentes

| Store              | Estado clave                                  |
|--------------------|----------------------------------------------|
| `videoStore.ts`    | `videoPath`, `videoDuration`, `currentTime`, `isPlaying`, `volume` |
| `eventStore.ts`    | `events`, `filteredEvents`, `selectedFilters`, `selectedEventIds` |
| `uiStore.ts`       | `activeEventId`, `segmentEndTime`             |
| `projectStore.ts`  | `currentProject`, `projects`                  |
| `botoneraStore.ts` | `selectedBotoneraId`, `botoneras`, `currentBotoneraButtons` |
| `floatingStore.ts` | `floatingBotoneraOpen`                        |
| `videoRefStore.ts` | Referencia al elemento `<video>`              |

---

## Protocolo de sincronización

Cada ventana emite los cambios que produce y escucha los que necesita.

| Evento                  | Emisor     | Consumidores         | Payload                          |
|-------------------------|------------|----------------------|----------------------------------|
| `sync:timeupdate`       | Visor      | Panel, Eventos       | `{ currentTime, isPlaying }`    |
| `sync:duration`         | Visor      | Panel, Eventos       | `{ videoDuration }`             |
| `sync:seek`             | Panel      | Visor                | `{ time }`                      |
| `sync:playpause`        | Panel      | Visor                | `{ playing: bool }`             |
| `sync:event-selected`   | Eventos    | Visor, Panel         | `{ activeEventId }`             |
| `sync:event-created`    | Eventos    | Panel                | `TagEvent` completo             |
| `sync:event-deleted`    | Eventos    | Panel                | `{ id }`                        |
| `sync:events-reload`    | Panel      | Eventos              | `TagEvent[]`                    |
| `sync:drawing-changed`  | Visor      | Panel (persistencia) | `DrawingStroke[]`               |
| `sync:project-changed`  | Panel      | Visor, Botonera      | `Project`                       |
| `sync:init`             | Panel      | Ventana nueva        | Estado completo inicial         |
| `app:quit`              | Panel      | Todas                | —                               |

### Flujo típico: usuario hace seek desde Panel de control

```
PanelWindow → emit('sync:seek', { time: 12.5 })
      ↓
VisorWindow → listen('sync:seek') → videoEl.currentTime = 12.5
      ↓
VisorWindow → emit('sync:timeupdate', { currentTime: 12.5, isPlaying: false })
      ↓
PanelWindow + EventosWindow → listen('sync:timeupdate') → actualizan stores
```

---

## Plan de implementación por fases

### Fase 1 — Sync bus (3-4 días)

Crear `src/lib/stores/syncBus.ts`:

```ts
export function publish(event: string, payload: any): void
export function subscribe(event: string, callback: (payload: any) => void): () => void
export function broadcast(event: string, payload: any): void  // a todas excepto sí misma
```

Refactorizar stores clave:
- `videoStore.ts`, `eventStore.ts`, `uiStore.ts` → en entorno multi-ventana,
  toda mutación del store local va seguida de `broadcast(event, payload)`
- Escucha entrante: `subscribe(event, (p) => store.set(p.value))`

No se necesita detección "isMultiWindow": desde el momento en que se abre
Análisis, siempre hay 4 ventanas.

**Archivos a modificar:**
- Crear `src/lib/stores/syncBus.ts`
- Modificar `src/lib/stores/videoStore.ts`
- Modificar `src/lib/stores/eventStore.ts`
- Modificar `src/lib/stores/uiStore.ts`

### Fase 2 — Multi-entry (4 ventanas) (3-4 días)

#### 2a. Router por label

Modificar `App.svelte` para bifurcar según `window.label`:

```svelte
<script lang="ts">
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
  const label = getCurrentWebviewWindow().label
</script>

{#if label === 'visor'}
  <VisorWindow />
{:else if label === 'eventos'}
  <EventosWindow />
{:else if label === 'botonera'}
  <BotoneraWindow />
{:else if label === 'panel-control'}
  <PanelControlWindow />
{:else}
  <HomeScreen />
{/if}
```

#### 2b. Crear ventanas hijas

En `PanelControlWindow.svelte`, al montarse (o al hacer clic en "Analizar"):

```ts
async function openAnalysisWindows() {
  const configs = [
    { label: 'visor',       title: 'Visor',          w: 960, h: 740, x: 320, y: 0 },
    { label: 'eventos',     title: 'Eventos',        w: 320, h: 740, x: 0,   y: 0 },
    { label: 'botonera',    title: 'Botonera',       w: 480, h: 400, x: 100, y: 100 },
  ]
  const currentState = getFullState()
  for (const cfg of configs) {
    const win = new WebviewWindow(cfg.label, {
      ...cfg,
      decorations: cfg.label !== 'visor',  // visor tiene barra custom
      resizable: true,
    })
    win.once('tauri://created', () => {
      // Enviar estado inicial cuando la ventana emita 'ready'
    })
  }
}
```

#### 2c. Componentes de cada ventana

- **`VisorWindow.svelte`**: Custom title bar (drag region) + `VideoPlayer` + `DrawingOverlay`.
- **`EventosWindow.svelte`**: Solo `EventListPanel` (sin cabecera extra).
- **`BotoneraWindow.svelte`**: `FloatingBotonera` (sin cambios).
- **`PanelControlWindow.svelte`**: Cabecera + Timeline + Export. Sin botones Botonera/Timeline.

#### 2d. HomeScreen → Análisis

El botón "Analizar" en HomeScreen:
1. Cierra la ventana HomeScreen
2. Abre la ventana `panel-control` con tamaño 1280×280 en posición (0, 740)
3. `PanelControlWindow` al montarse abre las otras 3 ventanas

### Fase 3 — Visor con barra personalizada (1 día)

- `decorations: false` en la ventana `visor`
- CSS en `VisorWindow.svelte`:

```css
.titlebar {
  height: 24px;
  background: var(--color-surface);
  display: flex;
  align-items: center;
  padding: 0 8px;
  user-select: none;
}
.titlebar-drag {
  flex: 1;
  height: 100%;
  data-tauri-drag-region: "";
}
```

- Botón cerrar/minimizar personalizados (o delegar a la OS vía Tauri API)

### Fase 4 — Robustez y edge cases (2-3 días)

- **Auto-reapertura**: cada ventana (visor, eventos, botonera) hace polling
  cada 3s. Si detecta que alguna de las otras falta, la reabre.
  Solo el Panel de control NO se auto-reabre (su cierre cierra todo).
- **App::quit**: cuando Panel de control emite `app:quit`, las otras ventanas
  escuchan y ejecutan `getCurrentWebviewWindow().close()`.
- **Reconexión de stores**: si una ventana se reabre, el Panel de control
  re-emite `sync:init` con el estado completo.
- **Atajos de teclado**: `handleKeydown` debe funcionar en la ventana activa.
  Copiar el listener pertinente a cada sub-ventana (o un composable compartido).
- **Sin persistencia**: no se guarda posición/tamaño entre sesiones.

---

## Dependencias

- `@tauri-apps/api` (ya instalado)
- `@tauri-apps/api/webviewWindow` (ya importado)
- No se requieren nuevas dependencias npm/cargo

---

## Estimación

| Fase                              | Días hábiles |
|-----------------------------------|-------------|
| Fase 1 — Sync bus                 | 3-4         |
| Fase 2 — Multi-entry + ventanas   | 3-4         |
| Fase 3 — Barra personalizada visor | 1          |
| Fase 4 — Robustez y edge cases    | 2-3         |
| **Total**                         | **9-12**    |
