/*
 * Buoy's small hand into Gucia Library. The library stays its own program:
 * this only reads its in-frame collections and writes the same storage keys
 * its own import and export use. Requests come from the page around the frame.
 */
(() => {
  'use strict';
  const request = 'buoy:atlas-request';
  const answer = 'buoy:atlas-answer';
  /** Gucia itself may save an empty list before the player has touched it. */
  const SEEDED = 'buoy_atlas_seeded_v1';
  const trace = [];
  window.__buoyAtlasTrace = trace;
  const snapshot = () => ({
    collectedIds: collectedIds(),
    notes: editedNotes(),
    hasProgress: storage.get(STORAGE_KEY_PROGRESS) !== null,
  });
  function meta(id) {
    const m = saveRecords().find(x => x.id === id);
    if (!m) return null;
    return { id: m.id, name: String(m.name || '').replace(/[-－][^-－]+$/, ''), area: String(m.region || regionOf(m) || ''), kind: String(m.itemId || '') };
  }
  function paint() {
    renderMarkers();
    renderCategories();
    renderRegions();
    renderRegionDropdown();
    updateGlobalProgress();
  }
  /** The very first opening starts from the progress already held by Buoy. */
  function seed(state) {
    trace.push('seed ' + JSON.stringify({ marker: storage.get(SEEDED), ids: Array.isArray(state?.collectedIds) ? state.collectedIds.length : -1, notes: state?.notes && Object.keys(state.notes).length }));
    if (storage.get(SEEDED) !== null) return { seeded: false, state: snapshot() };
    let stored = [];
    try { stored = JSON.parse(storage.get(STORAGE_KEY_PROGRESS) || '[]'); } catch {}
    if (Array.isArray(stored) && stored.length > 0) { storage.set(SEEDED, '1'); return { seeded: false, state: snapshot() }; }
    if (!storage.set(SEEDED, '1')) return { seeded: false, state: snapshot() };
    const ids = new Set(Array.isArray(state.collectedIds) ? state.collectedIds : []);
    const notes = state.notes && typeof state.notes === 'object' ? state.notes : {};
    for (const m of saveRecords()) {
      m.collected = ids.has(m.id);
      if (Object.prototype.hasOwnProperty.call(notes, m.id)) m.note = String(notes[m.id] || '').slice(0, 2000);
    }
    if (!writeSave(STORAGE_KEY_NOTES, JSON.stringify(editedNotes()))) { storage.remove(SEEDED); return { seeded: false, state: snapshot() }; }
    if (!saveProgress()) { storage.remove(SEEDED); return { seeded: false, state: snapshot() }; }
    paint();
    trace.push('seeded ' + JSON.stringify({ records: saveRecords().filter(m => m.collected).length, saved: storage.get(STORAGE_KEY_PROGRESS)?.length }));
    return { seeded: true, state: snapshot() };
  }
  /** Keep the words the player accepted in the map too. Unchecked rows stay in the map as they were. */
  function applyNotes(changes) {
    const set = changes && changes.set && typeof changes.set === 'object' ? changes.set : {};
    const clear = new Set(Array.isArray(changes?.clear) ? changes.clear : []);
    for (const m of saveRecords()) {
      if (Object.prototype.hasOwnProperty.call(set, m.id)) m.note = String(set[m.id] || '').slice(0, 2000);
      else if (clear.has(m.id)) m.note = originalNotes.get(m.id) || '';
    }
    if (!writeSave(STORAGE_KEY_NOTES, JSON.stringify(editedNotes()))) return { saved: false, state: snapshot() };
    paint();
    return { saved: true, state: snapshot() };
  }
  /** Take the changes the player accepted from Buoy into the map's own record. */
  function applyState(changes) {
    const add = new Set(Array.isArray(changes?.add) ? changes.add : []);
    const remove = new Set(Array.isArray(changes?.remove) ? changes.remove : []);
    const notes = changes?.notes && typeof changes.notes === 'object' ? changes.notes : {};
    const noteIds = Object.keys(notes);
    for (const m of saveRecords()) {
      if (add.has(m.id)) m.collected = true;
      if (remove.has(m.id)) m.collected = false;
      if (Object.prototype.hasOwnProperty.call(notes, m.id)) m.note = String(notes[m.id] || '').slice(0, 2000);
    }
    if (noteIds.length && !writeSave(STORAGE_KEY_NOTES, JSON.stringify(editedNotes()))) return { saved: false, state: snapshot() };
    if ((add.size || remove.size) && !saveProgress()) return { saved: false, state: snapshot() };
    paint();
    return { saved: true, state: snapshot() };
  }
  window.BuoyGucia = Object.freeze({ snapshot, meta, seed, applyNotes, applyState });
  window.addEventListener('message', event => {
    if (event.source !== window.parent) return;
    const d = event.data;
    if (!d || d.buoy !== request || typeof d.id !== 'number') return;
    let value, error = '';
    try {
      if (d.cmd === 'state') value = snapshot();
      else if (d.cmd === 'meta') value = Object.fromEntries((Array.isArray(d.value?.ids) ? d.value.ids : []).map(id => [id, meta(id)]));
      else if (d.cmd === 'seed') value = seed(d.value || {});
      else if (d.cmd === 'applyNotes') value = applyNotes(d.value || {});
      else if (d.cmd === 'applyState') value = applyState(d.value || {});
      else error = 'unknown request';
    } catch (e) {
      error = String(e && e.message || e);
    }
    window.parent.postMessage({ buoy: answer, id: d.id, ok: !error, value, error }, window.location.origin);
  });
})();
