Critique — SCUA analysis surface
Provenance: dual-agent (design review ses_…A + deterministic detector scan ses_…B). Method: isolate assessments → synthesize → snapshot persisted → polish reads it as its fix backlog. Target: src/App.svelte — the embedded analysis workspace and its 4-window rack.
Design Health Score — 18/40 (Poor)
#	Heuristic
1	Visibility of System Status
2	Match System / Real World
3	User Control and Freedom
4	Consistency and Standards
5	Error Prevention
6	Recognition Rather Than Recall
7	Flexibility and Efficiency
8	Aesthetic and Minimalist Design
9	Error Recovery
10	Help and Documentation
Design Specificity Verdict
LLM (A): Partially grounded. The genuinely product-native moments are the ZonedButton botonera (code-color rectangles, zone grids, scrim headers, mono hotkeys, recording ping), the code-color propagation from chip → dot → bar → fill, and the 4-window rack topology — real "matchday control room" DNA. Everything else (Home, ProjectManager, ButtonManager, menus, modals) is a generic Tailwind admin interchangeable with any tool. Missed character: no nod to a pitch, scoreboard, or match clock anywhere. DESIGN.md is aspirational — the code uses ad-hoc Tailwind palette classes (green-600, red-700, purple-700, blue-400) where DESIGN.md defines semantic tokens that don't exist in app.css.
Detector (B): 24 findings, 8 files — design-system-font-size (19), design-system-color (4), design-system-radius (1). The scan caught what A missed: the micro-type is denser than documented (rows at 8–9px where the frontmatter's micro role is 10px) — the committed density is real, the system record understates it. 2 color findings are false positives (runtime data defaults, not styles): ButtonConfigurator.svelte:17 #3b82f6 and DrawingOverlay.svelte:400 #ffff00; VisorWindow.svelte:199 #e81123 is a real off-system red. Note: design-system-* findings carry severity: advisory but not the advisory flag, so they drive exit 2 — a labeling discrepancy, not a signal change.
Overlays: skipped — this environment has no browser automation for live-server injection, so the visual-overlay pass (H tag) couldn't run.
Overall Impression
Robust engineering, thin interaction polish. The data-loss posture (queued persistence, visible SaveErrorBadge, flush-on-quit) is the right priority and done well; the botonera is genuinely product-native. But the surface is a strong system wrapped in a generic admin shell that duplicates the analysis workspace, reopens windows the user closes, and ships "Ayuda pendiente de definir" to paying analysts. The single biggest opportunity: decide whether analysis lives in the embedded workspace or the 4-window rack — one canonical surface, one filter set, one export.
What's Working
1. Code-color truth is honored. The same botonera color flows into list dot, timeline bar, filter chip, and active-event fill — one scan language across surfaces.
2. The botonera button is product-native. Zone grids, scrim headers, centered badge, mono hotkeys, recording ping — the only element that couldn't be lifted into another product.
3. Data-loss posture is visible. Retrying save queue + fixed SaveErrorBadge + flush-on-quit — the zero-data-loss principle is real and is the correct Operate-mode priority.
Priority Issues
 1. P0 Dual analysis surfaces. Main window embeds a full analysis workspace and the panel-control window mounts the same Timeline; after restore two <video> elements decode the same file. Two filters, two exports. Analysts can't tell which is canonical. → $impeccable shape
 2. P0 Windows reopen themselves. windowMonitor.ts:86-120 polls every 3s and re-creates any sibling window the user closed, no opt-out. → $impeccable harden
 3. P1 Help is a stub shipped to users. "Ayuda pendiente de definir." The product's own onboarding (4-window spawn, hotkeys, right-click delete) is invisible. → $impeccable onboard
 4. P1 13 unlabeled drawing tools that hijack the keyboard. DrawingOverlay.svelte global keydown switches tools on p/h/l/a and steals Ctrl+Z/Backspace even while typing in a comment field — no input guard. → $impeccable distill
 5. P1 The declared typography system is not implemented. app.css:35 sets Oswald globally so 8–10px data rows are condensed — violating the Scoreboard Over Telemetry rule. Content-dim at 8–9px is hard to read. → $impeccable typeset
 6. P1 Hidden destructive + mixed selection semantics. Timeline bars delete on oncontextmenu with zero affordance; group select uses ☐/☑, row select ○/●, DESIGN.md's blue-check glyphs don't exist; selected rows share the hover fill. → $impeccable clarify
 7. P2 Timeline unusable at default zoom. At 1x on a real match, events are <4px and ruler labels collide; only a 64px slider. → $impeccable layout
 8. P2 Filter counts lie and chips disagree with lanes. codeCounts derives from unfiltered $events; chips show code, lanes show label. → $impeccable audit
 9. P2 Accessibility surface. No dialog roles/focus traps/ESC; menus mouse-only; coral/green white-text buttons fail AA; icon-only buttons rely on title. → $impeccable harden
10. P3 Small inconsistencies. v0.1.1 vs 0.1.2; dead ButtonConfigurator.svelte; faked new MouseEvent('click'); logo CALIDAD.png; English drawing tooltips. → $impeccable polish
Persona Red Flags
Alex (power user): core flow (select batch → export → clear) is pointer-only and invisible — selection is a 9px ○/● dot with no count until Export opens. Timeline shift+click select and right-click delete are undocumented and unrecoverable (no undo). WindowMonitor destroys his desk layout 3s after he closes a panel. Scrubbing risks deleting an event he just tagged.
Jordan (first-timer): clicks Análisis → a 1280×280 panel-control window pops at the bottom, then four windows spawn; if a project was restored the main window also shows analysis. Two identical timelines, no explanation of the rack, Help says help is pending.
Sam (accessibility): 8–10px content-dim metadata (~2.5:1); "Guardar" white-on-coral (~3.2:1); 13 glyph/emoji-only tools with no text labels; modals without dialog semantics, focus trap, or ESC; keyboard-only is impossible.
Minor Observations
- "✓ Guardado" pulse shows only for menu-Save, not the header Guardar.
- Header clusters red "+ Nuevo", coral "Guardar", red "Eliminar" in one adjacent strip — a misclick funnel.
- EventListPanel popovers anchor right-0 top-full and overflow the 320px Eventos window on long subtag lists.
- selectBotonera confirm text is alarming ("dejarán de verse") and fires every switch; no "don't ask again".
- EventosWindow vs main analysis render EventListPanel at different widths (320 vs 220).
- 4-window defaults place Botonera overlapping Eventos/Visor; on 720p the panel-control window (y:740) is off-screen.
- DrawingOverlay duplicates a timeline (its own stroke-time bar) — two timelines with different zoom models.
Trend
First run for this target — no trend yet. Snapshot: .impeccable/critique/2026-08-02T06-42-46Z__src-app-svelte.md. Future polish/critique runs will compare against this baseline.
Questions to Consider:
- If one analyst watches one video at a time, why render the analysis workspace twice (embedded + rack)? What if the main window were only a launcher/manager?
- What if the timeline were the primary surface with the video docked to it — one scrubbing lane carrying events, playhead, drawing layers, and hotkeys — instead of a video page with a timeline strip?
- Is the 4-window rack a required topology or a preference? Should layouts save/restore per analyst or per match, like a control room remembers its rig?
- If hotkeys are the core job, why are selection, deletion, and filtering still pointer-only — and why does a drawing tool steal Ctrl+Z from the text fields the analyst types in?