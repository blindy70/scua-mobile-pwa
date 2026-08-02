<script lang="ts">
  import { onMount } from 'svelte'
  import type { DetalleDef } from '../types'

  let { defs, onsave, oncancel }: {
    defs: DetalleDef[]
    onsave: (defs: DetalleDef[]) => Promise<void>
    oncancel: () => void
  } = $props()

  // Persist unsaved edits to sessionStorage (survives WebView2 page discard)
  const SS_SDE = 'scua:sdeEditDefs'

  function saveEditor() {
    try { sessionStorage.setItem(SS_SDE, JSON.stringify(editDefs)) } catch {}
  }

  function restoreEditor(): DetalleDef[] | null {
    try {
      const s = sessionStorage.getItem(SS_SDE)
      return s ? JSON.parse(s) as DetalleDef[] : null
    } catch { return null }
  }

  function clearEditor() {
    try { sessionStorage.removeItem(SS_SDE) } catch {}
  }

  let editDefs = $state<DetalleDef[]>([])

  onMount(() => {
    const restored = restoreEditor()
    if (restored) {
      editDefs = restored
    } else {
      editDefs = defs.map(d => ({ ...d }))
    }

    const onUnload = () => saveEditor()
    window.addEventListener('beforeunload', onUnload)
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) saveEditor()
    })

    return () => {
      window.removeEventListener('beforeunload', onUnload)
    }
  })
  let editingIndex = $state<number | null>(null)
  let newName = $state('')
  let newOptInput = $state('')
  let saveError = $state('')

  let editForm = $state({ name: '', options: '[]' as string })
  let optList = $derived(JSON.parse(editForm.options) as string[])

  function startEdit(i: number) {
    const d = editDefs[i]
    editForm = { name: d.name, options: d.options }
    editingIndex = i
  }

  function addDef() {
    const name = newName.trim()
    if (!name) return
    const id = 'detalle-' + crypto.randomUUID().slice(0, 8)
    editDefs = [...editDefs, { id, botonera_id: '', name, options: '[]' }]
    newName = ''
    startEdit(editDefs.length - 1)
  }

  function removeDef(i: number) {
    editDefs = editDefs.filter((_, idx) => idx !== i)
    if (editingIndex === i) editingIndex = null
  }

  function saveEdit() {
    if (editingIndex === null) return
    editDefs[editingIndex] = { ...editDefs[editingIndex], ...editForm }
    editingIndex = null
  }

  function addOpt() {
    const val = newOptInput.trim()
    if (!val) return
    const list = optList
    if (list.includes(val)) return
    editForm.options = JSON.stringify([...list, val])
    newOptInput = ''
  }

  function removeOpt(idx: number) {
    const list = optList
    list.splice(idx, 1)
    editForm.options = JSON.stringify([...list])
  }

  async function handleSave() {
    saveError = ''
    try {
      await onsave(editDefs)
      clearEditor()
    } catch (e) {
      saveError = `Error al guardar: ${e}`
    }
  }
</script>

<div
  class="h-full w-full bg-surface flex flex-col"
  role="presentation"
>
  <div
    class="flex-1 flex flex-col min-h-0"
    role="presentation"
  >
    <div class="flex items-center justify-between px-5 py-4 border-b border-border flex-shrink-0">
      <h2 class="text-lg font-semibold text-content">Editor de Detalles</h2>
      <button type="button" onclick={() => { clearEditor(); oncancel() }} class="text-content-dim hover:text-content text-xl leading-none">&times;</button>
    </div>

    <div class="flex-1 overflow-y-auto p-4 space-y-4">
      <div class="flex items-center gap-2">
        <input
          type="text"
          bind:value={newName}
          placeholder="Nombre del nuevo detalle..."
          class="flex-1 bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border"
          onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addDef() } }}
        />
        <button type="button" onclick={addDef} class="px-3 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse text-sm rounded transition-colors">Añadir</button>
      </div>

      {#if editDefs.length === 0}
        <div class="text-center text-sm text-content-muted py-8">No hay detalles definidos</div>
      {:else}
        {#each editDefs as d, i (d.id)}
          <div class="bg-surface-raised rounded-lg border border-border overflow-hidden">
            {#if editingIndex === i}
              <div class="p-3 space-y-3">
                <div>
                  <label for="sde-name" class="block text-xs text-content-secondary mb-1">Nombre</label>
                  <input id="sde-name" type="text" bind:value={editForm.name} class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
                </div>
                <div>
                  <label for="sde-opt" class="block text-xs text-content-secondary mb-1">Opciones</label>
                  <div class="flex items-center gap-2 mb-1.5">
                    <input
                      type="text"
                      bind:value={newOptInput}
                      placeholder="Nueva opción..."
                      class="flex-1 bg-surface-raised text-content rounded px-2 py-1 text-xs border border-border"
                      onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addOpt() } }}
                    />
                    <button type="button" onclick={addOpt} class="px-2 py-1 bg-primary hover:bg-primary-hover text-content-inverse rounded text-xs">Añadir</button>
                  </div>
                  <div class="flex flex-wrap gap-1.5">
                    {#each optList as opt, j}
                      <span class="inline-flex items-center gap-1 px-2 py-0.5 bg-surface-raised text-content-secondary rounded text-xs">
                        {opt}
                        <button type="button" onclick={() => removeOpt(j)} class="text-content-dim hover:text-red-400 leading-none">&times;</button>
                      </span>
                    {/each}
                    {#if optList.length === 0}
                      <span class="text-xs text-content-dim">Sin opciones</span>
                    {/if}
                  </div>
                </div>
                <div class="flex gap-2 pt-1">
                  <button type="button" onclick={saveEdit} class="px-3 py-1 bg-primary hover:bg-primary-hover text-content-inverse text-xs rounded">Guardar</button>
                  <button type="button" onclick={() => editingIndex = null} class="px-3 py-1 bg-surface-hover hover:bg-surface text-content text-xs rounded">Cancelar</button>
                  <button type="button" onclick={() => { removeDef(i); editingIndex = null }} class="px-3 py-1 bg-red-600 hover:bg-red-500 text-content-inverse text-xs rounded">Eliminar</button>
                </div>
              </div>
            {:else}
              <div class="flex items-center justify-between px-3 py-2 cursor-pointer hover:bg-surface-raised" onclick={() => startEdit(i)} role="button" tabindex="0" onkeydown={(e) => { if (e.key === 'Enter') startEdit(i) }}>
                <div class="flex-1 min-w-0">
                  <span class="text-sm text-content font-medium">{d.name}</span>
                  <span class="text-xs text-content-secondary ml-2">({(() => { try { return JSON.parse(d.options).length } catch { return 0 } })()})</span>
                </div>
                <button type="button" onclick={(e) => { e.stopPropagation(); removeDef(i) }} class="text-content-dim hover:text-red-400 text-sm px-1">&times;</button>
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>

    <div class="flex gap-2 px-4 pb-4 pt-3 border-t border-border flex-shrink-0">
      <button type="button" onclick={handleSave} class="flex-1 py-2 bg-green-600 hover:bg-green-500 text-content-inverse rounded-lg text-sm font-medium transition-colors">
        Guardar Todo
      </button>
      <button type="button" onclick={() => { clearEditor(); oncancel() }} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
        Cancelar
      </button>
    </div>
    {#if saveError}
      <p class="text-red-400 text-xs px-4 pb-2">{saveError}</p>
    {/if}
  </div>
</div>
