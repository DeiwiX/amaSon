import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { CatalogoApi } from '../catalogo/catalogo.api';
import { verFicha } from '../catalogo/catalogo.page';
import { PackageService } from '../package/package.service';
import { ArticuloListado } from '../pedidos/pedidos.api';
import { Alerta, Almacen, AlmacenApi, Existencia, Movimiento, TipoMovimiento } from './almacen.api';
import { TIPO_MOVIMIENTO_TEXTOS, tal, tipoTexto } from './almacen.textos';

const TAM = 25;
type Pestana = 'existencias' | 'movimientos' | 'alertas';

/**
 * Almacén (RF-19, RF-20; `almacen.existencias_ver`): existencias de cada artículo por almacén,
 * historial de movimientos y alertas de existencias bajas (PI-100). Quien tiene
 * `almacen.movimientos_crear` registra entradas, salidas, ajustes, devoluciones, inventarios y
 * mermas; quien tiene `almacen.alertas_gestionar` atiende alertas y cambia el mínimo del artículo.
 */
@Component({
  selector: 'app-almacen-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './almacen.page.html',
  styleUrls: ['../pedidos/pedidos.css', '../catalogo/catalogo.css'],
})
export class AlmacenPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(AlmacenApi);
  private readonly catalogo = inject(CatalogoApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = tal;
  protected readonly tipoTexto = tipoTexto;
  protected readonly tipos = Object.keys(TIPO_MOVIMIENTO_TEXTOS) as TipoMovimiento[];
  protected readonly puedeMover = computed(() => this.auth.hasPermission('almacen.movimientos_crear'));
  protected readonly puedeAlertas = computed(() => this.auth.hasPermission('almacen.alertas_gestionar'));

  protected readonly pestana = signal<Pestana>('existencias');
  protected readonly almacenes = signal<Almacen[]>([]);
  protected readonly almacenId = signal('');
  protected readonly q = signal('');
  protected readonly soloBajas = signal(false);
  protected readonly estadoAlertas = signal<'abierta' | 'atendida'>('abierta');
  protected readonly pagina = signal(1);
  protected readonly total = signal(0);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly anyFilter = computed(() => !!(this.q() || this.almacenId() || this.soloBajas()));

  protected readonly existencias = signal<Existencia[]>([]);
  protected readonly movimientos = signal<Movimiento[]>([]);
  protected readonly alertas = signal<Alerta[]>([]);
  protected readonly abiertas = signal(0);

  // Formulario de movimiento
  protected readonly formAbierto = signal(false);
  protected readonly buscarArt = signal('');
  protected readonly opciones = signal<ArticuloListado[]>([]);
  protected readonly articulo = signal<{ id: string; codigo: string; nombre: string } | null>(null);
  protected readonly formAlmacen = signal('');
  protected readonly tipo = signal<TipoMovimiento>('entrada');
  protected readonly cantidad = signal('');
  protected readonly obs = signal('');
  protected readonly guardando = signal(false);
  protected readonly errores = signal<Record<string, string>>({});
  protected readonly errorForm = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  protected readonly umbral = signal('');
  /** Mínimo que se aplica ahora (el del artículo o el general), de ayuda en el campo. */
  protected readonly umbralActual = signal<number | null>(null);

  private timer: ReturnType<typeof setTimeout> | undefined;
  private timerArt: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    const buscar = inject(ActivatedRoute).snapshot.queryParamMap.get('buscar');
    if (buscar) this.q.set(buscar);
    this.api.almacenes().subscribe({ next: (p) => this.almacenes.set(p.datos), error: () => undefined });
    this.contarAlertas();
    this.load();
  }

  protected cambiarPestana(p: Pestana): void {
    this.pestana.set(p);
    this.pagina.set(1);
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    const fin = { error: (e: unknown) => { this.error.set(toApiError(e).title); this.loading.set(false); } };
    const pag = { pagina: this.pagina(), tam: TAM, almacen_id: this.almacenId() };
    const p = this.pestana();
    if (p === 'existencias') {
      this.api.existencias({ ...pag, buscar: this.q().trim(), con_alerta: this.soloBajas() }).subscribe({
        ...fin, next: (r) => { this.existencias.set(r.datos); this.total.set(r.total); this.loading.set(false); },
      });
    } else if (p === 'movimientos') {
      this.api.movimientos(pag).subscribe({
        ...fin, next: (r) => { this.movimientos.set(r.datos); this.total.set(r.total); this.loading.set(false); },
      });
    } else {
      this.api.alertas({ ...pag, estado: this.estadoAlertas() }).subscribe({
        ...fin, next: (r) => { this.alertas.set(r.datos); this.total.set(r.total); this.loading.set(false); },
      });
    }
  }

  protected onSearch(v: string): void {
    this.q.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.reload(), 300);
  }

  protected setAlmacen(v: string): void {
    this.almacenId.set(v);
    this.reload();
  }

  protected setSoloBajas(v: boolean): void {
    this.soloBajas.set(v);
    this.reload();
  }

  protected setEstadoAlertas(v: 'abierta' | 'atendida'): void {
    this.estadoAlertas.set(v);
    this.reload();
  }

  protected clear(): void {
    this.q.set('');
    this.almacenId.set('');
    this.soloBajas.set(false);
    this.reload();
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected atender(a: Alerta): void {
    this.api.atender(a.id).subscribe({
      next: () => { this.load(); this.contarAlertas(); },
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  /** Signo del movimiento en la tabla: + suma, − resta; el inventario muestra lo contado, sin signo. */
  protected variacion(m: Movimiento): number {
    if (m.tipo === 'entrada' || m.tipo === 'devolucion') return 1;
    if (m.tipo === 'salida' || m.tipo === 'merma') return -1;
    return m.tipo === 'ajuste' ? Math.sign(m.cantidad) : 0;
  }

  protected conSigno(m: Movimiento): string {
    const v = this.variacion(m);
    const n = Math.abs(m.cantidad);
    return v > 0 ? `+${n}` : v < 0 ? `−${n}` : String(n);
  }

  // ---- Movimiento ----

  /** Abre el formulario; desde una fila de existencias llega con el artículo y el almacén puestos. */
  protected abrirForm(e?: Existencia): void {
    this.formAbierto.set(true);
    this.errores.set({});
    this.errorForm.set(null);
    this.aviso.set(null);
    this.tipo.set('entrada');
    this.cantidad.set('');
    this.obs.set('');
    this.opciones.set([]);
    this.buscarArt.set('');
    this.articulo.set(e ? { id: e.articulo_id, codigo: e.articulo_codigo, nombre: e.articulo_nombre } : null);
    this.formAlmacen.set(e?.almacen_id || this.almacenId() || this.almacenes()[0]?.id || '');
    this.umbral.set('');
    this.umbralActual.set(e ? e.umbral : null);
    verFicha('mov-h');
  }

  protected cerrarForm(): void {
    this.formAbierto.set(false);
  }

  protected buscarArticulo(v: string): void {
    this.buscarArt.set(v);
    clearTimeout(this.timerArt);
    if (v.trim().length < 2) {
      this.opciones.set([]);
      return;
    }
    this.timerArt = setTimeout(() => {
      this.catalogo.list({ buscar: v.trim(), estado: 'alta', gestiona_stock: 'true', tam: 8 }).subscribe({
        next: (p) => this.opciones.set(p.datos),
        error: () => this.opciones.set([]),
      });
    }, 250);
  }

  protected elegir(a: ArticuloListado): void {
    this.articulo.set({ id: a.id, codigo: a.codigo, nombre: a.nombre });
    this.opciones.set([]);
    this.buscarArt.set('');
    this.umbral.set('');
    this.umbralActual.set(null);
  }

  protected etiquetaCantidad(): string {
    const t = this.tipo();
    return t === 'ajuste' ? tal('almacen.form_cantidad_ajuste') : t === 'inventario' ? tal('almacen.form_cantidad_inventario') : tal('almacen.form_cantidad');
  }

  protected registrar(): void {
    const art = this.articulo();
    const n = Number(this.cantidad().trim().replace(',', '.'));
    const errores: Record<string, string> = {};
    if (!art) errores['articulo_id'] = tal('almacen.form_articulo_ayuda');
    if (this.cantidad().trim() === '' || !Number.isInteger(n)) errores['cantidad'] = tal('almacen.form_cantidad');
    if (Object.keys(errores).length) {
      this.errores.set(errores);
      return;
    }
    this.guardando.set(true);
    this.errorForm.set(null);
    this.api.registrar({ almacen_id: this.formAlmacen(), articulo_id: art!.id, tipo: this.tipo(), cantidad: n, observaciones: this.obs().trim() || null }).subscribe({
      next: (r) => {
        this.guardando.set(false);
        this.errores.set({});
        let msg = r.variacion === 0 ? tal('almacen.sin_cambio') : tal('almacen.registrado', { n: r.existencias });
        if (r.alerta_id) msg += ' ' + tal('almacen.nueva_alerta');
        this.aviso.set(msg);
        this.cantidad.set('');
        this.obs.set('');
        this.load();
        this.contarAlertas();
      },
      error: (e) => {
        const err = toApiError(e);
        this.guardando.set(false);
        const campos: Record<string, string> = {};
        for (const [k, v] of Object.entries(err.fieldErrors ?? {})) campos[k] = Array.isArray(v) ? v.join(' ') : String(v);
        this.errores.set(campos);
        this.errorForm.set(err.title);
      },
    });
  }

  protected guardarUmbral(): void {
    const art = this.articulo();
    if (!art) return;
    const v = this.umbral().trim() === '' ? null : Number(this.umbral());
    if (v !== null && (!Number.isInteger(v) || v < 0)) {
      this.errores.set({ stock_minimo: tal('almacen.umbral') });
      return;
    }
    this.api.fijarUmbral(art.id, v).subscribe({
      next: (r) => {
        this.aviso.set(tal('almacen.umbral_guardado') + (r.alertas_abiertas.length ? ' ' + tal('almacen.nueva_alerta') : ''));
        this.load();
        this.contarAlertas();
      },
      error: (e) => this.errorForm.set(toApiError(e).title),
    });
  }

  private contarAlertas(): void {
    this.api.alertas({ estado: 'abierta', tam: 1 }).subscribe({ next: (r) => this.abiertas.set(r.total), error: () => undefined });
  }

  private reload(): void {
    this.pagina.set(1);
    this.load();
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
