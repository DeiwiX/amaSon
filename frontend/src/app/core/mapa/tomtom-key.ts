/**
 * [PROVISIONAL · PI-72] Clave de TomTom, leída de `tomtom.local.json` ({"key": "…"}), un archivo
 * local en `frontend/public/` que git ignora. Nunca va en el repositorio. Sin él, devuelve null.
 */
let key: Promise<string | null> | null = null;

export function loadTomTomKey(): Promise<string | null> {
  if (typeof fetch !== 'function' || typeof location === 'undefined' || !/^(https?|tauri):$/.test(location.protocol)) {
    return Promise.resolve(null);
  }
  key ??= fetch('tomtom.local.json')
    .then((r) => (r.ok ? r.json() : null))
    .then((j: { key?: string } | null) => j?.key?.trim() || null)
    .catch(() => null);
  return key;
}
