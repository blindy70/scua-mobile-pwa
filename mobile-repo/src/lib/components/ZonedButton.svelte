<script lang="ts">
  import type { DetalleDef, TagButton } from '../types'
  import { computeZoneGrid, parseZoneNames } from '../utils/detalleZones'

  let { btn, detalleDefs, x, y, w, h, recording, onTag, showLabel = false }: {
    btn: TagButton
    detalleDefs: DetalleDef[]
    x: number
    y: number
    w: number
    h: number
    recording: boolean
    onTag: (btn: TagButton, detalleValues?: Record<string, string>) => void
    showLabel?: boolean
  } = $props()

  let grid = $derived(computeZoneGrid(btn, detalleDefs))
  let zoneNames = $derived(parseZoneNames(btn.detalle_zone_names))
  let zoneAtajos = $derived(parseZoneNames(btn.detalle_atajos))

  let badge = $derived(Math.max(16, Math.min(w, h) * 0.32))
  let badgeFont = $derived(Math.max(5, Math.min(badge * 0.22, w * 0.18)))
  let hf = $derived(grid && grid.hasHeader ? 0.18 : 0)
  let nf = $derived(grid && !grid.hasHeader ? 0.22 : 0)
  let cellArea = $derived(grid ? 1 - hf - nf : 1)
  let cellTop = $derived(grid ? hf + nf : 0)
  let zoneFont = $derived(grid ? Math.max(4, Math.min(w / grid.cols, h * cellArea / Math.max(1, grid.rows)) * 0.28) : 0)
  let hdrFont = $derived(grid && hf > 0 ? Math.max(4, Math.min(h * hf * 0.42, w / Math.max(1, grid.cols) * 0.28)) : 0)
  let baseFont = $derived(Math.max(9, Math.min(22 * Math.min(1, Math.min(w, h) / 80), w * 0.28, h * 0.28)))
  let topFont = $derived(Math.max(9, Math.min(baseFont + 2, nf * h * 0.55, w * 0.26)))
  let kbdFont = $derived(Math.max(4, Math.min(7 * Math.min(1, Math.min(w, h) / 80), w * 0.12)))
</script>

{#if grid}
  <div
    class="absolute rounded-lg text-content-inverse font-bold shadow-md overflow-hidden select-none"
    style="background-color:{btn.color};left:{x}px;top:{y}px;width:{w}px;height:{h}px"
  >
    {#if grid.hasHeader}
      <div
        class="absolute inset-x-0 top-0 flex"
        style="height:{hf * 100}%;background:rgba(0,0,0,0.32);border-bottom:1px solid rgba(255,255,255,0.25)"
      >
        {#each grid.colLabels as lbl}
          <div
            class="flex-1 flex items-center justify-center overflow-hidden px-0.5 leading-tight"
            style="font-size:{hdrFont}px;text-shadow:0 1px 2px rgba(0,0,0,0.6)"
            title={lbl}
          ><span class="truncate" style="min-width:0;max-width:100%">{lbl}</span></div>
        {/each}
      </div>
    {/if}
    {#if grid.hasHeader}
      {#each Array.from({ length: grid.rows }) as _, r}
        {@const rowCells = grid.cells.filter((c) => c.row === r)}
        {@const rowDisplays = rowCells.map((c) => zoneNames[c.key] || c.display)}
        {@const rowLabel = rowDisplays.every((d) => d === rowDisplays[0]) ? rowDisplays[0] : null}
        {#if rowLabel !== null}
          <div
            class="absolute inset-x-0 pointer-events-none flex items-center justify-center overflow-hidden px-1 leading-tight"
            style="top:{(hf + (r * cellArea) / grid.rows) * 100}%;height:{(cellArea / grid.rows) * 100}%;font-size:{zoneFont}px;text-shadow:0 1px 2px rgba(0,0,0,0.6)"
            title={rowLabel}
          ><span class="truncate" style="min-width:0;max-width:100%">{rowLabel}</span></div>
        {/if}
        {#each rowCells as cell}
          <button
            type="button"
            onclick={() => onTag(btn, cell.values)}
            title={cell.label}
            class="absolute flex items-center justify-center text-center leading-tight px-0.5 truncate hover:bg-white/20 transition-colors cursor-pointer font-semibold"
            style="left:{cell.col * 100 / grid.cols}%;top:{(hf + (cell.row * cellArea) / grid.rows) * 100}%;width:{100 / grid.cols}%;height:{(cellArea / grid.rows) * 100}%;font-size:{zoneFont}px;border-right:{cell.col === grid.cols - 1 ? 'none' : '1px solid rgba(255,255,255,0.28)'};border-bottom:{cell.row === grid.rows - 1 ? 'none' : '1px solid rgba(255,255,255,0.28)'}"
          >
            {#if rowLabel === null}
              <span class="truncate" style="text-shadow:0 1px 2px rgba(0,0,0,0.6)">{zoneNames[cell.key] || cell.display}</span>
            {/if}
            {#if zoneAtajos[cell.key]}
              <span class="absolute top-0 left-0.5 opacity-80 font-mono leading-none pointer-events-none" style="font-size:{kbdFont}px">{zoneAtajos[cell.key]}</span>
            {/if}
          </button>
        {/each}
      {/each}
    {:else}
      <button
        type="button"
        onclick={() => onTag(btn)}
        title={`${btn.label || btn.code} (sin detalle)`}
        class="absolute inset-x-0 top-0 flex items-center justify-center overflow-hidden px-1 leading-tight shadow-sm cursor-pointer hover:bg-white/15 transition-colors border-b border-white/25"
        style="height:{nf * 100}%;background:rgba(0,0,0,0.35);font-size:{topFont}px;text-shadow:0 1px 2px rgba(0,0,0,0.6)"
      ><span class="truncate" style="min-width:0;max-width:100%">{btn.code}</span>{#if showLabel && btn.label && btn.label !== btn.code}<span class="truncate block opacity-90" style="min-width:0;max-width:100%;font-size:{Math.max(7, topFont * 0.55)}px">{btn.label}</span>{/if}</button>
      {#each grid.cells as cell}
        <button
          type="button"
          onclick={() => onTag(btn, cell.values)}
          title={cell.label}
          class="absolute flex items-center justify-center text-center leading-tight px-0.5 truncate hover:bg-white/20 transition-colors cursor-pointer font-semibold"
          style="left:{cell.col * 100 / grid.cols}%;top:{(cellTop + (cell.row * cellArea) / grid.rows) * 100}%;width:{100 / grid.cols}%;height:{(cellArea / grid.rows) * 100}%;font-size:{zoneFont}px;border-right:{cell.col === grid.cols - 1 ? 'none' : '1px solid rgba(255,255,255,0.28)'};border-bottom:{cell.row === grid.rows - 1 ? 'none' : '1px solid rgba(255,255,255,0.28)'}"
        >
          <span class="truncate" style="text-shadow:0 1px 2px rgba(0,0,0,0.6)">{zoneNames[cell.key] || cell.display}</span>
          {#if zoneAtajos[cell.key]}
            <span class="absolute top-0 left-0.5 opacity-80 font-mono leading-none pointer-events-none" style="font-size:{kbdFont}px">{zoneAtajos[cell.key]}</span>
          {/if}
        </button>
      {/each}
    {/if}
    {#if recording}
      <span class="absolute inset-0 flex items-center justify-center bg-red-500/40 pointer-events-none">
        <span class="w-2 h-2 bg-white rounded-full animate-ping"></span>
      </span>
    {/if}
    {#if grid.hasHeader}
      <button
        type="button"
        onclick={() => onTag(btn)}
        title={`${btn.label || btn.code} (sin detalle)`}
        class="absolute rounded-full flex flex-col items-center justify-center shadow-lg cursor-pointer hover:bg-white/15 transition-colors border border-white/25"
        style="left:50%;top:50%;transform:translate(-50%,-50%);width:{badge}px;height:{badge}px;background:rgba(0,0,0,0.35);font-size:{badgeFont}px"
      >
        <span class="leading-tight text-center px-0.5 truncate max-w-full">{btn.code}</span>
        {#if showLabel && btn.label && btn.label !== btn.code}
          <span class="leading-tight text-center px-0.5 truncate max-w-full opacity-90" style="font-size:{Math.max(6, badgeFont * 0.8)}px">{btn.label}</span>
        {/if}
        {#if btn.atajo}
          <kbd class="opacity-80 font-mono mt-0.5" style="font-size:{Math.max(6, kbdFont)}px">{btn.atajo}</kbd>
        {/if}
        <span class="absolute top-0.5 right-1 opacity-70" style="font-size:{Math.max(6, kbdFont)}px">
          {#if btn.mode === 'auto'}&#9654;{:else if btn.mode === 'manual'}&#9646;&#9646;{:else}&#9872;{/if}
        </span>
      </button>
    {/if}
  </div>
{:else}
  <button
    type="button"
    onclick={() => onTag(btn)}
    class="absolute flex flex-col items-center justify-center rounded-lg text-content-inverse font-bold shadow-md overflow-hidden select-none cursor-pointer"
    style="background-color:{btn.color};left:{x}px;top:{y}px;width:{w}px;height:{h}px;font-size:{baseFont}px"
  >
    <span class="leading-tight text-center px-1 truncate max-w-full">{btn.code}</span>
    {#if showLabel && btn.label && btn.label !== btn.code}
      <span class="leading-tight text-center px-1 truncate max-w-full opacity-90" style="font-size:{Math.max(8, baseFont * 0.5)}px">{btn.label}</span>
    {/if}
    {#if btn.atajo}
      <kbd class="text-[8px] opacity-80 font-mono mt-0.5" style="font-size:{kbdFont}px">{btn.atajo}</kbd>
    {/if}
    <span class="absolute top-0.5 right-1 opacity-60" style="font-size:{kbdFont}px">
      {#if btn.mode === 'auto'}&#9654;{:else if btn.mode === 'manual'}&#9646;&#9646;{:else}&#9872;{/if}
    </span>
    {#if recording}
      <span class="absolute inset-0 flex items-center justify-center bg-red-500/40">
        <span class="w-2 h-2 bg-white rounded-full animate-ping"></span>
      </span>
    {/if}
  </button>
{/if}
