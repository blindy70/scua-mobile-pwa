Auditoría completa. Excluí ponytail/ (repo externo anidado), node_modules/, dist/, target/ e iconos generados. Foco: sobre-ingeniería únicamente.
Hallazgos (mayor corte primero)
native Servidor HTTP Range manual (212 líneas) en videoserver.rs — Tauri 2 ya sirve vídeo con 206/range vía convertFileSrc + assetProtocol. src-tauri/src/videoserver.rs (caveat: seek de vídeo aún inestable en Linux/Android, verificar antes de cortar)
delete Componente ButtonConfigurator.svelte (210 líneas) — nunca importado; VisualButtonEditor lo sustituye. src/lib/components/ButtonConfigurator.svelte:1
shrink handleTag+triggerLinks duplicados byte-a-byte (~100 líneas) — extraer helper compartido. ButtonPanel.svelte:252, PanelControlWindow.svelte:113
shrink CRUD de proyectos duplicado (~95 líneas) entre App.svelte y PanelControlWindow (loadProject, saveProject, createNewProject, handleDeleteProject). App.svelte:160, PanelControlWindow.svelte:301
shrink Modal "Nuevo Proyecto" duplicado (~63 líneas). App.svelte:889, PanelControlWindow.svelte:572
shrink Header de análisis duplicado (~60 líneas). App.svelte:709, PanelControlWindow.svelte:438
delete 3 comandos Rust sin llamadores: export_video_overlay+overlay_image_on_video (~30L), probe_video (20L), get_default_botonera_id (12L). lib.rs:99,155,84; ffmpeg.rs:23,255; database.rs:575
delete ~76 permisos redundantes en capabilities/default.json — core:event:allow-*, core:window:allow-*, dialog:allow-*, bloques fs: ya en default. capabilities/default.json:11-102
yagni Keepalive/localStorage self-healing del editor (~45 líneas) — recuperación especulativa sobre un poll de 3s ya existente. ButtonPanel.svelte:26-40,388-441
yagni Handshake de estado completo en windowMonitor (~40 líneas) — re-setea stores que ya auto-sincronizan vía createSyncedStore. windowMonitor.ts:203-270
delete exportProjectFromMenu+exportBotoneraFromMenu (30 líneas) muertas. App.svelte:325,395
shrink Retry queue manual en persistence.ts (~30 líneas) — mantener dedupe+flush, soltar SaveStatus/sleep/loop de reintentos. persistence.ts:17-76
shrink Lógica de layout de canvas duplicada (~30 líneas, CELL/computeContentDims/scaleX/Y). FloatingBotonera.svelte:25, ButtonPanel.svelte:63
delete Modal showOpenProjectDialog inalcanzable (25 líneas) — su estado nunca se pone a true. PanelControlWindow.svelte:636
delete Stores triviales fusionables: 6 archivos (botoneraStore, projectStore, uiStore, videoStore, floatingStore, videoRefStore) = solo createSyncedStore/writable. Un stores.ts. src/lib/stores/videoRefStore.ts:3
delete Wrappers muertos saveButtons, saveDetalleDefs, deleteBotoneraPersist. persistence.ts:98-108
shrink Efecto get_detalle_defs duplicado 5× (~20 líneas). EventosWindow.svelte:25
shrink selectedEventIds re-implementa createSyncedStore (~20 líneas). eventStore.ts:10
shrink codeCounts/prevCodeKeys/favoriteCount duplicados (~20 líneas). PanelControlWindow.svelte:273
delete ~25 líneas muertas: isClosing, DrawingAnnotation, timelineMarkers, laneCodes, TagButton.sort_order, imports sin uso (filteredEvents, save). windowMonitor.ts:58, types/index.ts:29,92
stdlib url_encode/url_decode manuales → crate percent-encoding (ya en el árbol de deps). lib.rs:165, videoserver.rs:60
shrink 5 loops prepare→query_map→for…push → .collect::<Result<Vec<_>,_>>()?. database.rs:392,433,490,518,562
delete tauri-plugin-log y tauri-plugin-shell — sin un solo log::/uso de shell en todo el crate. Cargo.toml:21,23,25; lib.rs:186,194
shrink formatTime copiado 5×, codeFilters 4×, detalleSummary 2×, geometría de ventanas 3× (~45 líneas). Timeline.svelte:23, ExportWindow.svelte:14, EventListPanel.svelte:78, windowMonitor.ts:24
delete 3 assets sin referencia: ICONO.png, simbolo.png, logo.png. src/lib/assets
native Suscripciones manuales al DOM del <video> → runes de Svelte 5 ($effect, bind:). VideoPlayer.svelte:20
shrink shrink app.css:3 @source not "../t.txt" redundante (subsumido por ../*.txt); main.ts:9 export default muerto; VideoServer._running muerto; Utc::now() duplicado → helper. app.css:3, main.ts:9, videoserver.rs:10, database.rs:303
Net
net: ~-1400 líneas, -15 archivos, -3 dependencias posibles.
Sin contar el caveat del asset protocol (si se conserva videoserver.rs, baja a ~-1200 líneas). Nada de esto es correctitud: el mayor riesgo de cut es el reemplazo del servidor de vídeo. ¿Aplico algo?