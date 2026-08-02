# Auto Tracking con YOLO — Análisis de Impacto

## Visión general

Nueva herramienta principal (4º módulo junto a Análisis, Proyectos, Botoneras) que permite detectar y seguir jugadores/balón en videos de futsal usando YOLO + tracker de objetos.

---

## Consumo de recursos

| Recurso | Uso estimado | Detalle |
|---------|-------------|---------|
| **Disco** (modelo) | 6–80 MB adicionales | YOLOv11n (6MB) a YOLOv11x (80MB). Recomendado: `yolo11n.onnx` (~6 MB) + ORT lib (~60 MB) = **~70 MB total** |
| **RAM** (análisis) | 400–800 MB extra | Modelo en memoria (200–500 MB), buffers de frames (50–100 MB), estado del tracker (10–100 MB), caché de resultados |
| **RAM** (solo visualización) | 30–100 MB extra | Resultados precargados desde SQLite, sin modelo en RAM si ya se liberó |
| **CPU** (análisis) | 1 núcleo al 100% ~20–50ms/frame | YOLOv8n en CPU moderna. Para partido de 40 min procesando 1 de cada 5 fotogramas: **~3–6 min de cómputo batch** |
| **CPU** (reproducción) | Casi 0 | Los tracks ya están calculados, solo interpolación lineal (microsegundos) |
| **GPU** (si disponible) | 3–8ms/frame → tiempo real | CUDA/DirectML. Acelera el análisis de 6 min a **~30 segundos** |
| **Batería** (portátil) | Alto durante análisis | Uso prolongado (>5 min) al 100% CPU en portátil sin carga. No recomendable hacer análisis en batería |
| **Batería** (visualización) | Impacto mínimo | Solo canvas overlay con posiciones precalculadas |

---

## Agilidad de uso (UX)

### Flujo propuesto

```
1. Usuario abre "Auto Tracking"
2. Selecciona o arrastra un video
3. Presiona "Analizar partido"
4. Barra de progreso mientras se procesa en segundo plano
   └─ ~3-6 min para un partido de futsal (40 min reales)
5. Resultados disponibles: jugadores detectados con sus tracks
6. Usuario puede:
   └─ Hacer clic en un jugador para ver su trayectoria
   └─ Ver estadísticas (distancia, velocidad, mapa de calor)
   └─ Exportar datos
```

### Tiempos de respuesta

| Acción | Tiempo esperado | UX |
|--------|----------------|-----|
| Abrir herramienta | Instantáneo | ✅ Sin penalización |
| Cargar modelo (1ª vez) | 2–5 segundos | ⚠️ Mostrar spinner "Inicializando motor de tracking" |
| Cargar resultados pre-analizados | <1 segundo | ✅ Si el video ya fue procesado antes |
| Analizar video completo | 3–6 min por partido | ⏳ Barra de progreso, no bloquea UI (fondo) |
| Click en jugador para ver track | <100ms | ✅ Resultados ya cacheados |
| Generar mapa de calor | 1–3 segundos | ✅ Cálculo ligero sobre datos precomputados |

### Cuello de botella principal

El **análisis batch** (~3-6 min) es el único momento de carga pesada. Durante ese tiempo:
- La app sigue respondiendo (async en Rust)
- El usuario puede navegar a otras pantallas
- Al terminar, notificación + resultados disponibles

---

## Comparativa con herramientas similares

| Herramienta | Enfoque | Tiempo análisis (40min video) | GPU | Requisitos mínimos |
|------------|---------|-------------------------------|-----|-------------------|
| **Longomatch** | Batch offline | ~10-15 min | Opcional (OpenCL) | 4GB RAM, CPU moderno |
| **NacSport** | Batch + streaming | Depende del módulo | Sí | 8GB RAM, GPU recomendada |
| **Once Sport** | Cloud/server-side | Instantáneo (server) | Server-side | Navegador web |
| **SCUA (propuesta)** | Batch offline + caché | **~3-6 min** (CPU), ~30s (GPU) | Opcional (CUDA/DirectML) | **6GB RAM, CPU 4+ núcleos** |

---

## Requisitos mínimos de hardware

| | Mínimo para funcionar | Recomendado |
|--|---------------------|-------------|
| **CPU** | 4 núcleos, 2.5 GHz | 6+ núcleos, 3.0+ GHz |
| **RAM** | 8 GB total | 16 GB total |
| **GPU** | No necesaria | NVIDIA GTX 1060+ / AMD RX 580+ (CUDA/DirectML) |
| **Disco** | 200 MB libres + modelo | SSD |
| **SO** | Windows 10 / macOS 11 / Ubuntu 20.04 | Same |

---

## Estrategias para minimizar impacto

1. **Caché persistente**: Resultados guardados en SQLite → solo se analiza una vez por video
2. **Detección selectiva**: no analizar frames sin movimiento (skip usando scene detection de FFmpeg)
3. **Modelo progresivo**: empezar con YOLOv8n (rápido, 6MB), ofrecer opción de descargar modelo más preciso
4. **Análisis en segundo plano**: hilo Rust separado, comunicación por eventos Tauri, UI nunca bloqueada
5. **Liberación de recursos**: descargar modelo de RAM tras el análisis, solo mantener resultados ligeros
