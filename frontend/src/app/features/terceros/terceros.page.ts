import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { TerceroFichaPanel } from './tercero-ficha';
import { FiltroTerceros, Tercero, TercerosApi, TipoTercero } from './terceros.api';

/** Textos de cada pantalla. [PROVISIONAL, RF-139] En el código hasta que el backend sirva /contenidos. */
export const TEXTOS: Record<TipoTercero, { titulo: string; uno: string; nuevo: string; vacio: string; requisito: string }> = {
  clientes: { titulo: 'Clientes', uno: 'cliente', nuevo: 'Nuevo cliente', vacio: 'No hay clientes con esos filtros.', requisito: 'RF-03' },
  proveedores: { titulo: 'Proveedores', uno: 'proveedor', nuevo: 'Nuevo proveedor', vacio: 'No hay proveedores con esos filtros.', requisito: 'RF-112' },
};

/**
 * Clientes (RF-03) y proveedores (RF-112), los «distribuidores» de la distribución por dropshipping.
 * Una sola pantalla para los dos: la ruta dice cuál (`data.kind`). Listado con filtros combinables
 * (RF-114), ficha completa, alta, modificación, baja con motivo y reactivación (PI-98).
 * Lo que se enseña depende de los permisos `terceros.{clientes|proveedores}_{ver,crear,modificar,dar_baja}`;
 * la interfaz solo oculta, el servidor decide (RNF-05) y su explicación se enseña si dice que no.
 * La eliminación definitiva y las condiciones de facturación aún no están en el servidor.
 */
@Component({
  selector: 'app-terceros-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, TerceroFichaPanel],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './terceros.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/users.page.css', './terceros.page.css'],
})
export class TercerosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(TercerosApi);

  protected readonly kind: TipoTercero = inject(ActivatedRoute).snapshot.data['kind'] === 'proveedores' ? 'proveedores' : 'clientes';
  protected readonly t = TEXTOS[this.kind];
  protected readonly canCreate = computed(() => this.auth.hasPermission(`terceros.${this.kind}_crear`));

  protected readonly rows = signal<Tercero[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly search = signal('');
  protected readonly estado = signal<'alta' | 'baja' | ''>('alta');
  protected readonly tipo = signal<'particular' | 'empresa' | ''>('');
  /** Ficha abierta: id, «nuevo» para el alta o null. */
  protected readonly openId = signal<string | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    this.load();
  }

  protected setSearch(v: string): void {
    this.search.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.load(), 250);
  }

  protected setEstado(v: string): void {
    this.estado.set(v === 'alta' || v === 'baja' ? v : '');
    this.load();
  }

  protected setTipo(v: string): void {
    this.tipo.set(v === 'particular' || v === 'empresa' ? v : '');
    this.load();
  }

  protected open(id: string): void {
    this.notice.set(null);
    this.openId.set(this.openId() === id ? null : id);
  }

  /** Tras un alta o un cambio: aviso, listado de nuevo y, si es un alta, su ficha abierta. */
  protected afterChange(e: { message: string; id?: string }): void {
    this.notice.set(e.message);
    if (e.id) this.openId.set(e.id);
    this.load();
  }

  protected load(): void {
    const f: FiltroTerceros = { buscar: this.search(), estado: this.estado(), tipo: this.tipo(), tam: 200 };
    this.loading.set(true);
    this.api.list(this.kind, f).subscribe({
      next: (p) => {
        this.rows.set(p.datos);
        this.total.set(p.total);
        this.loading.set(false);
        this.error.set(null);
      },
      error: (e) => {
        this.loading.set(false);
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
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
