import { ChangeDetectionStrategy, Component, ElementRef, OnDestroy, afterNextRender, effect, input, viewChild } from '@angular/core';
import * as L from 'leaflet';
import { loadTomTomKey } from '../../core/mapa/tomtom-key';
import type { Tracking } from './tracking.api';

type LatLng = [number, number];

/**
 * Mapa base 2D de Sevilla en teselas (zoom 13–17) generado con amason-mapa/scripts/teselas.py
 * a partir de OpenStreetMap, con la paleta de amaSón. Cada tesela mide 512 px y se muestra a 256:
 * se ve nítida en pantallas de alta densidad y en cada nivel de zoom.
 */
const BASE_2D = {
  url: 'mapa/teselas/{z}/{x}/{y}.webp',
  bounds: [[37.355, -6.028], [37.412, -5.934]] as L.LatLngBoundsLiteral,
  minZoom: 13,
  maxNativeZoom: 17,
};

/** Centro logístico de Málaga, la única sede (PI-34, ADR-0023): vista inicial antes de tener ruta. */
const VISTA_INICIAL: LatLng = [36.7213, -4.4214];

// [PROPUESTA · RF-135, RN-26]
const ICONOS_ESPERA = {
  almacen: L.divIcon({
    className: '',
    html: '<span class="store"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 10l9-6 9 6v10H3z"/><path d="M8 20v-7h8v7m-8-4h8"/></svg></span>',
    iconSize: [30, 30], iconAnchor: [15, 15],
  }),
  origen: L.divIcon({
    className: '',
    html: '<span class="origin"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7l8-4 8 4v10l-8 4-8-4z"/><path d="m4 7 8 4 8-4M12 11v10M8 5l8 4"/></svg></span>',
    iconSize: [30, 30], iconAnchor: [15, 15],
  }),
};

/**
 * Mapa de seguimiento con Leaflet. Base: mapa 2D propio de Sevilla (datos de OpenStreetMap) con la
 * paleta de amaSón; fuera de su zona, teselas de OpenStreetMap teñidas con la misma paleta.
 *
 * Movimiento fluido: cada actualización trae la nueva posición y el recorrido pendiente.
 * Entre una y otra, la furgoneta avanza a velocidad constante POR LAS CALLES del recorrido
 * anterior (no en línea recta), y la línea pendiente se va recortando detrás de ella.
 */
@Component({
  selector: 'app-live-map',
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './live-map.html',
  styleUrl: './live-map.css',
})
export class LiveMap implements OnDestroy {
  readonly vehicle = input<{ lat: number; lng: number } | null>(null);
  readonly destination = input<{ lat: number; lng: number } | null>(null);
  readonly waitingAt = input<Tracking['waitingAt']>(null);
  readonly path = input<LatLng[]>([]);
  /** Lo que tarda en recorrer el tramo entre dos actualizaciones (igual que el intervalo de refresco). */
  readonly durationMs = input(4000);

  private readonly el = viewChild.required<ElementRef<HTMLDivElement>>('map');
  private map?: L.Map;
  private van?: L.Marker;
  private dest?: L.Marker;
  private waitingMarker?: L.Marker;
  private casing?: L.Polyline;
  private line?: L.Polyline;
  private fitted = false;

  /** Posición que se ve ahora mismo (puede ir a mitad de animación). */
  private shown: LatLng | null = null;
  /** Recorrido pendiente de la última actualización: por aquí se anima el siguiente tramo. */
  private lastPath: LatLng[] = [];
  private frame = 0;
  private readonly reducedMotion = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  constructor() {
    afterNextRender(() => {
      const base = L.latLngBounds(BASE_2D.bounds);
      this.map = L.map(this.el().nativeElement, {
        // Sin encajar el mapa en la zona del mapa propio: el reparto es en Málaga (ADR-0023) y,
        // fuera de esa zona, se ven las teselas generales.
        zoomControl: false, attributionControl: true, scrollWheelZoom: false,
        minZoom: 5, maxZoom: 19,
      });
      L.control.zoom({ position: 'bottomright' }).addTo(this.map);
      this.map.attributionControl.setPrefix(false);
      L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
        maxZoom: 19,
        className: 'osm-tiles',
        attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> · mapa amaSón · rutas <a href="https://project-osrm.org/">OSRM</a> / <a href="https://www.tomtom.com/">TomTom</a>',
      }).addTo(this.map);
      // Nuestro mapa va en su propio panel: encima de las teselas OSM y debajo de la ruta y los marcadores.
      this.map.createPane('base2d').style.zIndex = '250';
      L.tileLayer(BASE_2D.url, {
        pane: 'base2d', bounds: base, tileSize: 256, minZoom: BASE_2D.minZoom, maxNativeZoom: BASE_2D.maxNativeZoom, maxZoom: 19,
      }).addTo(this.map);
      // Nombres de calles al acercar (zoom 15+): capa transparente de TomTom, solo si hay clave local.
      // [PROVISIONAL · PI-72]
      this.map.createPane('labels').style.zIndex = '350';
      void loadTomTomKey().then((key) => {
        if (!key || !this.map) return;
        L.tileLayer(`https://api.tomtom.com/map/1/tile/labels/main/{z}/{x}/{y}.png?key=${encodeURIComponent(key)}&tileSize=512&language=es-ES`, {
          pane: 'labels', tileSize: 512, zoomOffset: -1, minZoom: 15, maxZoom: 19, className: 'street-labels',
        }).addTo(this.map);
      });
      this.map.setView(VISTA_INICIAL, 13);
      this.update();
    });
    effect(() => {
      this.vehicle();
      this.destination();
      this.waitingAt();
      this.path();
      this.update();
    });
  }

  private update(): void {
    const map = this.map;
    if (!map) return;
    const path = this.path();
    const v = this.vehicle();
    const d = this.destination();
    const w = this.waitingAt();

    if (w) {
      const location: LatLng = [w.lat, w.lng];
      const moved = !this.waitingMarker?.getLatLng().equals(location);
      const icon = ICONOS_ESPERA[w.kind];
      const title = w.name ?? w.place ?? '';
      if (!this.waitingMarker) {
        this.waitingMarker = L.marker(location, { icon, title, keyboard: false }).addTo(map);
      } else {
        if (moved) this.waitingMarker.setLatLng(location);
        if (this.waitingMarker.options.icon !== icon) this.waitingMarker.setIcon(icon);
        this.waitingMarker.options.title = title;
        this.waitingMarker.getElement()?.setAttribute('title', title);
      }
      if (!v && moved) map.setView(location, 15);
    } else {
      this.waitingMarker?.remove();
      this.waitingMarker = undefined;
    }

    if (d && !this.dest) {
      this.dest = L.marker([d.lat, d.lng], {
        icon: L.divIcon({ className: '', html: '<span class="dest"></span>', iconSize: [16, 16], iconAnchor: [8, 8] }),
        title: 'Destino aproximado',
        keyboard: false,
      }).addTo(map);
    }

    if (!v) return;
    const target: LatLng = [v.lat, v.lng];
    if (!this.van) {
      this.van = L.marker(target, {
        icon: L.divIcon({ className: '', html: '<span class="van"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M1 6h13v10H1z"/><path d="M14 9h4l3 3v4h-7"/><circle cx="5.5" cy="18" r="2"/><circle cx="17.5" cy="18" r="2"/></svg></span>', iconSize: [30, 30], iconAnchor: [15, 15] }),
        title: 'Repartidor',
        keyboard: false,
        zIndexOffset: 1000,
      }).addTo(map);
      this.shown = target;
      this.drawLine([target, ...path.slice(1)]);
    } else if (this.shown && !same(this.shown, target)) {
      this.animate(this.shown, target, path);
    } else {
      this.drawLine([this.shown ?? target, ...path.slice(1)]);
    }
    this.lastPath = path;

    if (!this.fitted && path.length > 1) {
      map.fitBounds(L.latLngBounds(path), { padding: [40, 40], maxZoom: 16 });
      this.fitted = true;
    } else if (!this.fitted) {
      map.setView(target, 15);
      this.fitted = true;
    }
  }

  /** Lleva la furgoneta de `from` a `to` siguiendo las calles del recorrido anterior, a velocidad constante. */
  private animate(from: LatLng, to: LatLng, nextPath: LatLng[]): void {
    cancelAnimationFrame(this.frame);
    const route = streetsBetween(this.lastPath, from, to);
    const rest = nextPath.slice(1);
    if (this.reducedMotion) {
      this.place(to, [to, ...rest]);
      return;
    }
    const cum = cumulative(route);
    const total = cum[cum.length - 1];
    const start = performance.now();
    const duration = this.durationMs();
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / duration);
      const dist = t * total;
      let k = 1;
      while (k < cum.length - 1 && cum[k] < dist) k++;
      const segLen = cum[k] - cum[k - 1] || 1;
      const f = Math.min(1, Math.max(0, (dist - cum[k - 1]) / segLen));
      const pos: LatLng = [route[k - 1][0] + (route[k][0] - route[k - 1][0]) * f, route[k - 1][1] + (route[k][1] - route[k - 1][1]) * f];
      this.place(pos, [pos, ...route.slice(k), ...rest]);
      if (t < 1) this.frame = requestAnimationFrame(step);
      else this.map?.panInside(L.latLng(to), { padding: [70, 70], animate: true, duration: 0.8 } as L.PanOptions);
    };
    this.frame = requestAnimationFrame(step);
  }

  private place(pos: LatLng, line: LatLng[]): void {
    this.shown = pos;
    this.van?.setLatLng(pos);
    this.drawLine(line);
  }

  /** Línea pendiente con un borde blanco debajo, para que destaque sobre el mapa gris. */
  private drawLine(points: LatLng[]): void {
    if (!this.map || points.length < 2) return;
    if (this.line && this.casing) {
      this.casing.setLatLngs(points);
      this.line.setLatLngs(points);
      return;
    }
    this.casing = L.polyline(points, { color: '#ffffff', weight: 9, opacity: 0.9, lineCap: 'round', lineJoin: 'round', interactive: false }).addTo(this.map);
    this.line = L.polyline(points, { color: '#10294d', weight: 4.5, opacity: 0.95, lineCap: 'round', lineJoin: 'round', interactive: false }).addTo(this.map);
  }

  ngOnDestroy(): void {
    cancelAnimationFrame(this.frame);
    this.map?.remove();
  }
}

function same(a: LatLng, b: LatLng): boolean {
  return Math.abs(a[0] - b[0]) < 1e-7 && Math.abs(a[1] - b[1]) < 1e-7;
}

/** Distancia aproximada en metros (suficiente para repartir la velocidad a lo largo del tramo). */
function meters(a: LatLng, b: LatLng): number {
  const dy = (b[0] - a[0]) * 111_320;
  const dx = (b[1] - a[1]) * 111_320 * Math.cos((a[0] * Math.PI) / 180);
  return Math.hypot(dx, dy);
}

function cumulative(points: LatLng[]): number[] {
  const out = [0];
  for (let i = 1; i < points.length; i++) out.push(out[i - 1] + meters(points[i - 1], points[i]));
  return out;
}

function nearest(points: LatLng[], p: LatLng, from = 0): number {
  let best = from;
  let bestD = Infinity;
  for (let i = from; i < points.length; i++) {
    const d = meters(points[i], p);
    if (d < bestD) { bestD = d; best = i; }
  }
  return best;
}

/**
 * Tramo de calles entre la posición que se ve y la nueva, sacado del recorrido anterior.
 * Si no encaja (cambio de ruta, salto grande), se usa la línea recta.
 */
function streetsBetween(path: LatLng[], from: LatLng, to: LatLng): LatLng[] {
  if (path.length < 2) return [from, to];
  const i0 = nearest(path, from);
  const i1 = nearest(path, to, i0);
  if (meters(path[i1], to) > 150 || i1 - i0 > 400) return [from, to];
  return [from, ...path.slice(i0 + 1, i1 + 1), to];
}
