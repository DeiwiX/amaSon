import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { SolicitudFichaPanel } from './solicitud-ficha';
import { EstadoSolicitud, Solicitud, SolicitudesApi } from './solicitudes.api';

/** Nombre visible de cada estado y de cada origen. [PROVISIONAL, RF-139] En el código hasta que el backend sirva /contenidos. */
export const ESTADOS: Record<EstadoSolicitud, string> = { pendiente: 'Pendiente', aprobada: 'Aceptada', rechazada: 'Rechazada' };
export const ORIGENES: Record<string, string> = { correo: 'Correo', alta: 'Formulario de alta' };
export const TIPOS: Record<string, string> = { cliente: 'Empresa cliente', proveedor: 'Proveedor', punto_recogida: 'Punto de recogida' };

/**
 * Solicitudes de colaboración (RF-98): el correo de quien escribe a amaSón sin estar registrado y
 * las peticiones de alta de empresas, proveedores y comercios. Una sola cola, la más reciente
 * arriba. Quien tiene `terceros.solicitudes_ver` la consulta; con `terceros.solicitudes_resolver`
 * responde, acepta o rechaza (administración, jefes de departamento y superadministrador, PI-89).
 * Siempre lo decide una persona (RN-16). La interfaz solo oculta: el servidor decide (RNF-05).
 */
@Component({
  selector: 'app-solicitudes-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, SolicitudFichaPanel],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './solicitudes.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/users.page.css', '../terceros/terceros.page.css', './solicitudes.page.css'],
})
export class SolicitudesPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(SolicitudesApi);

  protected readonly estados = ESTADOS;
  protected readonly origenes = ORIGENES;
  protected readonly tipos = TIPOS;
  protected readonly rows = signal<Solicitud[]>([]);
  protected readonly total = signal(0);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly search = signal('');
  protected readonly estado = signal<EstadoSolicitud | ''>('pendiente');
  protected readonly openId = signal<string | null>(null);
  /** Código del punto de recogida recién creado al aceptar una solicitud, para ir a su ficha (RF-58). */
  protected readonly puntoCreado = computed(() =>
    this.auth.hasPermission('puntos.puntos_ver') ? (this.notice()?.match(/\((PUN-\d+)\)/)?.[1] ?? null) : null,
  );
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    // Desde la ficha de un punto de recogida: abre la solicitud de la que salió (RN-13).
    const id = inject(ActivatedRoute).snapshot.queryParamMap.get('id');
    if (id) {
      this.estado.set('');
      this.openId.set(id);
    }
    this.load();
  }

  protected setSearch(v: string): void {
    this.search.set(v);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.load(), 250);
  }

  protected setEstado(v: string): void {
    this.estado.set(v === 'pendiente' || v === 'aprobada' || v === 'rechazada' ? v : '');
    this.load();
  }

  protected open(id: string): void {
    this.notice.set(null);
    this.openId.set(this.openId() === id ? null : id);
  }

  protected afterChange(message: string): void {
    this.notice.set(message);
    this.load();
  }

  /** Fecha y hora locales, corta. */
  protected cuando(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? iso : d.toLocaleString('es-ES', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  }

  protected load(): void {
    this.loading.set(true);
    this.api.list({ estado: this.estado(), buscar: this.search(), tam: 200 }).subscribe({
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
