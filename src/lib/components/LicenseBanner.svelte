<script lang="ts">
  import { licenseStatus, isLicenseValid, isTrialAvailable, isExpired, isExpiringSoon } from '../stores/licenseStore'

  let { onOpenModal }: { onOpenModal: (view: 'activate' | 'manage') => void } = $props()
</script>

{#if $isTrialAvailable}
  <button
    type="button"
    onclick={() => onOpenModal('activate')}
    class="w-full px-4 py-2.5 bg-yellow-500/15 border border-yellow-500/40 text-yellow-600 text-sm flex items-center justify-between hover:bg-yellow-500/25 transition-colors cursor-pointer"
  >
    <span>Prueba gratuita disponible — 30 días</span>
    <span class="text-xs font-semibold bg-yellow-500/20 px-2 py-0.5 rounded">Activar prueba</span>
  </button>
{:else if $isExpiringSoon}
  <button
    type="button"
    onclick={() => onOpenModal('activate')}
    class="w-full px-4 py-2.5 bg-yellow-500/15 border border-yellow-500/40 text-yellow-600 text-sm flex items-center justify-between hover:bg-yellow-500/25 transition-colors cursor-pointer"
  >
    <span>Prueba expira en {$licenseStatus.days_remaining} día{$licenseStatus.days_remaining === 1 ? '' : 's'}</span>
    <span class="text-xs font-semibold bg-yellow-500/20 px-2 py-0.5 rounded">Activar licencia</span>
  </button>
{:else if $isExpired}
  <button
    type="button"
    onclick={() => onOpenModal('activate')}
    class="w-full px-4 py-2.5 bg-red-500/15 border border-red-500/40 text-red-600 text-sm flex items-center justify-between hover:bg-red-500/25 transition-colors cursor-pointer"
  >
    <span>Subscripción expirada — funcionalidad bloqueada</span>
    <span class="text-xs font-semibold bg-red-500/20 px-2 py-0.5 rounded">Renovar</span>
  </button>
{:else if !$isLicenseValid}
  <button
    type="button"
    onclick={() => onOpenModal('activate')}
    class="w-full px-4 py-2.5 bg-red-500/15 border border-red-500/40 text-red-600 text-sm flex items-center justify-between hover:bg-red-500/25 transition-colors cursor-pointer"
  >
    <span>Sin licencia válida</span>
    <span class="text-xs font-semibold bg-red-500/20 px-2 py-0.5 rounded">Activar</span>
  </button>
{:else if $licenseStatus.license_type === 'perpetual'}
  <button
    type="button"
    onclick={() => onOpenModal('manage')}
    class="w-full px-4 py-2.5 bg-green-500/15 border border-green-500/40 text-green-600 text-sm flex items-center justify-between hover:bg-green-500/25 transition-colors cursor-pointer"
  >
    <span>Licencia activa — Perpetua</span>
    <span class="text-xs text-green-600 underline">Gestionar</span>
  </button>
{:else if $licenseStatus.license_type === 'subscription'}
  <button
    type="button"
    onclick={() => onOpenModal('manage')}
    class="w-full px-4 py-2.5 bg-green-500/15 border border-green-500/40 text-green-600 text-sm flex items-center justify-between hover:bg-green-500/25 transition-colors cursor-pointer"
  >
    <span>Subscrição activa — expira {$licenseStatus.expires_at ? new Date($licenseStatus.expires_at).toLocaleDateString() : '...'}</span>
    <span class="text-xs text-green-600 underline">Gestionar</span>
  </button>
{:else if $licenseStatus.license_type === 'trial'}
  <button
    type="button"
    onclick={() => onOpenModal('manage')}
    class="w-full px-4 py-2.5 bg-green-500/15 border border-green-500/40 text-green-600 text-sm flex items-center justify-between hover:bg-green-500/25 transition-colors cursor-pointer"
  >
    <span>Prueba activa — {$licenseStatus.days_remaining} día{$licenseStatus.days_remaining === 1 ? '' : 's'} restantes</span>
    <span class="text-xs text-green-600 underline">Gestionar</span>
  </button>
{/if}
