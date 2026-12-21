import { DatePipe, DecimalPipe } from '@angular/common';
import { HttpErrorResponse } from '@angular/common/http';
import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { concat, forkJoin, of } from 'rxjs';
import { catchError, last, map } from 'rxjs/operators';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { FlotaApi } from '../flota/flota.api';
import { PackageService } from '../package/package.service';
import { DecisionRuta, OrdenSinRuta, ParadaRuta, Planificacion, RutaDia, RutasApi, hoyLocal } from './rutas.api';
import { ClaveRutas, TEXTOS_RUTAS } from './rutas.textos';

/**
 * «Rutas» (ADR-0023, RN-25): las rutas de reparto de un día. Quien ve rutas (`reparto.rutas_ver`)
 * las consulta con sus paradas; quien las crea (`reparto.rutas_crear`) planifica el día, que es lo
 * que hace que cada repartidor vea la suya en «Mi reparto»; quien las modifica
 * (`reparto.rutas_modificar`) las inicia, las cierra y resuelve los envíos que llegan con las rutas
 * en marcha. Quien ve las pruebas de entrega (`reparto.pruebas_entrega_ver`) abre la foto del
 * justificante de una entrega fallida; los demás solo ven que la hay. La interfaz solo oculta:
 * protege el servidor (RNF-05).
 */
@Component({
  selector: 'app-rutas-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, DecimalPipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './rutas.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../logistica/logistica.css', './rutas.page.css'],
})
export class RutasPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(RutasApi);
  private readonly flota = inject(FlotaApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveRutas) => TEXTOS_RUTAS[k];
  protected readonly te = (k: string) => TEXTOS_RUTAS[k as ClaveRutas] ?? k;
  protected readonly puedeCrear = this.auth.hasPermission('reparto.rutas_crear');
  protected readonly puedeModificar = this.auth.hasPermission('reparto.rutas_modificar');
  protected readonly puedeVerFoto = this.auth.hasPermission('reparto.pruebas_entrega_ver');

  protected readonly hoy = hoyLocal();
  protected readonly fecha = signal(this.hoy);
  protected readonly rutas = signal<RutaDia[] | null>(null);
  protected readonly decisiones = signal<DecisionRuta[]>([]);
  protected readonly plan = signal<Planificacion | null>(null);
  protected readonly abierta = signal<string | null>(null);
  protected readonly loading = signal(true);
  protected readonly ocupado = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  /** Repartidores que se pueden elegir (Flota), por empleado. */
  protected readonly listaRepartidores = signal<{ id: string; nombre: string }[]>([]);
  protected readonly repartidores = signal<Record<string, string>>({});
  /** Ruta con el panel «Añadir envíos» abierto, envíos libres y marcados. */
  protected readonly anadiendo = signal<string | null>(null);
  protected readonly libres = signal<OrdenSinRuta[]>([]);
  protected readonly marcados = signal<ReadonlySet<string>>(new Set());
  private readonly vehiculos = signal<Record<string, string>>({});
  /** Foto del justificante abierta: ruta, parada y dirección local de la imagen. */
  protected readonly foto = signal<{ ruta: string; parada: number; url: string } | null>(null);

  protected readonly pendientes = computed(() => this.decisiones().filter((d) => d.estado === 'pendiente'));

  constructor() {
    this.cargarNombres();
    this.load();
    inject(DestroyRef).onDestroy(() => this.cerrarFoto());
  }

  /** Abre la foto del justificante de una entrega fallida (la pide al servidor cada vez). */
  protected verFoto(r: RutaDia, p: ParadaRuta): void {
    this.cerrarFoto();
    this.ocupar();
    this.api.justificante(p.id).subscribe({
      next: (blob) => {
        this.foto.set({ ruta: r.id, parada: p.orden, url: URL.createObjectURL(blob) });
        this.ocupado.set(false);
      },
      error: (e) => {
        // Con la respuesta en Blob, el problema del servidor no se lee: el estado basta.
        const estado = e instanceof HttpErrorResponse ? e.status : 0;
        if (estado === 403 || estado === 404) {
          this.error.set(this.t(estado === 403 ? 'rutas.foto_denegada' : 'rutas.foto_no_hay'));
          this.ocupado.set(false);
        } else {
          this.fallo(e);
        }
      },
    });
  }

  protected cerrarFoto(): void {
    const f = this.foto();
    if (f) URL.revokeObjectURL(f.url);
    this.foto.set(null);
  }

  protected repartidor(id: string): string {
    return this.repartidores()[id] ?? `#${id}`;
  }

  protected vehiculo(id: string): string {
    return this.vehiculos()[id] ?? `#${id}`;
  }

  protected hechas(r: RutaDia): number {
    return r.paradas.filter((p) => p.estado !== 'pendiente').length;
  }

  protected paradas(r: RutaDia) {
    return [...r.paradas].sort((a, b) => a.orden - b.orden);
  }

  protected editable(r: RutaDia): boolean {
    return this.puedeModificar && (r.estado === 'planificada' || r.estado === 'en_curso');
  }

  /** Paradas pendientes en orden: solo esas se pueden mover. */
  private pendientesDe(r: RutaDia): ParadaRuta[] {
    return this.paradas(r).filter((p) => p.estado === 'pendiente');
  }

  protected puedeMover(r: RutaDia, p: ParadaRuta, paso: -1 | 1): boolean {
    const ps = this.pendientesDe(r);
    const i = ps.findIndex((x) => x.id === p.id);
    return i >= 0 && i + paso >= 0 && i + paso < ps.length;
  }

  protected mover(r: RutaDia, p: ParadaRuta, paso: -1 | 1): void {
    const ps = this.pendientesDe(r);
    const destino = ps[ps.findIndex((x) => x.id === p.id) + paso];
    if (!destino) return;
    this.ocupar();
    this.api.moverParada(p.id, destino.orden).subscribe({
      next: (nueva) => this.reemplazar(nueva, 'rutas.cambiado'),
      error: (e) => this.fallo(e),
    });
  }

  protected cambiarRepartidor(r: RutaDia, repartidorId: string): void {
    if (!repartidorId || repartidorId === r.repartidor_id) return;
    this.ocupar();
    this.api.cambiarRepartidor(r.id, repartidorId).subscribe({
      next: (nueva) => this.reemplazar(nueva, 'rutas.repartidor_cambiado'),
      error: (e) => { this.fallo(e); this.load(); },
    });
  }

  protected abrirAnadir(r: RutaDia): void {
    if (this.anadiendo() === r.id) { this.anadiendo.set(null); return; }
    this.anadiendo.set(r.id);
    this.marcados.set(new Set());
    this.api.ordenesSinRuta().subscribe({
      next: (os) => this.libres.set(os),
      error: (e) => this.fallo(e),
    });
  }

  protected marcar(id: string, si: boolean): void {
    this.marcados.update((m) => { const n = new Set(m); if (si) n.add(id); else n.delete(id); return n; });
  }

  /** Añade los envíos marcados uno detrás de otro: cada uno entra en el hueco que menos alarga la ruta. */
  protected anadirMarcados(r: RutaDia): void {
    const ids = [...this.marcados()];
    if (!ids.length) return;
    this.ocupar();
    let fuera = false;
    concat(...ids.map((id) => this.api.anadirParada(r.id, id))).pipe(
      map((x) => { fuera ||= x.fuera_de_ruta; return x.ruta; }),
      last(),
    ).subscribe({
      next: (nueva) => {
        this.reemplazar(nueva, 'rutas.envios_anadidos');
        if (fuera) this.aviso.set(`${this.t('rutas.envios_anadidos')}. ${this.t('rutas.fuera_de_ruta')}`);
        this.anadiendo.set(null);
        this.abierta.set(r.id);
      },
      error: (e) => { this.fallo(e); this.load(); },
    });
  }

  private reemplazar(nueva: RutaDia, aviso: ClaveRutas): void {
    this.rutas.update((rs) => (rs ?? []).map((x) => (x.id === nueva.id ? nueva : x)));
    this.ocupado.set(false);
    this.aviso.set(this.t(aviso));
  }

  protected cambiarFecha(v: string): void {
    if (!v) return;
    this.fecha.set(v);
    this.plan.set(null);
    this.load();
  }

  protected alternar(id: string): void {
    this.abierta.update((a) => (a === id ? null : id));
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    forkJoin({
      rutas: this.api.rutas(this.fecha()),
      decisiones: this.api.decisiones().pipe(catchError(() => of([] as DecisionRuta[]))),
    }).subscribe({
      next: ({ rutas, decisiones }) => {
        this.rutas.set(rutas);
        this.decisiones.set(decisiones);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected planificar(): void {
    this.ocupar();
    this.api.planificar(this.fecha()).subscribe({
      next: (p) => {
        this.plan.set(p);
        this.ocupado.set(false);
        this.load();
      },
      error: (e) => this.fallo(e),
    });
  }

  protected cambiar(r: RutaDia, accion: 'iniciar' | 'cerrar'): void {
    this.ocupar();
    this.api.cambiar(r.id, accion).subscribe({
      next: (nueva) => this.reemplazar(nueva, 'rutas.cambiado'),
      error: (e) => this.fallo(e),
    });
  }

  protected resolver(d: DecisionRuta, accion: 'aceptar' | 'posponer'): void {
    this.ocupar();
    this.api.resolver(d.id, accion).subscribe({
      next: () => {
        this.ocupado.set(false);
        this.aviso.set(this.t('rutas.resuelta'));
        this.load();
      },
      error: (e) => this.fallo(e),
    });
  }

  private ocupar(): void {
    this.ocupado.set(true);
    this.error.set(null);
    this.aviso.set(null);
  }

  private fallo(e: unknown): void {
    const err = toApiError(e);
    this.error.set(err.detail ? `${err.title}: ${err.detail}` : err.title);
    this.ocupado.set(false);
  }

  /** Nombres del repartidor y la matrícula, si la cuenta puede verlos en Flota; si no, el id. */
  private cargarNombres(): void {
    this.flota.repartidores().pipe(
      catchError(() => of([])),
    ).subscribe((rs) => {
      this.repartidores.set(Object.fromEntries(rs.map((r) => [r.empleado_id, r.nombre])));
      this.listaRepartidores.set(rs.filter((r) => !r.ausente_hoy).map((r) => ({ id: r.empleado_id, nombre: r.nombre })));
    });
    this.flota.vehiculos({ tam: 200 }).pipe(
      map((p) => Object.fromEntries(p.datos.map((v) => [v.id, v.matricula]))),
      catchError(() => of({})),
    ).subscribe((m) => this.vehiculos.set(m));
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
