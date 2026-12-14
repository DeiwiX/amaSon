import { vanState } from './mock-backend';

/**
 * [PROVISIONAL · PI-72] Ruta de la furgoneta simulada con TomTom (Routing API, tráfico real).
 *
 * - La clave NO va en el repositorio: se lee de `tomtom.local.json` ({"key": "…"}), un archivo local
 *   que cada uno crea en `frontend/public/` y que git ignora. Sin él, todo sigue como antes (línea a 30 km/h).
 * - La furgoneta sigue siendo simulada (RF-40, RF-48): TomTom solo da el recorrido por calles y el
 *   tiempo con tráfico, del que sale la velocidad (x1).
 * - Se pide como mucho una ruta cada 5 minutos para no gastar la cuota gratuita.
 */
const EVERY_MS = 5 * 60_000;
let key: Promise<string | null> | null = null;
let lastAsk = 0;

function loadKey(): Promise<string | null> {
  if (typeof fetch !== 'function' || typeof location === 'undefined' || !location.protocol.startsWith('http') && !location.protocol.startsWith('tauri')) {
    return Promise.resolve(null);
  }
  return fetch('tomtom.local.json')
    .then((r) => (r.ok ? r.json() : null))
    .then((j: { key?: string } | null) => (j?.key?.trim() ? j.key.trim() : null))
    .catch(() => null);
}

export function refreshTomTomRoute(stops: [number, number][], now = Date.now()): void {
  if (now - lastAsk < EVERY_MS) return;
  lastAsk = now;
  key ??= loadKey();
  void key.then(async (k) => {
    if (!k) return;
    const where = stops.map(([lat, lng]) => `${lat},${lng}`).join(':');
    const url = `https://api.tomtom.com/routing/1/calculateRoute/${where}/json?key=${encodeURIComponent(k)}&traffic=true&travelMode=van&routeType=fastest`;
    try {
      const r = await fetch(url);
      if (!r.ok) return;
      const j = await r.json();
      const route = j?.routes?.[0];
      const s = route?.summary;
      const points: [number, number][] = (route?.legs ?? []).flatMap((l: { points: { latitude: number; longitude: number }[] }) =>
        l.points.map((p) => [p.latitude, p.longitude] as [number, number]));
      if (!s?.travelTimeInSeconds || !s?.lengthInMeters || points.length < 2) return;
      Object.assign(vanState, {
        route: points,
        mps: s.lengthInMeters / s.travelTimeInSeconds,
        since: Date.now(),
        source: 'tomtom',
        trafficDelayS: s.trafficDelayInSeconds ?? 0,
      });
    } catch {
      // Sin red o sin cuota: se queda la ruta que hubiera.
    }
  });
}
