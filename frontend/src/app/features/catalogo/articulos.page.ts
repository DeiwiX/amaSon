import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { FotoArticulo } from '../../shared/foto-articulo';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { aCentimos } from '../compras/compras.textos';
import { PackageService } from '../package/package.service';
import { formatImporte } from '../pedidos/pedidos.api';
import { ArticuloCatalogo, ArticuloFicha, CatalogoApi, FOTO_MAX_BYTES, OrigenStock, PeticionArticulo, TIPOS_FOTO } from './catalogo.api';
import { ClaveCatalogo, ORIGEN_STOCK_TEXTOS, TEXTOS_CATALOGO } from './catalogo.textos';
import { ImpuestosApi, TipoImpuesto } from './impuestos.api';

const TAM = 20;

type Columna = 'codigo' | 'nombre' | 'precio';
type Formulario = { tipo: 'alta' } | { tipo: 'edicion'; articulo: ArticuloCatalogo };

/**
 * Artículos del catálogo (catalogo.articulos_ver; RF-05, RF-113, RF-114, RNF-01).
 * - Filtros combinables (texto, existencias reales en almacén y rango de precio) y orden por columna
 *   sobre la página, como en una hoja de Excel.
 *   El servidor ya admite `orden` (QA-17); la pantalla aún ordena sobre la página.
 * - Alta y edición de la ficha (nombre, precio con coma decimal, impuesto y fabricante) con
 *   catalogo.articulos_crear / catalogo.articulos_modificar; el servidor lo vuelve a comprobar (RNF-05).
 * - Ficha con sus proveedores y el preferente (PI-99).
 * - Dónde está la mercancía: en un almacén de amaSón o en el vendedor (HU-21). [PROVISIONAL · PI-119, PI-120]
 */
@Component({
  selector: 'app-articulos-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, FotoArticulo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './articulos.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './articulos.page.css'],
})
export class ArticulosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(CatalogoApi);
  private readonly impuestosApi = inject(ImpuestosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveCatalogo) => TEXTOS_CATALOGO[k];
  protected readonly importe = formatImporte;
  protected readonly origenTexto = ORIGEN_STOCK_TEXTOS;
  protected readonly origenes = Object.entries(ORIGEN_STOCK_TEXTOS) as [OrigenStock, string][];
  protected readonly puedeModificar = this.auth.hasPermission('catalogo.articulos_modificar');
  protected readonly puedeCrear = this.auth.hasPermission('catalogo.articulos_crear');

  // Filtros (RF-114).
  protected readonly q = signal('');
  protected readonly existencias = signal<'' | 'true' | 'false'>('');
  protected readonly precioDesde = signal('');
  protected readonly precioHasta = signal('');
  protected readonly desdeMal = computed(() => !!this.precioDesde().trim() && aCentimos(this.precioDesde()) === null);
  protected readonly hastaMal = computed(() => !!this.precioHasta().trim() && aCentimos(this.precioHasta()) === null);
  protected readonly hayFiltros = computed(() => !!(this.q() || this.existencias() || this.precioDesde() || this.precioHasta()));

  protected readonly pagina = signal(1);
  protected readonly articulos = signal<ArticuloCatalogo[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly guardado = signal<string | null>(null);
  /** Artículo cuya foto se está subiendo o quitando. */
  protected readonly subiendo = signal<string | null>(null);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));

  // Orden por columna, sobre la página cargada.
  protected readonly orden = signal<{ col: Columna; asc: boolean } | null>(null);
  protected readonly filas = computed(() => {
    const o = this.orden();
    const lista = [...this.articulos()];
    if (!o) return lista;
    const valor = (a: ArticuloCatalogo): string | number =>
      o.col === 'precio' ? a.precio_venta.centimos : o.col === 'codigo' ? a.codigo : a.nombre;
    return lista.sort((a, b) => {
      const [x, y] = [valor(a), valor(b)];
      const c = typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'es');
      return o.asc ? c : -c;
    });
  });

  // Alta y edición (RF-05).
  protected readonly impuestos = signal<TipoImpuesto[]>([]);
  protected readonly formulario = signal<Formulario | null>(null);
  protected readonly fNombre = signal('');
  protected readonly fPrecio = signal('');
  protected readonly fImpuesto = signal('');
  protected readonly fFabricante = signal('');
  protected readonly intentado = signal(false);
  protected readonly guardando = signal(false);
  protected readonly errores = computed(() => {
    const e: Partial<Record<'nombre' | 'precio' | 'impuesto', string>> = {};
    if (!this.fNombre().trim()) e.nombre = this.t('articulos.falta_nombre');
    if (!this.fPrecio().trim()) e.precio = this.t('articulos.falta_precio');
    else if (aCentimos(this.fPrecio()) === null) e.precio = this.t('articulos.precio_no_valido');
    if (!this.fImpuesto()) e.impuesto = this.t('articulos.falta_impuesto');
    return e;
  });

  // Ficha con proveedores (PI-99).
  protected readonly ficha = signal<ArticuloFicha | null>(null);
  protected readonly conPrecioCompra = computed(() => !!this.ficha()?.proveedores.some((p) => p.precio_compra));

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
    if (this.puedeCrear || this.puedeModificar) {
      this.impuestosApi.listar(true).subscribe({ next: (l) => this.impuestos.set(l), error: () => this.impuestos.set([]) });
    }
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    const centimos = (v: string) => (v.trim() ? (aCentimos(v) ?? undefined) : undefined);
    this.api
      .articulos({
        buscar: this.q().trim(),
        con_existencias: this.existencias() === '' ? undefined : this.existencias() === 'true',
        precio_desde: centimos(this.precioDesde()),
        precio_hasta: centimos(this.precioHasta()),
        pagina: this.pagina(),
        tam: TAM,
      })
      .subscribe({
        next: (p) => {
          this.articulos.set(p.datos);
          this.total.set(p.total);
          this.loading.set(false);
        },
        error: (e) => {
          this.error.set(toApiError(e).title);
          this.loading.set(false);
        },
      });
  }

  protected onSearch(value: string): void {
    this.q.set(value);
    this.recargarLuego();
  }

  protected setPrecio(campo: 'desde' | 'hasta', value: string): void {
    (campo === 'desde' ? this.precioDesde : this.precioHasta).set(value);
    this.recargarLuego();
  }

  protected setExistencias(value: string): void {
    this.existencias.set(value as '' | 'true' | 'false');
    this.recargar();
  }

  protected quitarFiltros(): void {
    for (const s of [this.q, this.precioDesde, this.precioHasta]) s.set('');
    this.existencias.set('');
    this.recargar();
  }

  protected ordenar(col: Columna): void {
    const o = this.orden();
    this.orden.set({ col, asc: o?.col === col ? !o.asc : true });
  }

  protected ordenDe(col: Columna): 'ascending' | 'descending' | null {
    const o = this.orden();
    return o?.col === col ? (o.asc ? 'ascending' : 'descending') : null;
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.load();
  }

  protected cambiar(a: ArticuloCatalogo, origen: string): void {
    this.error.set(null);
    this.guardado.set(null);
    this.api.cambiarOrigen(a.id, origen as OrigenStock).subscribe({
      next: () => {
        this.articulos.update((l) => l.map((x) => (x.id === a.id ? { ...x, origen_stock: origen as OrigenStock } : x)));
        this.guardado.set(`${a.codigo}: ${this.t('articulos.guardado')}`);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.load();
      },
    });
  }

  protected nuevo(): void {
    this.abrirFormulario({ tipo: 'alta' }, '', '', this.impuestos()[0]?.codigo ?? '', '');
  }

  protected editar(a: ArticuloCatalogo): void {
    const fabricante = (a as ArticuloCatalogo & { fabricante?: string | null }).fabricante ?? '';
    const precio = (a.precio_venta.centimos / 100).toFixed(2).replace('.', ',');
    this.abrirFormulario({ tipo: 'edicion', articulo: a }, a.nombre, precio, a.impuesto, fabricante);
  }

  protected cerrarFormulario(): void {
    this.formulario.set(null);
  }

  protected guardar(): void {
    this.intentado.set(true);
    const f = this.formulario();
    if (!f || Object.keys(this.errores()).length) return;
    const datos: PeticionArticulo = {
      nombre: this.fNombre().trim(),
      precio_venta: { centimos: aCentimos(this.fPrecio())!, moneda: 'EUR' },
      impuesto: this.fImpuesto(),
      fabricante: this.fFabricante().trim() || null,
    };
    let peticion;
    if (f.tipo === 'alta') {
      peticion = this.api.crear(datos);
    } else {
      // Solo lo que cambia: el cambio de precio queda en la auditoría (RF-05).
      const a = f.articulo as ArticuloCatalogo & { fabricante?: string | null };
      const cambios: Partial<PeticionArticulo> = {};
      if (datos.nombre !== a.nombre) cambios.nombre = datos.nombre;
      if (datos.precio_venta.centimos !== a.precio_venta.centimos) cambios.precio_venta = datos.precio_venta;
      if (datos.impuesto !== a.impuesto) cambios.impuesto = datos.impuesto;
      if ((datos.fabricante ?? null) !== (a.fabricante ?? null)) cambios.fabricante = datos.fabricante;
      if (!Object.keys(cambios).length) return this.cerrarFormulario();
      peticion = this.api.modificar(a.id, cambios);
    }
    this.guardando.set(true);
    this.error.set(null);
    this.guardado.set(null);
    peticion.subscribe({
      next: () => {
        this.guardando.set(false);
        this.formulario.set(null);
        this.guardado.set(f.tipo === 'alta' ? this.t('articulos.creado') : `${f.articulo.codigo}: ${this.t('articulos.guardado')}`);
        this.load();
      },
      error: (e) => {
        this.guardando.set(false);
        this.error.set(toApiError(e).title);
      },
    });
  }

  /** Pone o cambia la foto del artículo (catalogo.articulos_modificar) [PROPUESTA · RF-142]. */
  protected subirFoto(a: ArticuloCatalogo, input: HTMLInputElement): void {
    const fichero = input.files?.[0];
    input.value = '';
    if (!fichero) return;
    this.error.set(null);
    this.guardado.set(null);
    if (!(TIPOS_FOTO as readonly string[]).includes(fichero.type)) {
      this.error.set(this.t('articulos.foto_formato'));
      return;
    }
    if (fichero.size > FOTO_MAX_BYTES) {
      this.error.set(this.t('articulos.foto_grande'));
      return;
    }
    this.subiendo.set(a.id);
    this.api.ponerFoto(a.id, fichero, a.nombre).subscribe({
      next: (r) => {
        this.articulos.update((l) => l.map((x) => (x.id === a.id ? { ...x, imagen: r.imagen } : x)));
        this.guardado.set(a.codigo);
        this.subiendo.set(null);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.subiendo.set(null);
      },
    });
  }

  protected verFicha(a: ArticuloCatalogo): void {
    this.error.set(null);
    this.api.ficha(a.id).subscribe({
      next: (f) => this.ficha.set(f),
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  protected cerrarFicha(): void {
    this.ficha.set(null);
  }

  protected quitarFoto(a: ArticuloCatalogo): void {
    this.error.set(null);
    this.guardado.set(null);
    this.subiendo.set(a.id);
    this.api.quitarFoto(a.id).subscribe({
      next: () => {
        this.articulos.update((l) => l.map((x) => (x.id === a.id ? { ...x, imagen: null } : x)));
        this.guardado.set(a.codigo);
        this.subiendo.set(null);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.subiendo.set(null);
      },
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }

  private abrirFormulario(f: Formulario, nombre: string, precio: string, impuesto: string, fabricante: string): void {
    this.ficha.set(null);
    this.fNombre.set(nombre);
    this.fPrecio.set(precio);
    this.fImpuesto.set(impuesto);
    this.fFabricante.set(fabricante);
    this.intentado.set(false);
    this.formulario.set(f);
  }

  private recargarLuego(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.recargar(), 300);
  }

  private recargar(): void {
    this.pagina.set(1);
    this.load();
  }
}
