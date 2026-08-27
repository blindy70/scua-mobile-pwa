<script lang="ts">
  import { activateLicense, startTrial, licenseStatus, isTrialAvailable } from '../stores/licenseStore'

  let { onclose }: { onclose: () => void } = $props()

  let licenseKey = $state('')
  let errorMsg = $state('')
  let successMsg = $state('')
  let loading = $state(false)

  async function handleActivate() {
    if (!licenseKey.trim()) return
    loading = true
    errorMsg = ''
    successMsg = ''
    const result = await activateLicense(licenseKey.trim())
    loading = false
    if (result.success) {
      successMsg = result.message
      setTimeout(() => onclose(), 1500)
    } else {
      errorMsg = result.message
    }
  }

  async function handleStartTrial() {
    loading = true
    errorMsg = ''
    successMsg = ''
    const result = await startTrial()
    loading = false
    if (result.success) {
      successMsg = result.message
      setTimeout(() => onclose(), 1500)
    } else {
      errorMsg = result.message
    }
  }
</script>

<div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose() }}>
  <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
    <h2 class="text-lg font-semibold text-content mb-4">Activar licencia</h2>

    <div class="space-y-4">
      <div>
        <label for="licenseKey" class="block text-sm text-content-secondary mb-1">Clave de activación</label>
        <input
          id="licenseKey"
          type="text"
          bind:value={licenseKey}
          placeholder="SCUA-XXXX-XXXX-XXXX-XXXX"
          class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm font-mono"
          onkeydown={(e) => e.key === 'Enter' && handleActivate()}
          disabled={loading}
        />
      </div>

      {#if errorMsg}
        <p class="text-red-600 text-xs">{errorMsg}</p>
      {/if}
      {#if successMsg}
        <p class="text-green-600 text-xs">{successMsg}</p>
      {/if}

      <div class="flex gap-2">
        <button
          type="button"
          onclick={handleActivate}
          disabled={!licenseKey.trim() || loading}
          class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm font-medium transition-colors"
        >
          {loading ? 'Activando...' : 'Activar'}
        </button>
        <button type="button" onclick={onclose} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
          Cancelar
        </button>
      </div>

      {#if $isTrialAvailable}
        <div class="border-t border-border pt-4">
          <p class="text-xs text-content-dim mb-2">¿No tienes clave? Prueba gratuita disponible:</p>
          <button
            type="button"
            onclick={handleStartTrial}
            disabled={loading}
            class="w-full py-2 bg-yellow-500/20 hover:bg-yellow-500/30 text-yellow-600 rounded-lg text-sm font-medium transition-colors border border-yellow-500/30"
          >
            Activar prueba gratuita (30 días)
          </button>
        </div>
      {/if}
    </div>
  </div>
</div>
