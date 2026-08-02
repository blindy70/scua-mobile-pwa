# Escenarios residuales de pérdida de datos de un proyecto

**Fecha:** 2026-08-01
**Contexto:** revisión posterior al endurecimiento de la robustez de almacenado (transacciones, reintentos, WAL, respaldo con restauración automática, instancia única).

Escenarios ordenados por probabilidad:

## 1. Dibujos sin guardar (el más real)
El dibujo solo se persiste al pulsar el botón "Guardar" del overlay (`handleSave`). `handleClose` (la X), cerrar la ventana del visor o la app sin pulsar Guardar descarta los trazos de esa sesión. No hay autosave ni aviso de "cambios sin guardar".
- Referencia: `DrawingOverlay.svelte` (`handleSave`/`handleClose`, líneas ~809-816).

## 2. Fallo confirmado de guardado en la cola
Si tras los 3 reintentos la escritura sigue fallando (disco lleno, BD bloqueada), se muestra el banner rojo, pero ese evento/edición concreto no llega a la BD: al reiniciar se pierde si no se vuelve a hacer. Es el caso "avisado pero perdido".
- Referencia: `src/lib/stores/persistence.ts` (cola con 3 reintentos + `saveStatus`).

## 3. Cierre inmediato tras crear un evento
Si se cierra la app justo en el instante posterior a pulsar un botón, la escritura podría no completarse. La cola flushea hasta 4 s al cerrar, pero si el proceso se mata por fuerza, hay una ventana estrecha. (Muy improbable.)
- Referencia: `windowMonitor.ts` (`flushQueue(4000)` en cierres).

## 4. Respaldo solo al arrancar
`scua.backup.db` se refresca en cada arranque limpio. Ante un corte de luz que corrompiera la BD a mitad de sesión, al reiniciar se restauraría desde el último arranque → cambios de esa sesión perdidos. Improbable con WAL + `synchronous=FULL`, pero posible.
- Mitigación opcional: respaldo periódico o al cerrar.
- Referencia: `database.rs` (`Database::new` / copia tras `initialize()`).

## 5. Concurrencia entre ventanas (last-write-wins)
Dos ventanas editando el mismo evento casi a la vez (p. ej. comentario en una, subtag en otra) → el último guardado gana y sobrescribe el otro cambio. Raro, ya que la sincronización entre ventanas mantiene copias en memoria.

## 6. Importación de proyecto incompleta
Si al importar un JSON falla a mitad, puede quedar un proyecto creado con solo parte de los eventos. No afecta a proyectos existentes.
- Referencia: `App.svelte` (`importProjectFromMenu`), `ProjectManager.svelte`.

## 7. Borrado definitivo confirmado
Borrar un proyecto borra eventos + dibujos + metadatos en una transacción (sin deshacer). Solo queda en `scua.backup.db` hasta el siguiente arranque.

---

### Ya protegido
- Eventos, botoneras, subtags y metadatos: transacciones SQL, cola de reintentos, WAL + `synchronous=FULL`, respaldo con restauración automática, instancia única.
