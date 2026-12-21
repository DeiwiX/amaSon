import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { ArticuloCatalogo, CatalogoApi } from '../catalogo/catalogo.api';
import { PackageService } from '../package/package.service';
import { Alerta, Almacen, AlmacenApi, EstadoAlerta, Existencia, Movimiento, TipoMovimiento, Ubicacion } from './almacen.api';
import { AlmacenesGestion } from './almacenes-gestion';
import {
  ClaveAlmacen,
  TIPO_MOVIMIENTO_TEXTOS,
  USO_UBICACION_TEXTOS,
  conSigno,
  errorAlmacen,
  etiquetaCantidad,
  fechaHora,
  origenTexto,
  tal,
  tipoTexto,
  variacionDe,
} from './almacen.textos';

export type PestanaAlmacen = 'existencias' | 'movimientos' | 'alertas' | 'almacenes';
const PESTANAS: PestanaAlmacen[] = ['existencias', 'movimientos', 'alertas', 'almacenes'];
const TAM = 25;

/** Artículo elegido en el panel lateral. */
export interface ArticuloElegido {
  id: string;
  codigo: string;
  nombre: string;
}

/**
 * Almacén (RF-30, RF-31, RF-114, RF-117; PI-19, PI-22, PI-100). Basada en la pantalla de juanjito05
 * (PR 101). Existencias por artículo y almacén, historial de movimientos, alertas de existencias
 * bajas y la pestaña «Almacenes» con sus ubicaciones (`AlmacenesGestion`). Quien tiene `almacen.movimientos_crear` registra entradas, salidas, ajustes, devoluciones,
 * recuentos y mermas; quien tiene `almacen.alertas_gestionar` atiende alertas y cambia el mínimo del
 * artículo. La interfaz solo oculta: el servidor decide (RNF-05). Los movimientos no se cambian ni se
 * borran (RNF-08).
 */
@Component({
  selector: 'app-almacen-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, AlmacenesGestion],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './almacen.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './almacen.css'],
})
export class AlmacenPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(AlmacenApi);
  private readonly catalogo = inject(CatalogoApi);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveAlmacen, d?: Record<string, string | number>) => tal(k, d);
  protected readonly tipoTexto = tipoTexto;
  protected readonly origenTexto = origenTexto;
  protected readonly fechaHora = fechaHora;
  protected readonly conSigno = conSigno;
  protected readonly variacionDe = variacionDe;
  protected readonly etiquetaCantidad = etiquetaCantidad;
  protected readonly tipos = Object.keys(TIPO_MOVIMIENTO_TEXTOS) as TipoMovimiento[];
  protected readonly pestanas = PESTANAS;

  protected readonly puede = {
    mover: this.auth.hasPermission('almacen.movimientos_crear'),
    alertas: this.auth.hasPermission('almacen.alertas_gestionar'),
    /** «Pedir al proveedor» desde una alerta (RF-113, RF-117; QA-30). */
    pedirCompra: this.auth.hasPermission('compras.pedidos_crear'),
  };

  protected readonly pestana = signal<PestanaAlmacen>(this.pestanaInicial());
  protected readonly almacenes = signal<Almacen[]>([]);
  protected readonly almacenesCargados = signal(false);
  /** Con un solo almacén no hace falta el filtro (hoy hay uno, §1 de requisitos). */
  protected readonly variosAlmacenes = computed(() => this.almacenes().length > 1);
  protected readonly almacenId = signal('');

  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly pagina = signal(1);
  protected readonly total = signal(0);
  protected readonly paginas = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));

  // ---- Existencias ----
  protected readonly q = signal('');
  protected readonly soloBajas = signal(false);
  protected readonly existencias = signal<Existencia[]>([]);
  protected readonly hayFiltros = computed(() => !!(this.q() || this.almacenId() || this.soloBajas()));

  // ---- Movimientos ----
  protected readonly movimientos = signal<Movimiento[]>([]);
  protected readonly articuloFiltro = signal<ArticuloElegido | null>(null);
  protected readonly tipoFiltro = signal<TipoMovimiento | ''>('');
  protected readonly desde = signal('');
  protected readonly hasta = signal('');

  // ---- Alertas ----
  protected readonly alertas = signal<Alerta[]>([]);
  protected readonly estadoAlertas = signal<EstadoAlerta>('abierta');
  protected readonly abiertas = signal(0);

  // ---- Panel lateral: artículo, movimiento y mínimo ----
  protected readonly panelAbierto = signal(false);
  protected readonly articulo = signal<ArticuloElegido | null>(null);
  /** Existencias del artículo elegido en el almacén del formulario, si las hay. */
  protected readonly existenciaSel = signal<Existencia | null>(null);
  protected readonly buscarArt = signal('');
  protected readonly opciones = signal<ArticuloCatalogo[]>([]);
  protected readonly formAlmacen = signal('');
  protected readonly tipo = signal<TipoMovimiento>('entrada');
  protected readonly cantidad = signal('');
  protected readonly obs = signal('');
  protected readonly guardando = signal(false);
  protected readonly errores = signal<Record<string, string>>({});
  protected readonly errorPanel = signal<string | null>(null);
  protected readonly avisoPanel = signal<string | null>(null);
  protected readonly umbral = signal('');
  /** Ubicaciones del almacén del formulario (PI-18: «dentro de lo posible»). */
  protected readonly ubicaciones = signal<Ubicacion[]>([]);
  protected readonly ubicacionId = signal('');
  protected readonly usoTexto = (t: string) => USO_UBICACION_TEXTOS[t as keyof typeof USO_UBICACION_TEXTOS] ?? t;

  private timer: ReturnType<typeof setTimeout> | undefined;
  private timerArt: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    const buscar = this.route.snapshot.queryParamMap.get('buscar');
    if (buscar) this.q.set(buscar);
    this.recargarAlmacenes();
    this.contarAlertas();
    this.cargar();
  }

  /** Almacenes de alta para filtros y formulario; también al cambiarlos en la pestaña «Almacenes». */
  protected recargarAlmacenes(): void {
    this.api.almacenes().subscribe({
      next: (p) => {
        this.almacenes.set(p.datos);
        this.almacenesCargados.set(true);
      },
      error: () => this.almacenesCargados.set(true),
    });
  }

  private pestanaInicial(): PestanaAlmacen {
    const pedida = this.route.snapshot.queryParamMap.get('pestana') as PestanaAlmacen | null;
    return pedida && PESTANAS.includes(pedida) ? pedida : 'existencias';
  }

  protected nombrePestana(p: PestanaAlmacen): string {
    return tal(`almacen.pestana_${p}`);
  }

  protected cambiarPestana(p: PestanaAlmacen): void {
    if (p === this.pestana()) return;
    this.pestana.set(p);
    this.notice.set(null);
    this.router.navigate([], { relativeTo: this.route, queryParams: { pestana: p }, queryParamsHandling: 'merge', replaceUrl: true });
    this.recargar();
  }

  protected cargar(): void {
    this.loading.set(true);
    this.error.set(null);
    const pag = { pagina: this.pagina(), tam: TAM, almacen_id: this.almacenId() };
    const fallo = (e: unknown) => {
      this.error.set(errorAlmacen(e).texto);
      this.loading.set(false);
    };
    const fin = <T>(lista: (d: T[]) => void) => (r: { datos: T[]; total: number }) => {
      lista(r.datos);
      this.total.set(r.total);
      this.loading.set(false);
    };
    switch (this.pestana()) {
      case 'existencias':
        this.api.existencias({ ...pag, buscar: this.q().trim(), con_alerta: this.soloBajas() })
          .subscribe({ next: fin<Existencia>((d) => this.existencias.set(d)), error: fallo });
        return;
      case 'movimientos':
        this.api.movimientos({ ...pag, articulo_id: this.articuloFiltro()?.id, tipo: this.tipoFiltro(), desde: this.desde(), hasta: this.hasta() })
          .subscribe({ next: fin<Movimiento>((d) => this.movimientos.set(d)), error: fallo });
        return;
      case 'alertas':
        this.api.alertas({ ...pag, estado: this.estadoAlertas() })
          .subscribe({ next: fin<Alerta>((d) => this.alertas.set(d)), error: fallo });
        return;
      case 'almacenes':
        // La pestaña la lleva `AlmacenesGestion`, con su propia carga.
        this.loading.set(false);
        return;
    }
  }

  private recargar(): void {
    this.pagina.set(1);
    this.cargar();
  }

  protected irAPagina(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.paginas()));
    this.cargar();
  }

  protected cuenta(): string {
    const n = this.total();
    const [uno, varios]: [ClaveAlmacen, ClaveAlmacen] =
      this.pestana() === 'existencias' ? ['almacen.existencias_una', 'almacen.existencias_varias']
        : this.pestana() === 'movimientos' ? ['almacen.movimientos_uno', 'almacen.movimientos_varios']
          : ['almacen.alertas_una', 'almacen.alertas_varias'];
    return `${n} ${tal(n === 1 ? uno : varios)}`;
  }

  // ---------- Filtros ----------

  protected setBuscar(v: string): void {
    this.q.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.recargar(), 300);
  }

  protected setAlmacen(v: string): void {
    this.almacenId.set(v);
    this.recargar();
  }

  protected setSoloBajas(v: boolean): void {
    this.soloBajas.set(v);
    this.recargar();
  }

  protected setTipoFiltro(v: string): void {
    this.tipoFiltro.set(v as TipoMovimiento | '');
    this.recargar();
  }

  protected setFecha(campo: 'desde' | 'hasta', v: string): void {
    (campo === 'desde' ? this.desde : this.hasta).set(v);
    this.recargar();
  }

  protected setEstadoAlertas(v: string): void {
    this.estadoAlertas.set(v as EstadoAlerta);
    this.recargar();
  }

  protected quitarArticuloFiltro(): void {
    this.articuloFiltro.set(null);
    this.recargar();
  }

  protected quitarFiltros(): void {
    this.q.set('');
    this.almacenId.set('');
    this.soloBajas.set(false);
    this.articuloFiltro.set(null);
    this.tipoFiltro.set('');
    this.desde.set('');
    this.hasta.set('');
    this.recargar();
  }

  /** Desde el panel: historial de ese artículo. */
  protected verMovimientos(a: ArticuloElegido): void {
    this.articuloFiltro.set(a);
    this.tipoFiltro.set('');
    this.desde.set('');
    this.hasta.set('');
    this.cerrarPanel();
    if (this.pestana() === 'movimientos') this.recargar();
    else this.cambiarPestana('movimientos');
  }

  // ---------- Alertas ----------

  protected atender(a: Alerta): void {
    this.notice.set(null);
    this.api.atender(a.id).subscribe({
      next: () => {
        this.notice.set(tal('almacen.alerta_atendida'));
        this.cargar();
        this.contarAlertas();
      },
      error: (e) => this.error.set(errorAlmacen(e).texto),
    });
  }

  /** Abre el panel del artículo de la alerta, para cambiar su mínimo. */
  protected cambiarMinimo(a: Alerta): void {
    this.abrirPanel({ id: a.articulo_id, codigo: a.articulo_codigo, nombre: a.articulo_nombre }, a.almacen_id);
  }

  private contarAlertas(): void {
    this.api.alertas({ estado: 'abierta', tam: 1 }).subscribe({ next: (r) => this.abiertas.set(r.total), error: () => undefined });
  }

  // ---------- Panel lateral ----------

  /** Desde una fila de existencias llega con el artículo y el almacén puestos. */
  protected abrirDesdeExistencia(e: Existencia): void {
    this.abrirPanel({ id: e.articulo_id, codigo: e.articulo_codigo, nombre: e.articulo_nombre }, e.almacen_id, e);
  }

  protected abrirPanel(a: ArticuloElegido | null = null, almacenId = '', existencia: Existencia | null = null): void {
    this.panelAbierto.set(true);
    this.errores.set({});
    this.errorPanel.set(null);
    this.avisoPanel.set(null);
    this.tipo.set('entrada');
    this.cantidad.set('');
    this.obs.set('');
    this.opciones.set([]);
    this.buscarArt.set('');
    this.umbral.set('');
    this.articulo.set(a);
    this.formAlmacen.set(almacenId || this.almacenId() || this.almacenes()[0]?.id || '');
    this.existenciaSel.set(existencia);
    if (a && !existencia) this.refrescarExistencia();
    this.cargarUbicaciones();
    setTimeout(() => document.getElementById('panel-h')?.scrollIntoView?.({ behavior: 'smooth', block: 'nearest' }));
  }

  protected cerrarPanel(): void {
    this.panelAbierto.set(false);
  }

  protected setFormAlmacen(v: string): void {
    this.formAlmacen.set(v);
    this.refrescarExistencia();
    this.cargarUbicaciones();
  }

  private cargarUbicaciones(): void {
    this.ubicacionId.set('');
    this.ubicaciones.set([]);
    if (!this.puede.mover || !this.formAlmacen()) return;
    this.api.almacen(this.formAlmacen()).subscribe({ next: (f) => this.ubicaciones.set(f.ubicaciones), error: () => undefined });
  }

  /** Vuelve a pedir las existencias del artículo elegido en el almacén del formulario. */
  private refrescarExistencia(): void {
    const a = this.articulo();
    if (!a || !this.formAlmacen()) {
      this.existenciaSel.set(null);
      return;
    }
    this.api.existencias({ articulo_id: a.id, almacen_id: this.formAlmacen(), tam: 1 }).subscribe({
      next: (p) => this.existenciaSel.set(p.datos[0] ?? null),
      error: () => this.existenciaSel.set(null),
    });
  }

  protected buscarArticulo(v: string): void {
    this.buscarArt.set(v);
    clearTimeout(this.timerArt);
    if (v.trim().length < 2) {
      this.opciones.set([]);
      return;
    }
    this.timerArt = setTimeout(() => {
      // Solo los artículos que amaSón guarda en su almacén (PI-16): los de dropshipping no tienen existencias.
      this.catalogo.articulos({ buscar: v.trim(), tam: 20 }).subscribe({
        next: (p) => this.opciones.set(p.datos.filter((x) => x.gestiona_stock && x.estado === 'alta').slice(0, 8)),
        error: () => this.opciones.set([]),
      });
    }, 250);
  }

  protected elegir(a: ArticuloElegido): void {
    this.articulo.set({ id: a.id, codigo: a.codigo, nombre: a.nombre });
    this.opciones.set([]);
    this.buscarArt.set('');
    this.umbral.set('');
    this.errores.update(({ articulo_id: _quitado, ...resto }) => resto);
    this.refrescarExistencia();
  }

  protected quitarArticulo(): void {
    this.articulo.set(null);
    this.existenciaSel.set(null);
  }

  protected setTipo(v: string): void {
    this.tipo.set(v as TipoMovimiento);
  }

  protected registrar(): void {
    const art = this.articulo();
    const texto = this.cantidad().trim();
    const n = Number(texto);
    const errores: Record<string, string> = {};
    if (!art) errores['articulo_id'] = tal('almacen.form_articulo_falta');
    if (texto === '' || !Number.isInteger(n)) errores['cantidad'] = tal('almacen.form_cantidad_falta');
    this.errores.set(errores);
    if (Object.keys(errores).length) return;
    this.guardando.set(true);
    this.errorPanel.set(null);
    this.avisoPanel.set(null);
    this.api.registrar({ almacen_id: this.formAlmacen(), articulo_id: art!.id, tipo: this.tipo(), cantidad: n, ubicacion_id: this.ubicacionId() || null, observaciones: this.obs().trim() || null }).subscribe({
      next: (r) => {
        this.guardando.set(false);
        let msg = r.id ? tal('almacen.registrado', { n: r.existencias }) : tal('almacen.sin_cambio');
        if (r.alerta_id) msg += ' ' + tal('almacen.nueva_alerta');
        this.avisoPanel.set(msg);
        this.cantidad.set('');
        this.obs.set('');
        this.refrescarExistencia();
        this.cargar();
        this.contarAlertas();
      },
      error: (e) => {
        this.guardando.set(false);
        const { campo, texto: t } = errorAlmacen(e);
        if (campo) this.errores.set({ [campo]: t });
        else this.errorPanel.set(t);
      },
    });
  }

  protected guardarUmbral(): void {
    const art = this.articulo();
    if (!art) return;
    const texto = this.umbral().trim();
    const v = texto === '' ? null : Number(texto);
    if (v !== null && (!Number.isInteger(v) || v < 0)) {
      this.errores.set({ stock_minimo: tal('almacen.umbral_falta') });
      return;
    }
    this.errores.set({});
    this.errorPanel.set(null);
    this.api.fijarUmbral(art.id, v).subscribe({
      next: (r) => {
        this.avisoPanel.set(tal('almacen.umbral_guardado') + (r.alertas_abiertas.length ? ' ' + tal('almacen.nueva_alerta') : ''));
        this.umbral.set('');
        this.refrescarExistencia();
        this.cargar();
        this.contarAlertas();
      },
      error: (e) => this.errorPanel.set(errorAlmacen(e).texto),
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
