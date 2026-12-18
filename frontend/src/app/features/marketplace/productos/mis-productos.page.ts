import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../../core/api/api-error';
import { AuthService } from '../../../core/auth/auth.service';
import { BarraSuperior } from '../../../shared/barra-superior';
import { Icon } from '../../../shared/icon';
import { SideNav } from '../../../shared/side-nav';
import { Viewport } from '../../../shared/viewport';
import { PackageService } from '../../package/package.service';
import { PeticionProducto, Producto, ProductosApi, aCentimos, euros } from './productos.api';
import { ESTADOS_PRODUCTO, TEXTOS_PRODUCTOS } from './productos.textos';

/** Datos del formulario tal como los escribe el cliente. */
export interface Borrador {
  nombre: string;
  descripcion: string;
  fabricante: string;
  ean: string;
  precio: string;
  peso_g: string;
  largo_mm: string;
  ancho_mm: string;
  alto_mm: string;
}

const VACIO: Borrador = { nombre: '', descripcion: '', fabricante: '', ean: '', precio: '', peso_g: '', largo_mm: '', ancho_mm: '', alto_mm: '' };

function numero(t: string): number | null {
  const n = parseInt(t.trim(), 10);
  return Number.isFinite(n) ? n : null;
}

/**
 * «Mis productos» del cliente (RF-146) [PROPUESTA]: rellena la ficha de lo que quiere vender en el
 * Marketplace, la sigue mientras administración la revisa, la corrige si se la rechazan y la
 * retira cuando quiera. Necesita `marketplace.mis_productos_proponer`; la interfaz solo oculta, el
 * servidor decide (RNF-05).
 */
@Component({
  selector: 'app-mis-productos-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mis-productos.page.html',
  styleUrls: ['../../../shared/controles.css', '../../panel/users.page.css', '../../terceros/terceros.page.css', '../../terceros/tercero-ficha.css', './productos.css'],
})
export class MisProductosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(ProductosApi);

  protected readonly t = TEXTOS_PRODUCTOS;
  protected readonly estados = ESTADOS_PRODUCTO;
  protected readonly euros = euros;
  protected readonly rows = signal<Producto[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  /** Formulario abierto: null cerrado, '' producto nuevo, o el id del que se corrige. */
  protected readonly editando = signal<string | null>(null);
  protected readonly form = signal<Borrador>({ ...VACIO });
  protected readonly malos = signal<Set<string>>(new Set());
  protected readonly enviando = signal(false);

  constructor() {
    this.load();
  }

  protected set(campo: keyof Borrador, valor: string): void {
    this.form.update((f) => ({ ...f, [campo]: valor }));
  }

  protected bad(campo: string): boolean {
    return this.malos().has(campo);
  }

  protected nuevo(): void {
    this.notice.set(null);
    this.error.set(null);
    this.malos.set(new Set());
    this.form.set({ ...VACIO });
    this.editando.set('');
  }

  protected corregir(p: Producto): void {
    this.notice.set(null);
    this.error.set(null);
    this.malos.set(new Set());
    const txt = (n: number | null) => (n === null ? '' : String(n));
    this.form.set({
      nombre: p.nombre,
      descripcion: p.descripcion,
      fabricante: p.fabricante ?? '',
      ean: p.ean ?? '',
      precio: (p.precio_venta.centimos / 100).toFixed(2).replace('.', ','),
      peso_g: txt(p.peso_g),
      largo_mm: txt(p.largo_mm),
      ancho_mm: txt(p.ancho_mm),
      alto_mm: txt(p.alto_mm),
    });
    this.editando.set(p.id);
  }

  /** Convierte el formulario en la petición; null (y marca el campo) si el precio no se entiende. */
  protected peticion(): PeticionProducto | null {
    const f = this.form();
    const centimos = aCentimos(f.precio);
    if (centimos === null) {
      this.malos.set(new Set(['precio_venta']));
      this.error.set(this.t['mis_productos.precio_malo']);
      return null;
    }
    const opcional = (s: string) => (s.trim() ? s.trim() : null);
    return {
      nombre: f.nombre.trim(),
      descripcion: f.descripcion.trim(),
      fabricante: opcional(f.fabricante),
      ean: opcional(f.ean),
      precio_venta: { centimos, moneda: 'EUR' },
      peso_g: numero(f.peso_g),
      largo_mm: numero(f.largo_mm),
      ancho_mm: numero(f.ancho_mm),
      alto_mm: numero(f.alto_mm),
    };
  }

  protected enviar(): void {
    const body = this.peticion();
    if (!body || this.enviando()) return;
    const id = this.editando();
    this.enviando.set(true);
    const llamada = id ? this.api.corregir(id, body) : this.api.proponer(body);
    llamada.subscribe({
      next: () => {
        this.enviando.set(false);
        this.editando.set(null);
        this.error.set(null);
        this.notice.set(id ? this.t['mis_productos.corregido'] : this.t['mis_productos.enviado']);
        this.load();
      },
      error: (e) => {
        this.enviando.set(false);
        const err = toApiError(e);
        this.malos.set(new Set(Object.keys(err.fieldErrors)));
        this.error.set(err.title);
      },
    });
  }

  protected retirar(p: Producto): void {
    if (!confirm(this.t['mis_productos.retirar_confirmar'])) return;
    this.api.retirarMio(p.id).subscribe({
      next: () => {
        this.notice.set(this.t['mis_productos.retirado']);
        this.load();
      },
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  protected cuando(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? iso : d.toLocaleDateString('es-ES', { day: '2-digit', month: '2-digit', year: 'numeric' });
  }

  protected load(): void {
    this.loading.set(true);
    this.api.misProductos({ tam: 200 }).subscribe({
      next: (p) => {
        this.rows.set(p.datos);
        this.loading.set(false);
      },
      error: (e) => {
        this.loading.set(false);
        this.error.set(toApiError(e).title);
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
