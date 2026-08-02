<script lang="ts">
  import { saveStatus, dismissSaveError } from '../stores/persistence'
</script>

{#if $saveStatus.failed}
  <div
    class="fixed top-2 left-1/2 -translate-x-1/2 z-[9999] flex items-center gap-2 px-3 py-1.5 bg-red-600 text-white text-xs rounded-lg shadow-xl max-w-[90vw]"
    role="alert"
  >
    <span class="whitespace-nowrap">Error al guardar: los últimos cambios podrían no guardarse.</span>
    <button
      type="button"
      onclick={dismissSaveError}
      title="Descartar aviso"
      class="flex-shrink-0 w-5 h-5 flex items-center justify-center rounded hover:bg-white/20 transition-colors font-bold leading-none"
    >&#10005;</button>
  </div>
{/if}
