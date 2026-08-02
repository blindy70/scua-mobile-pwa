# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Primary users are futsal/football video analysts — technical staff who tag match
footage of their own or rival teams and turn events into clips and reports for
coaches and players. The tool is positioned sport-agnostic, but its first and
current users are futsal and football analysts.

## Product Purpose

SCUA is a desktop application for tagging and analyzing sports competition
video. An analyst creates a project around a match video, tags moments with a
configurable "botonera" (button/event palette with hotkeys, codes, and subtags),
trims and annotates clips, filters and favorites events, and exports tagged
clips or JSON data. Success is fast, reliable tagging with zero data loss and
exportable results.

## Positioning

A local, offline analyzer: video playback, event tagging, drawing annotation,
and ffmpeg clip export all happen on the analyst's own machine with no cloud
dependency and no per-clip wait. A hotkey-driven tagging workflow plus a
multi-window layout keeps video, event list, control panel, and button palette
visible simultaneously. Planned YOLO auto-tracking would extend this with
automatic player/ball detection.

## Operating Context

- Analysts create a "proyecto" per match (name, optional season, comments) and
  select a local video file (mp4/avi/mov/mkv/webm/m4v).
- The analysis screen opens four synchronized OS windows — Visor (video +
  drawing overlay), Eventos (event list), Botonera (floating button palette),
  Panel de control (timeline + export) — kept in sync via Tauri events.
- Tagging is hotkey/mouse driven: buttons with codes, colors, and subtags;
  auto/manual/etiqueta modes; pre/post seconds; timeline edge-drag resizes
  event boundaries.
- Annotations use pen/line/arrow/circle/rectangle/text/spotlight/highlighter/
  polygon/angle tools over the video.
- Exports: clip batches and merged clips via bundled ffmpeg; JSON
  project/botonera import-export.
- On startup SCUA offers to reopen the last project. UI language is Spanish.

## Capabilities and Constraints

- Offline-first desktop app: Tauri v2, Svelte 5 + TS + Vite + Tailwind CSS 4
  frontend, Rust backend.
- SQLite storage with WAL, transactions, integrity-check and backup restore,
  single-instance guard, and a per-window save queue with retries and a visible
  error badge.
- Bundled ffmpeg binaries for probing, cutting, merging, and overlay rendering;
  local HTTP video server for playback.
- No network/cloud dependency. Auto-updater, code signing, and
  licensing/activation are planned but not yet shipped.
- Auto-tracking module (YOLO): impact/UX analysis exists; not implemented.

## Brand Commitments

- Product name "SCUA" (Sports Competition Unit Analyzer), identifier
  com.scua.app, current version 0.1.2.
- Spanish UI copy confirmed. In-app tagline "Sports Competition Unit Analyzer"
  and description "Aplicación para etiquetado y análisis de video deportivo".
- Logo assets on hand: logo CALIDAD.png (used in-app), logo.png, ICONO.png,
  simbolo.png, SCUA.png.
- No binding visual direction beyond the existing incumbent implementation.

## Evidence on Hand

- Working codebase (src/, src-tauri/).
- Planning docs: plan-produccion.md (production/commercial roadmap),
  plan-autotracking.md (YOLO analysis), PLAN-ROBUSTEZ-DATOS.md (executed
  robustness plan), ESCENARIOS-PERDIDA-DATOS.md, docs/multi-window-plan.md
  (executed 4-window plan).
- Assets: logo files, SCUA.pptx, Plan.docx, LICENSE.
- No real testimonials, customers, benchmarks, or pricing exist; these must not
  be fabricated.

## Product Principles

1. Local-first: footage and analysis stay on the analyst's machine.
2. Tagging speed is the core job: hotkey-driven capture with minimal friction.
3. Data loss is unacceptable: persistence is transactional, backed up, and
   failure-visible.
4. Analyst focus: multi-window layout keeps video, events, controls, and
   buttons visible at once.
5. Sport-agnostic mechanics with a futsal/football-friendly default flow.
