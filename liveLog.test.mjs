import test from 'node:test'
import assert from 'node:assert/strict'
import { mapLiveLogEvents, parseLiveLog, parseMobileBotonera } from '../src/lib/utils/liveLog.ts'

const log = parseLiveLog({
  format: 'scua-live-log',
  version: 1,
  exported_at: '2026-01-01T00:00:00.000Z',
  session: {
    id: 's1',
    name: 'Test',
    created_at: '2026-01-01T00:00:00.000Z',
    started_at_epoch_ms: 1000,
    ended_at_epoch_ms: 20000,
    duration_s: 19,
  },
  botonera: { id: 'b1', name: 'Botonera' },
  events: [
    { id: 'e1', code: 'A', label: 'A', color: '#f00', mode: 'auto', press_offset_s: 0, release_offset_s: 0 },
    { id: 'e2', code: 'B', label: 'B', color: '#0f0', mode: 'manual', press_offset_s: 10, release_offset_s: 12, detalle_values: { 'detalle-1': 'Local' }, flagged: true },
  ],
})
assert.equal(log.ok, true)

test('parseMobileBotonera acepta botones con label vacío', () => {
  const parsed = parseMobileBotonera({
    format: 'scua-mobile-botonera',
    version: 1,
    exported_at: '2026-01-01T00:00:00.000Z',
    botonera: { id: 'b1', name: 'Botonera' },
    buttons: [{ id: 'x', code: 'Ataque', label: '', color: '#f00', mode: 'auto', pre_seconds: 5, post_seconds: 15 }],
  })
  assert.equal(parsed.ok, true)
  assert.equal(parsed.value.buttons[0].label, 'Ataque')
})

test('parseMobileBotonera conserva detalles, zonas y atajos', () => {
  const parsed = parseMobileBotonera({
    format: 'scua-mobile-botonera',
    version: 1,
    exported_at: '2026-01-01T00:00:00.000Z',
    botonera: { id: 'b1', name: 'Botonera' },
    detalle_defs: [{ id: 'detalle-1', name: 'Zona', options: '["Local","Visitante"]' }],
    buttons: [{
      id: 'x', code: 'Ataque', label: '', color: '#f00', mode: 'auto', pre_seconds: 5, post_seconds: 15,
      detalles: '["detalle-1"]', detalle_mode: 'zones', detalle_order: '{}',
      detalle_zone_names: '{}', detalle_atajos: '{}', atajo: 'a',
    }],
  })
  assert.equal(parsed.ok, true)
  assert.equal(parsed.value.detalle_defs.length, 1)
  assert.equal(parsed.value.buttons[0].detalle_mode, 'zones')
  assert.equal(parsed.value.buttons[0].atajo, 'a')
})

test('mapLiveLogEvents aplica 1 ancla, pre/post por código y favoritos', () => {
  const result = mapLiveLogEvents(
    log.value,
    { eventIndex: 0, videoTimeS: 100 },
    { A: { pre_seconds: 1, post_seconds: 2 }, B: { pre_seconds: 0.5, post_seconds: 1 } },
  )
  assert.equal(result.ok, true)
  assert.deepEqual(
    result.events.map(e => [e.start, e.end]),
    [[99, 102], [109.5, 113]],
  )
  assert.equal(result.warnings.length, 0)
  assert.deepEqual(result.events[1].detalle_values, { 'detalle-1': 'Local' })
  assert.equal(result.events[1].flagged, true)
})

test('bloquea un ancla inválida', () => {
  const invalid = mapLiveLogEvents(log.value, { eventIndex: 9, videoTimeS: 100 }, {})
  assert.equal(invalid.ok, false)

  const empty = { ...log.value, events: [] }
  const noEvents = mapLiveLogEvents(empty, { eventIndex: 0, videoTimeS: 100 }, {})
  assert.equal(noEvents.ok, false)
})

test('avisa de códigos sin configuración y recorta a duración', () => {
  const result = mapLiveLogEvents(
    log.value,
    { eventIndex: 0, videoTimeS: 100 },
    {},
    101,
  )
  assert.equal(result.ok, true)
  assert.ok(result.warnings.some(w => w.includes('no encontrado')))
  assert.ok(result.warnings.some(w => w.includes('Recortado')))
  assert.ok(result.events.every(e => e.end <= 101))
})
