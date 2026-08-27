<script lang="ts">
  import logo from '../assets/logo CALIDAD.png'
  import LicenseBanner from './LicenseBanner.svelte'
  import ActivationModal from './ActivationModal.svelte'
  import LicenseManager from './LicenseManager.svelte'
  import { isBlocked, hasFullAccess } from '../stores/licenseStore'

  let { onNavigate }: { onNavigate: (screen: string) => void } = $props()

  let licenseModalView = $state<'activate' | 'manage' | null>(null)

  const cards = [
    {
      id: 'analysis',
      title: 'Análisis',
      desc: 'Reproduce y analiza partidos con cortes, botonera y dibujo',
    },
    {
      id: 'projects',
      title: 'Proyectos',
      desc: 'Gestiona proyectos: renombrar, exportar, importar, eliminar',
    },
    {
      id: 'botoneras',
      title: 'Botoneras',
      desc: 'Gestiona botoneras: crear, modificar, exportar, importar',
    },
  ]
</script>

<div class="flex-1 w-full min-h-0 bg-surface text-content flex flex-col items-center justify-center select-none">
  <div class="w-full max-w-[600px] mb-4">
    <LicenseBanner onOpenModal={(view) => { licenseModalView = view }} />
  </div>
  <div class="flex flex-col items-center mb-12">
    <img src={logo} alt="SCUA" class="h-28 mb-2" />
    <p class="text-content-secondary mt-1 text-sm uppercase tracking-widest font-['Inter']">Sports Competition Unit Analyzer</p>
  </div>

  <div class="flex gap-6">
    {#each cards as card}
      {@const analysisBlocked = card.id === 'analysis' && $isBlocked}
      {@const analysisRestricted = card.id === 'analysis' && !$hasFullAccess && !$isBlocked}
      <button
        onclick={() => onNavigate(card.id)}
        disabled={analysisBlocked}
        class="flex flex-col items-center w-48 p-6 rounded-2xl bg-surface border transition-all group {analysisBlocked ? 'border-red-500/40 opacity-50 cursor-not-allowed' : 'border-border hover:border-primary hover:bg-surface-video/30 cursor-pointer'}"
      >
        {#if card.id === 'analysis'}
          {#if analysisBlocked}
            <svg class="w-14 h-14 mb-4 text-red-600" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
              <path stroke-linecap="round" stroke-linejoin="round" d="M16.5 10.5V6.75a4.5 4.5 0 1 0-9 0v3.75m-.75 11.25h10.5a2.25 2.25 0 0 0 2.25-2.25v-6.75a2.25 2.25 0 0 0-2.25-2.25H6.75a2.25 2.25 0 0 0-2.25 2.25v6.75a2.25 2.25 0 0 0 2.25 2.25Z" />
            </svg>
          {:else}
            <svg class="w-14 h-14 mb-4 {analysisRestricted ? 'text-yellow-600' : 'text-primary'} group-hover:scale-110 transition-transform" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
              <path stroke-linecap="round" stroke-linejoin="round" d="M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z" />
              <path stroke-linecap="round" stroke-linejoin="round" d="M15.91 11.672a.375.375 0 0 1 0 .656l-5.603 3.113a.375.375 0 0 1-.557-.328V8.887c0-.286.307-.466.557-.327l5.603 3.112Z" />
            </svg>
          {/if}
        {:else if card.id === 'projects'}
          <svg class="w-14 h-14 mb-4 text-accent group-hover:scale-110 transition-transform" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
            <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 0 1 4.5 9.75h15A2.25 2.25 0 0 1 21.75 12v.75m-8.69-6.44-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z" />
          </svg>
        {:else if card.id === 'botoneras'}
          <svg class="w-14 h-14 mb-4 text-primary group-hover:scale-110 transition-transform" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
            <path stroke-linecap="round" stroke-linejoin="round" d="M3.75 6A2.25 2.25 0 0 1 6 3.75h2.25A2.25 2.25 0 0 1 10.5 6v2.25a2.25 2.25 0 0 1-2.25 2.25H6a2.25 2.25 0 0 1-2.25-2.25V6ZM3.75 15.75A2.25 2.25 0 0 1 6 13.5h2.25a2.25 2.25 0 0 1 2.25 2.25V18a2.25 2.25 0 0 1-2.25 2.25H6A2.25 2.25 0 0 1 3.75 18v-2.25ZM13.5 6a2.25 2.25 0 0 1 2.25-2.25H18A2.25 2.25 0 0 1 20.25 6v2.25A2.25 2.25 0 0 1 18 10.5h-2.25a2.25 2.25 0 0 1-2.25-2.25V6ZM13.5 15.75a2.25 2.25 0 0 1 2.25-2.25H18a2.25 2.25 0 0 1 2.25 2.25V18A2.25 2.25 0 0 1 18 20.25h-2.25A2.25 2.25 0 0 1 13.5 18v-2.25Z" />
          </svg>
        {/if}
        <h2 class="text-lg font-semibold text-content">{card.title}</h2>
        <p class="text-xs text-content-secondary mt-1 text-center leading-relaxed">{card.desc}</p>
        {#if analysisBlocked}
          <span class="mt-2 text-[10px] text-red-600 uppercase tracking-wider font-medium">Suscripción expirada</span>
        {:else if analysisRestricted}
          <span class="mt-2 text-[10px] text-yellow-600 uppercase tracking-wider font-medium">Solo visualización</span>
        {/if}
      </button>
    {/each}
  </div>
</div>

{#if licenseModalView === 'activate'}
  <ActivationModal onclose={() => { licenseModalView = null }} />
{:else if licenseModalView === 'manage'}
  <LicenseManager onclose={() => { licenseModalView = null }} />
{/if}
