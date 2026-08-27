<script lang="ts">
  import { licenseStatus, deactivateLicense } from '../stores/licenseStore'

  let { onclose }: { onclose: () => void } = $props()

  let loading = $state(false)

  async function handleDeactivate() {
    loading = true
    await deactivateLicense()
    loading = false
    onclose()
  }
</script>

<div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose() }}>
  <div class="bg-surface-alt rounded-xl shadow-2xl w-[400px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
    <h2 class="text-lg font-semibold text-content mb-4">Gestionar licencia</h2>

    <div class="space-y-3 mb-6">
      <div class="flex justify-between text-sm">
        <span class="text-content-secondary">Tipo:</span>
        <span class="text-content font-medium capitalize">
          {$licenseStatus.license_type === 'perpetual' ? 'Perpetua' :
           $licenseStatus.license_type === 'subscription' ? 'Subscrição' :
           $licenseStatus.license_type === 'trial' ? 'Prueba' : '—'}
        </span>
      </div>
      {#if $licenseStatus.expires_at}
        <div class="flex justify-between text-sm">
          <span class="text-content-secondary">Expira:</span>
          <span class="text-content">{new Date($licenseStatus.expires_at).toLocaleDateString()}</span>
        </div>
      {/if}
      {#if $licenseStatus.days_remaining !== null}
        <div class="flex justify-between text-sm">
          <span class="text-content-secondary">Días restantes:</span>
          <span class="text-content" class:text-yellow-600={$licenseStatus.days_remaining <= 7}>
            {$licenseStatus.days_remaining}
          </span>
        </div>
      {/if}
      <div class="flex justify-between text-sm">
        <span class="text-content-secondary">Estado:</span>
        <span class="text-green-600 font-medium">Activa</span>
      </div>
    </div>

    <div class="flex gap-2">
      <button
        type="button"
        onclick={handleDeactivate}
        disabled={loading}
        class="flex-1 py-2 bg-red-700 hover:bg-red-600 disabled:bg-surface-raised text-content-inverse rounded-lg text-sm font-medium transition-colors"
      >
        {loading ? 'Desactivando...' : 'Desactivar'}
      </button>
      <button type="button" onclick={onclose} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
        Cerrar
      </button>
    </div>

    <p class="text-xs text-content-muted mt-3">Al desactivar, la licencia queda marcada como utilizada y no se puede reutilizar.</p>
  </div>
</div>
