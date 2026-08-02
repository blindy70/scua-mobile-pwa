---
name: SCUA
description: Matchday control room for tagging and analyzing sports video
colors:
  signal-red: "#A61D21"
  signal-red-hover: "#C4292E"
  signal-red-dark: "#8B181C"
  signal-red-darker: "#7A1418"
  pitch-coral: "#F2553B"
  pitch-coral-hover: "#D94A33"
  success-green: "#16a34a"
  success-green-hover: "#22c55e"
  danger-red: "#b91c1c"
  danger-red-hover: "#dc2626"
  favorite-amber: "#f59e0b"
  subtag-purple: "#8b5cf6"
  subtag-purple-deep: "#7e22e8"
  selection-blue: "#60a5fa"
  drawing-orange: "#c2410c"
  control-panel: "#F9FAFB"
  panel-white: "#FFFFFF"
  panel-raised: "#F3F4F6"
  panel-hover: "#E5E7EB"
  video-stage: "#000000"
  content: "#243343"
  content-secondary: "#374151"
  content-muted: "#6B7280"
  content-dim: "#9CA3AF"
  content-inverse: "#FFFFFF"
  border: "#D1D5DB"
  border-light: "#E5E7EB"
typography:
  display:
    fontFamily: "Oswald, Inter, system-ui, sans-serif"
    fontSize: "18px"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.01em"
  title:
    fontFamily: "Oswald, Inter, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 600
    lineHeight: "20px"
  body:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: "20px"
  label:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 500
    letterSpacing: "0.05em"
    textTransform: "uppercase"
  micro:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "10px"
    fontWeight: 400
    lineHeight: 1.3
rounded:
  sm: "2px"
  md: "6px"
  lg: "8px"
  xl: "12px"
  2xl: "16px"
  full: "9999px"
spacing:
  "0.5": "2px"
  "1": "4px"
  "1.5": "6px"
  "2": "8px"
  "3": "12px"
  "4": "16px"
  "6": "24px"
  "8": "32px"
components:
  button-primary:
    backgroundColor: "{colors.signal-red}"
    textColor: "{colors.content-inverse}"
    typography: "{typography.title}"
    rounded: "{rounded.lg}"
    padding: "6px 12px"
  button-primary-hover:
    backgroundColor: "{colors.signal-red-hover}"
  button-primary-active:
    backgroundColor: "{colors.signal-red-dark}"
  button-secondary:
    backgroundColor: "{colors.panel-raised}"
    textColor: "{colors.content}"
    typography: "{typography.title}"
    rounded: "{rounded.lg}"
    padding: "6px 12px"
  button-secondary-hover:
    backgroundColor: "{colors.panel-hover}"
  button-danger:
    backgroundColor: "{colors.danger-red}"
    textColor: "{colors.content-inverse}"
    typography: "{typography.title}"
    rounded: "{rounded.lg}"
    padding: "6px 12px"
  button-danger-hover:
    backgroundColor: "{colors.danger-red-hover}"
  button-success:
    backgroundColor: "{colors.success-green}"
    textColor: "{colors.content-inverse}"
    typography: "{typography.title}"
    rounded: "{rounded.lg}"
    padding: "6px 12px"
  button-success-hover:
    backgroundColor: "{colors.success-green-hover}"
  input:
    backgroundColor: "{colors.panel-raised}"
    textColor: "{colors.content}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
  dialog:
    backgroundColor: "{colors.panel-white}"
    rounded: "{rounded.xl}"
    padding: "24px"
  card:
    backgroundColor: "{colors.control-panel}"
    rounded: "{rounded.xl}"
  chip:
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: "2px 8px"
  botonera-button:
    backgroundColor: "{colors.signal-red}"
    textColor: "{colors.content-inverse}"
    typography: "{typography.display}"
    rounded: "{rounded.lg}"
---

# Design System: SCUA

## Overview

**Creative North Star: "The Matchday Control Room"**

SCUA presents as a broadcast control room for match analysis, not an app. On the analyst's desk sit four windows like racked units: the **Visor** — a black video stage — the **Eventos** list of dense, scrolling tagged moments, the floating **Botonera** — the tag console whose buttons glow in per-code colors like coded marker lights — and the **Panel de control**, the mixer strip holding the master timeline and export. Red is the signal color of the room: it means *primary action* and *live/recording*. Everything else sits on light, layered instrument panels in cool gray-blue ink.

Density is a feature, not a compromise. Event rows are set in micro-type (8–12px) because scanning a full match's worth of tags is the analyst's job; every row is a read-at-a-glance instrument line. There are no gradients, no ambient chrome, no decorative color. Each control answers with an immediate color-fill state change — press it, and it flips like a key on a console.

**Key Characteristics:**
- Light, layered instrument surfaces around a black video stage
- Signal Red and Pitch Coral as the only chromatic action voices
- Condensed Oswald "scoreboard" voice over system-ui data type
- Pro-tool density: micro-type (8–12px) data rows with 4px rhythm
- Flat at rest; shadows only on floating layers (menus, dialogs, botonera buttons over video)
- Event colors are code colors, propagated from chip to dot to bar to selected fill

## Colors

Signal & Pitch Red. A deep match-day red leads; a coral "pitch" accent backs it up. Neutrals are cool grays with a blue-ink cast, and the video stage is the only true black.

### Primary
- **Signal Red** (#A61D21): primary action fills, the active tab, playhead and range thumbs, and confirmation borders. Red is the "on" state of the console.
- **Signal Red Hover** (#C4292E): primary button hover; the fill lightens as the cursor arrives.
- **Signal Red Dark** (#8B181C): pressed/active states, the active-row ring, and the drawing-mode close action.
- **Signal Red Deeper** (#7A1418): the deepest pressed/tab-active fill.

### Secondary
- **Pitch Coral** (#F2553B): the secondary action voice (e.g. Guardar) and hot/urgent accents.
- **Pitch Coral Hover** (#D94A33): coral hover fill.

### Tertiary — Semantic Signals
- **Success Green** (#16a34a): save/export/confirm positive actions; hover lifts to #22c55e.
- **Danger Red** (#b91c1c): destructive actions (Eliminar) and the recording overlay tint; hover #dc2626.
- **Favorite Amber** (#f59e0b): the favorites filter and ★ marks.
- **Subtag Purple** (#8b5cf6): subtag filters, tag values, and the ETIQUETAS group; deep variant #7e22e8.
- **Selection Blue** (#60a5fa): export-selection check glyphs.
- **Drawing Orange** (#c2410c): the drawing tool's primary action.

### Neutral
- **Control Panel** (#F9FAFB): the app and home background and timeline body.
- **Panel White** (#FFFFFF): elevated containers — the event list panel, dialogs, and popovers.
- **Panel Raised** (#F3F4F6): input fills, inactive chips, secondary buttons, hover base.
- **Panel Hover** (#E5E7EB): hover fills and light dividers.
- **Video Stage** (#000000): the playback and drawing canvas — the only true black.
- **Content Ink** (#243343): primary text, an ink with a blue cast.
- **Content Secondary** (#374151): secondary text.
- **Content Muted** (#6B7280): muted text and placeholders.
- **Content Dim** (#9CA3AF): disabled text, timestamps at rest, and icons.
- **Content Inverse** (#FFFFFF): text on colored fills.
- **Border** (#D1D5DB): control and menu borders.
- **Border Light** (#E5E7EB): hairline dividers within panels.

### Named Rules
**The Signal Rule.** Signal Red has exactly two jobs: primary action and live/recording state. It never decorates — if it is red, it does something.

**The Code-Color Truth Rule.** An event's color is its botonera code color. Chips, list dots, timeline bars, and selected fills all render that same value; never invent a separate color for the same code.

## Typography

**Display Font:** Oswald (weights 400, 700; self-hosted) with Inter, system-ui, sans-serif fallbacks.
**Body Font:** Inter (when present), falling back to system-ui, sans-serif.
**Label/Mono:** system-ui for labels; ui-monospace (`font-mono`) for hotkeys and numeric digits.

**Character:** Oswald's condensed geometry is the interface voice — headings, buttons, codes, and the logo read like scoreboard graphics. System-ui carries the dense data where legibility at 8–12px matters most. The pairing is "scoreboard over telemetry."

### Hierarchy
- **Display** (Oswald 700, 18px, 1.2): dialog titles, the "SCUA" brand, section headers, and large botonera codes.
- **Title** (Oswald 600, 14px, 20px): buttons, tab labels, and list-group headers.
- **Body** (system-ui 400, 14px, 20px): inputs, menu items, card descriptions.
- **Label** (system-ui 500, 10–11px, uppercase, ~0.05em tracking): panel section headers ("EVENTOS", "ETIQUETAS"), subtag names, field labels.
- **Micro** (system-ui 400, 8–10px, 1.3): event rows, timestamps, counts, and tiny affordances.
- **Mono** (ui-monospace, 6–10px, opacity ≤ 0.8): hotkey keys, zone hotkeys, mode glyphs.

### Named Rules
**The Scoreboard Over Telemetry Rule.** Oswald is for what the analyst reads as headline; system-ui is for what they scan as data. Never set a data cell in Oswald.

## Layout

Multi-window rack. Analysis is four OS windows on the analyst's desk, not one tabbed screen: the **Visor** (video stage with a custom title bar), **Eventos** (left list), **Botonera** (floating tag console), and **Panel de control** (bottom mixer strip with the master timeline and export). Defaults are laid out for 1920×1080 and scale proportionally for 1280×800.

Inside the panel, resizable splitters divide a two-axis layout: the event-list column (width default 220px, draggable 0–600px) and the bottom timeline row (height default 180px). The timeline is a lane grid — one horizontal lane per code, a ruler with a draggable playhead on top, and the filter-chip bar in the header. Density follows a 4px base scale: rows at 4px vertical padding, controls at 32px height, dialogs at 24px padding. Panels run full-bleed with no page margins.

## Elevation & Depth

Layered-flat. Hierarchy is carried by tonal steps — Control Panel → Panel White → Panel Raised → Panel Hover — not by shadows. Shadows exist only on floating or override layers: the botonera buttons hovering over the black video stage, dropdown menus, popovers, and modal dialogs. The video stage recedes in black; light panels float on it.

### Shadow Vocabulary
- **shadow-sm** (`0 1px 2px rgb(0 0 0 / 0.05)`): inline code headers on botonera buttons.
- **shadow-md** (`0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)`): botonera tag buttons floating over video.
- **shadow-lg** (`0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`): subtag/comment/change-code popovers.
- **shadow-xl** (`0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)`): dropdown menus.
- **shadow-2xl** (`0 25px 50px -12px rgb(0 0 0 / 0.25)`): modal dialogs.

### Named Rules
**The Flat-By-Default Rule.** Surfaces are flat at rest. A shadow means "floating above the stage," and it appears on menus, dialogs, popovers, and botonera buttons only.

## Shapes

Crisp rectangles with gentle corners. Radius scale: controls at 8px (`rounded-lg`), floating containers and dialogs at 12px (`rounded-xl`), home cards at 16px (`rounded-2xl`), small icon buttons at 6px (`rounded-md`), menus at 4px (`rounded`), pills at 9999px (`rounded-full`, reserved for chips, filters, and hotkey dots), and timeline event bars at 2px (`rounded-sm`). Borders are 1px: Border on inputs and menus, Border Light hairlines on internal dividers. Botonera zone grids use 1px translucent white separators (`rgba(255,255,255,0.28)`) and dark scrim headers (`rgba(0,0,0,0.32)`).

## Components

### Buttons
- **Shape:** rounded-lg (8px).
- **Primary:** Signal Red fill, Content Inverse text, Oswald 600, padding 6px 12px (full-width variants 8px vertical). Hover → Signal Red Hover; active/pressed → Signal Red Dark; disabled → Panel Raised fill with Content Dim text.
- **Success:** Success Green fill for save/export/confirm actions; hover → lighter green.
- **Danger:** Danger Red fill for destructive actions; hover → red-600.
- **Secondary / Ghost:** Panel Raised fill, Content text; hover → Panel Hover. Borderless by default.
- **Feedback:** immediate color-fill; `transition-colors` 150ms. Standard controls do not scale or translate on hover.

### Chips (filter pills)
- **Style:** rounded-full (9999px), 2px border in the code color; text set in the code color at 12px; a 10px muted count digit beside the label.
- **State:** unselected = transparent fill with colored text and border; selected = filled with the code color, white text, and a soft glow (`0 0 8px <color>88`). The favorites pill uses Favorite Amber; active subtag filter pills use Subtag Purple.

### Cards / Containers
- **Corner Style:** rounded-xl (12px) for dialogs and panel containers; home cards rounded-2xl (16px).
- **Background:** Panel White for dialogs and popovers; Control Panel for tappable home cards.
- **Shadow Strategy:** shadow-2xl on dialogs, shadow-xl on menus (see Elevation).
- **Border:** dialogs and menus carry a 1px Border; home cards use Border Light and shift to Signal Red on hover.
- **Internal Padding:** p-6 (24px) dialogs, p-4 (16px) list cards, p-3 (12px) toolbars.

### Inputs / Fields
- **Style:** Panel Raised fill, 1px Border stroke, rounded-lg (8px), padding 8px 12px, Content text at 14px system-ui.
- **Focus:** white fill, Signal Red Dark border, soft red ring (`outline: 2px rgba(139,24,28,0.25)`). Placeholder text is Content Dim.
- **Error / Disabled:** error messages in red-400 beneath the field; disabled fields are Panel Raised with Content Dim text.

### Navigation
- **Menu bar:** a window-top strip on Panel White with a 1px Border Light bottom edge; menu items at 14px with Panel Raised hover; dropdowns are shadow-xl menus at 4px radius.
- **Tabs (Timeline / Botonera / Dibujo):** 12px labels; the active tab is a Signal Red Dark fill with white text; inactive tabs are Content Muted with Content on hover.
- **Project selector:** a Border-stroked select styled with the input treatment.

### Signature Components
- **The Botonera (tag console):** a floating window of colored tag buttons, each a rectangle in its code color (rounded-lg, shadow-md), bold white Oswald code, a mono hotkey in the corner, and a mode glyph top-right (▶ auto, ▮▮ manual, ⚑ etiqueta). Subtagged buttons render a zone grid with translucent white separators, a dark scrim header, and a centered circular badge (rounded-full) for the bare code. Recording state: a full red overlay (red-500/40) with a white ping dot.
- **The Event List:** dense rows with a code-color lane dot, 10px code · time meta, and micro affordances (favorite ★, comment, subtag, change-code). The active row is a 1px inset Signal Red Dark ring on a 10% red tint; rows selected for export get a Panel Raised fill with blue check glyphs.
- **The Timeline:** a dark ruler with a draggable playhead and per-code lanes of rounded-sm event bars in the code color (80% opacity, full on hover), with the filter-chip bar above.
- **The Drawing Overlay:** floating Panel White/90 toolbars (rounded-lg, 6px padding) with 32px icon buttons; destructive actions in Danger Red and the confirm action in Success Green.

## Do's and Don'ts

### Do:
- **Do** set the interface voice in Oswald (700/400) and the data voice in system-ui; keep data cells in system-ui.
- **Do** reserve Signal Red for primary action and live/recording states only.
- **Do** propagate each event's code color to its chip, list dot, timeline bar, and selected fill.
- **Do** keep the video stage pure black behind playback and drawing.
- **Do** keep rows dense: 8–12px micro-type with 4px vertical padding; scanning speed outranks whitespace.
- **Do** use tonal surface steps for hierarchy and shadows only on floating layers.
- **Do** give every control an immediate 150ms color-fill state change.
- **Do** render hotkeys in mono, small, and low-opacity.

### Don't:
- **Don't** add fonts beyond Oswald and system-ui (Inter optional); no new families.
- **Don't** use gradients, glows (the selected-chip glow excepted), or drop shadows on flat surfaces.
- **Don't** round controls past 8px (pills excepted) or containers past 16px.
- **Don't** enlarge the event-list micro-type or add air between rows.
- **Don't** use red or coral decoratively — they mean action or live state.
- **Don't** invent a color for a code that isn't its botonera color.
