import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { FotoArticulo } from '../../shared/foto-articulo';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { ArticuloCatalogo, CatalogoApi, FOTO_MAX_BYTES, OrigenStock, TIPOS_FOTO } from './catalogo.api';
import { ClaveCatalogo, ORIGEN_STOCK_TEXTOS, TEXTOS_CATALOGO } from './catalogo.textos';

const TAM = 20;

/**
 * Artículos del catálogo (catalogo.articulos_ver) con dónde está su mercancía: en un almacén de amaSón
 * o en el vendedor (HU-21, RL2 §6.2). Cambiarlo exige catalogo.articulos_modificar (lo vuelve a
 * comprobar el servidor, RNF-05). [PROVISIONAL · PI-119, PI-120]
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
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveCatalogo) => TEXTOS_CATALOGO[k];
  protected readonly origenTexto = ORIGEN_STOCK_TEXTOS;
  protected readonly origenes = Object.entries(ORIGEN_STOCK_TEXTOS) as [OrigenStock, string][];
  protected readonly puedeModificar = this.auth.hasPermission('catalogo.articulos_modificar');

  protected readonly q = signal('');
  protected readonly pagina = signal(1);
  protected readonly articulos = signal<ArticuloCatalogo[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly guardado = signal<string | null>(null);
  /** Artículo cuya foto se está subiendo o quitando. */
  protected readonly subiendo = signal<string | null>(null);
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));

  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.articulos({ buscar: this.q().trim(), pagina: this.pagina(), tam: TAM }).subscribe({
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
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.pagina.set(1);
      this.load();
    }, 300);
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
        this.guardado.set(a.codigo);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.load();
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
}
