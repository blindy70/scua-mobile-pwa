<script lang="ts">
  import type { TagButton } from '../types'

  let { buttons, onsave, oncancel }: {
    buttons: TagButton[]
    onsave: (buttons: TagButton[]) => void
    oncancel: () => void
  } = $props()

  let editButtons = $state<TagButton[]>([])
  $effect(() => {
    editButtons = JSON.parse(JSON.stringify(buttons))
  })
  let editingIndex = $state<number | null>(null)
  let previousMode: 'auto' | 'manual' | 'etiqueta' = 'auto'

  let editForm = $state({
    code: '', color: '#3b82f6', mode: 'auto' as 'auto' | 'manual' | 'etiqueta',
    pre_seconds: 3, post_seconds: 1, atajo: '', links: '[]' as string
  })
  let linkedSet = $state<Set<string>>(new Set())

  $effect(() => {
    const m = editForm.mode
    if (previousMode !== m) {
      if (m === 'manual') { editForm.pre_seconds = 0; editForm.post_seconds = 0 }
      else if (m === 'auto' && previousMode === 'manual') { editForm.pre_seconds = 3; editForm.post_seconds = 1 }
      previousMode = m
    }
  })

  function startEdit(i: number) {
    const b = editButtons[i]
    editForm = { code: b.code, color: b.color, mode: b.mode, pre_seconds: b.pre_seconds, post_seconds: b.post_seconds, atajo: b.atajo, links: b.links }
    linkedSet = new Set<string>(JSON.parse(b.links))
    editingIndex = i
    previousMode = b.mode
  }

  function toggleLink(targetId: string) {
    const next = new Set(linkedSet)
    if (next.has(targetId)) next.delete(targetId)
    else next.add(targetId)
    linkedSet = next
  }

  function saveEdit() {
    if (editingIndex === null) return
    const links = JSON.stringify([...linkedSet])
    editButtons[editingIndex] = { ...editButtons[editingIndex], ...editForm, links }
    editingIndex = null
  }

  function addButton() {
    const id = 'btn-' + crypto.randomUUID().slice(0, 8)
    editButtons = [...editButtons, {
      id, botonera_id: '', code: 'NUEVO', label: '', color: '#6b7280', mode: 'auto',
      pre_seconds: 3, post_seconds: 1, atajo: '', links: '[]',
      width: 1, height: 1, x: 0, y: 0
    }]
    startEdit(editButtons.length - 1)
  }

  function removeButton(i: number) {
    editButtons = editButtons.filter((_, idx) => idx !== i)
    if (editingIndex === i) editingIndex = null
  }

  function moveButton(i: number, dir: -1 | 1) {
    const j = i + dir
    if (j < 0 || j >= editButtons.length) return
    const arr = [...editButtons]; [arr[i], arr[j]] = [arr[j], arr[i]]
    editButtons = arr
  }

  function handleAtajoCapture(e: KeyboardEvent) {
    e.preventDefault()
    editForm.atajo = e.key === ' ' ? '' : e.key
  }

  function getLinkedLabels(btn: TagButton): string {
    const ids: string[] = JSON.parse(btn.links)
    return ids.map(id => editButtons.find(b => b.id === id)?.code ?? id).join(', ')
  }
</script>

<div
  class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50"
  role="presentation"
  onmousedown={(e) => { if (e.target === e.currentTarget) oncancel() }}
>
  <div class="bg-surface-alt rounded-xl shadow-2xl w-[600px] max-h-[80vh] flex flex-col" role="presentation" onmousedown={(e) => e.stopPropagation()}>
    <div class="flex items-center justify-between px-5 py-4 border-b border-border">
      <h2 class="text-lg font-semibold text-content">Configurar Botonera</h2>
      <button onclick={oncancel} class="text-content-dim hover:text-content text-xl leading-none">&times;</button>
    </div>

    <div class="flex-1 overflow-y-auto p-4 space-y-2">
      {#each editButtons as btn, i (btn.id)}
        <div class="flex items-center gap-2 bg-surface-raised rounded-lg px-3 py-2">
          <div class="w-4 h-4 rounded-full flex-shrink-0" style="background: {btn.color}"></div>
          <span class="text-sm text-content flex-1">{btn.code}</span>
          <span class="text-xs text-content-secondary">
            {#if btn.mode === 'auto'}
              Pre:{btn.pre_seconds}s Post:{btn.post_seconds}s
            {:else if btn.mode === 'manual'}
              <span class="text-yellow-400">manual</span>
            {:else}
              <span class="text-blue-400">etiqueta</span>
            {/if}
            {#if btn.links !== '[]'}
              <span class="text-content-dim"> · →{getLinkedLabels(btn)}</span>
            {/if}
          </span>
          {#if btn.atajo}<kbd class="text-xs bg-surface-raised px-1.5 py-0.5 rounded text-content-secondary">{btn.atajo}</kbd>{/if}
          <button onclick={() => moveButton(i, -1)} class="text-content-dim hover:text-content text-xs px-1">&uarr;</button>
          <button onclick={() => moveButton(i, 1)} class="text-content-dim hover:text-content text-xs px-1">&darr;</button>
          <button onclick={() => startEdit(i)} class="text-blue-400 hover:text-blue-300 text-xs px-1">Editar</button>
          <button onclick={() => removeButton(i)} class="text-red-400 hover:text-red-300 text-xs px-1">X</button>
        </div>
      {/each}
    </div>

    <div class="px-4 pb-4">
      <button onclick={addButton} class="w-full py-2 border-2 border-dashed border-border rounded-lg text-content-dim hover:text-content hover:border-gray-400 text-sm transition-colors">
        + Añadir Botón
      </button>
    </div>

    {#if editingIndex !== null}
      <div class="border-t border-border p-4 space-y-3">
        <div class="grid grid-cols-2 gap-3">
          <div class="col-span-2">
            <label class="block text-xs text-content-secondary mb-1">
              Código
              <input type="text" bind:value={editForm.code} class="mt-1 w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
            </label>
          </div>
          <div>
            <label class="block text-xs text-content-secondary mb-1">
              Color
              <input type="color" bind:value={editForm.color} class="mt-1 w-full h-8 bg-surface-raised rounded border border-border cursor-pointer" />
            </label>
          </div>
          <div>
            <label class="block text-xs text-content-secondary mb-1">
              Atajo
              <input
                type="text"
                value={editForm.atajo}
                readonly
                class="mt-1 w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border cursor-pointer"
                onfocus={() => {}}
                onkeydown={handleAtajoCapture}
                placeholder="Pulsa una tecla..."
              />
            </label>
          </div>
          <div>
            <label class="block text-xs text-content-secondary mb-1">
              Modo
              <select bind:value={editForm.mode} class="mt-1 w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border">
                <option value="auto">Automático</option>
                <option value="manual">Manual</option>
                <option value="etiqueta">Etiqueta</option>
              </select>
            </label>
          </div>
          {#if editForm.mode === 'auto' || editForm.mode === 'manual'}
            <div>
              <label class="block text-xs text-content-secondary mb-1">
                Pre (seg)
                <input type="number" bind:value={editForm.pre_seconds} min={editForm.mode === 'manual' ? -30 : 0} max="30" step={editForm.mode === 'manual' ? 1 : 0.5} class="mt-1 w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
              </label>
            </div>
            <div>
              <label class="block text-xs text-content-secondary mb-1">
                Post (seg)
                <input type="number" bind:value={editForm.post_seconds} min={editForm.mode === 'manual' ? -30 : 0} max="30" step={editForm.mode === 'manual' ? 1 : 0.5} class="mt-1 w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
              </label>
            </div>
            {#if editForm.mode === 'manual'}
              <div class="col-span-2 text-xs text-yellow-400">Pulsa una vez para iniciar, otra para finalizar. Pre/Post ajustan el margen del evento.</div>
            {/if}
          {:else}
            <div class="col-span-2 text-xs text-blue-400">Marca una etiqueta en el momento actual (sin video)</div>
          {/if}
          <div class="col-span-2 border-t border-border pt-2 mt-1">
            <span class="block text-xs text-content-secondary mb-1">Al pulsar este botón, también pulsar:</span>
            <div class="flex flex-wrap gap-2">
              {#each editButtons as other (other.id)}
                {#if other.id !== (editingIndex !== null ? editButtons[editingIndex].id : '')}
                  <label class="flex items-center gap-1.5 text-xs text-content-secondary cursor-pointer bg-surface-raised rounded px-2 py-1 hover:bg-surface-hover transition-colors" class:bg-primary-darker={linkedSet.has(other.id)}>
                    <input type="checkbox" checked={linkedSet.has(other.id)} onchange={() => toggleLink(other.id)} class="accent-primary" />
                    <span class="w-2 h-2 rounded-full" style="background:{other.color}"></span>
                    {other.code}
                  </label>
                {/if}
              {/each}
              {#if editButtons.length <= 1}
                <span class="text-xs text-content-muted">No hay otros botones para enlazar</span>
              {/if}
            </div>
          </div>
        </div>
        <div class="flex gap-2">
          <button onclick={saveEdit} class="flex-1 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse rounded text-sm transition-colors">Guardar</button>
          <button onclick={() => editingIndex = null} class="flex-1 py-1.5 bg-surface-raised hover:bg-surface-hover text-content rounded text-sm transition-colors">Cancelar</button>
        </div>
      </div>
    {/if}

    <div class="flex gap-2 px-4 pb-4 pt-2">
      <button onclick={() => onsave(editButtons)} class="flex-1 py-2 bg-green-600 hover:bg-green-500 text-content-inverse rounded-lg text-sm font-medium transition-colors">
        Guardar Todo
      </button>
      <button onclick={oncancel} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
        Cancelar
      </button>
    </div>
  </div>
</div>
