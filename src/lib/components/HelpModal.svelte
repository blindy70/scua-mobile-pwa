<script lang="ts">
  import logo from '../assets/logo CALIDAD.png'

  const { show, section, onclose }: { show: boolean; section: string; onclose: () => void } = $props()

  const titles: Record<string, string> = {
    home: 'Pantalla Inicial',
    analysis: 'Análisis',
    projects: 'Proyectos',
    botoneras: 'Botoneras',
  }
</script>

{#if show}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose() }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[520px] max-h-[80vh] flex flex-col" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <div class="flex items-center gap-3 p-6 pb-3 flex-shrink-0">
        <img src={logo} alt="SCUA" class="h-10" />
        <h2 class="text-lg font-bold text-content">Ayuda — {titles[section] || 'SCUA'}</h2>
      </div>

      <div class="px-6 pb-2 overflow-y-auto flex-1 text-sm text-content-secondary leading-relaxed space-y-4">

        {#if section === 'home'}
          <div>
            <h3 class="text-content font-semibold mb-1">Bienvenido a SCUA</h3>
            <p>SCUA (Sports Competition Unit Analyzer) es una herramienta para el etiquetado y análisis de video deportivo. Permite marcar eventos, dibujar sobre el video y exportar resultados.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Secciones principales</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Análisis</strong> — Abre el entorno de análisis con video, timeline y botonera para etiquetar eventos en tiempo real.</li>
              <li><strong class="text-content">Proyectos</strong> — Gestiona tus proyectos: crear, importar, exportar y organizar análisis existentes.</li>
              <li><strong class="text-content">Botoneras</strong> — Crea y edita conjuntos de botones de etiquetado con modos, detalles, zonas y atajos de teclado.</li>
            </ul>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Licencia</h3>
            <p>El banner en la parte superior muestra el estado de tu licencia. Desde aquí puedes activar una clave, iniciar una prueba gratuita o gestionar tu licencia actual.</p>
          </div>

        {:else if section === 'analysis'}
          <div>
            <h3 class="text-content font-semibold mb-1">Flujo de trabajo</h3>
            <ol class="list-decimal list-inside space-y-1 text-content-secondary">
              <li>Selecciona o crea un proyecto desde el selector de la barra superior.</li>
              <li>Se abren automáticamente las ventanas de Visor, Eventos y Botonera.</li>
              <li>Reproduce el video y usa la botonera para etiquetar eventos.</li>
              <li>Revisa y organiza los eventos en el panel de Eventos (favoritos, orden, edición).</li>
              <li>Exporta los resultados cuando termines.</li>
            </ol>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Controles de video</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Espacio</strong> — Play / Pausa</li>
              <li><strong class="text-content">Flecha izquierda / derecha</strong> — Retroceder / Avanzar 5 segundos</li>
              <li><strong class="text-content">Flecha arriba / abajo</strong> — Retroceder / Avanzar 1 segundo</li>
              <li><strong class="text-content">Botón del ratón en timeline</strong> — Saltar a una posición</li>
            </ul>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Botonera y modos de etiquetado</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Manual</strong> — Un clic inicia la grabación, otro clic la detiene y crea el evento.</li>
              <li><strong class="text-content">Etiqueta</strong> — Un clic crea un evento puntual en el instante actual.</li>
              <li><strong class="text-content">Automático</strong> — Un clic crea un evento con pre/post segundos configurados.</li>
            </ul>
            <p class="mt-1">Si el video está en pausa al pulsar un botón, se inicia la reproducción automáticamente.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Atajos de teclado de la botonera</h3>
            <p>Cada botón puede tener un atajode teclado asignado. Al pulsar la tecla se activa el botón correspondiente (incluyendo zonas si las tiene).</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Zonas y detalles</h3>
            <p>Los botones pueden configurarse con <strong class="text-content">zonas</strong> (una cuadrícula con valores por celda) y <strong class="text-content">detalles</strong> (campos adicionales como minutos, jugadores, etc.).</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Dibujo sobre el video</h3>
            <p>Desde la pestaña "Dibujo" puedes añadir flechas, círculos y texto sobre el video. Puedes exportar el frame actual como imagen o el video completo con los dibujos integrados.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Exportar</h3>
            <p>Desde el botón verde "Exportar" puedes exportar eventos como clips de video, CSV o XML. También puedes exportar frames con dibujos.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Grabación en directo</h3>
            <p>SCUA permite capturar video directamente desde una cámara. Configura los dispositivos de audio y video al crear un proyecto "En directo". La grabación se guarda como chunks que se fusionan al finalizar.</p>
          </div>

        {:else if section === 'projects'}
          <div>
            <h3 class="text-content font-semibold mb-1">Gestión de proyectos</h3>
            <p>Desde esta pantalla puedes ver, crear, importar y exportar todos tus proyectos de análisis.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Crear proyecto</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Desde fichero</strong> — Selecciona un archivo de video (MP4, AVI, MKV, etc.) y asígnale un nombre.</li>
              <li><strong class="text-content">En directo</strong> — Crea un proyecto vacío para grabar desde cámara en tiempo real.</li>
            </ul>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Importar / Exportar</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Importar</strong> — Carga un proyecto previamente exportado como fichero JSON.</li>
              <li><strong class="text-content">Exportar</strong> — Guarda uno o varios proyectos como fichero JSON con todos sus eventos y configuración.</li>
            </ul>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Gestionar proyectos</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Buscar</strong> — Filtra proyectos por nombre.</li>
              <li><strong class="text-content">Analizar</strong> — Abre un proyecto directamente en el entorno de análisis.</li>
              <li><strong class="text-content">Eliminar</strong> — Borra un proyecto (acción irreversible).</li>
            </ul>
          </div>

        {:else if section === 'botoneras'}
          <div>
            <h3 class="text-content font-semibold mb-1">Gestión de botoneras</h3>
            <p>Las botoneras son conjuntos de botones de etiquetado que puedes reutilizar en diferentes proyectos.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Crear botonera</h3>
            <p>Haz clic en "Nueva Botonera" y asigna un nombre. Luego edita los botones con el editor visual.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Configurar botones</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">Nombre</strong> — Texto que aparece en el botón.</li>
              <li><strong class="text-content">Código</strong> — Identificador interno del botón.</li>
              <li><strong class="text-content">Color</strong> — Color de fondo del botón.</li>
              <li><strong class="text-content">Modo</strong> — Manual, etiqueta o automático.</li>
              <li><strong class="text-content">Acción</strong> — Texto descriptivo de la acción que representa.</li>
              <li><strong class="text-content">Atajo</strong> — Tecla de acceso rápido.</li>
              <li><strong class="text-content">Pre / Post segundos</strong> — Margen de tiempo alrededor del clic (modo automático).</li>
            </ul>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Detalles</h3>
            <p>Puedes añadir campos adicionales a un botón (ej: "Minuto", "Jugador"). Al pulsar el botón se pedirá rellenar estos campos antes de crear el evento.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Zonas</h3>
            <p>Las zonas dividen un botón en una cuadrícula (ej: 3x3 para zonas del campo). Cada celda puede tener valores diferentes y atajos propios.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Botones vinculados (Links)</h3>
            <p>Puedes vincular botones entre sí. Al pulsar un botón con links, se activan automáticamente los botones destino.</p>
          </div>
          <div>
            <h3 class="text-content font-semibold mb-1">Importar / Exportar</h3>
            <ul class="list-disc list-inside space-y-1 text-content-secondary">
              <li><strong class="text-content">JSON</strong> — Exporta la botonera completa con toda su configuración.</li>
              <li><strong class="text-content">CSV</strong> — Exporta los botones como tabla semicolon-delimitada.</li>
              <li><strong class="text-content">Importar</strong> — Carga una botonera previamente exportada como JSON.</li>
            </ul>
          </div>
        {/if}
      </div>

      <div class="p-4 flex-shrink-0">
        <button onclick={onclose} class="w-full py-2 bg-primary hover:bg-primary-hover text-content-inverse rounded-lg text-sm transition-colors">Cerrar</button>
      </div>
    </div>
  </div>
{/if}
