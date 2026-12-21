import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { Ausencia, MiFicha, RrhhApi, TipoAusencia } from './rrhh.api';
import { DIAS, ESTADOS_AUSENCIA, TIPOS_AUSENCIA, errorRrhh, fecha, horas, tr } from './rrhh.textos';

const hoy = (): string => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

/**
 * Mi ficha: los datos laborales de quien entra, su horario, sus vacaciones y ausencias de este año y
 * del siguiente, y el formulario para pedir vacaciones o un permiso, que aprueba administración
 * (permiso `rrhh.mis_ausencias_solicitar`, decisión del Product Owner del 16 dic 2026).
 * Una solicitud pendiente se puede retirar. Quien gestiona fichas (administración, superadministrador)
 * tiene aquí el enlace para editar la suya en Plantilla, o para crearla con los datos de su cuenta si
 * aún no la tiene (RF-04). [PROVISIONAL · PI-112]
 */
@Component({
  selector: 'app-mi-ficha-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mi-ficha.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', './rrhh.css'],
})
export class MiFichaPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(RrhhApi);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly horas = horas;
  protected readonly DIAS = DIAS;
  protected readonly TIPOS = TIPOS_AUSENCIA;
  protected readonly ESTADOS = ESTADOS_AUSENCIA;
  /** Lo que se puede pedir: la baja médica la registra administración. */
  protected readonly tipos = (Object.entries(TIPOS_AUSENCIA) as [TipoAusencia, string][]).filter(([t]) => t !== 'baja_medica');
  protected readonly puedePedir = this.auth.hasPermission('rrhh.mis_ausencias_solicitar');
  /** Administración (o el superadministrador) edita su propia ficha en Plantilla, o la crea si no la tiene. */
  protected readonly puedeEditar = this.auth.hasPermission('rrhh.empleados_modificar') && this.auth.hasPermission('rrhh.empleados_ver');
  protected readonly puedeCrear = this.auth.hasPermission('rrhh.empleados_crear') && this.auth.hasPermission('rrhh.empleados_ver');
  protected readonly miCuenta = this.auth.user()?.id ?? null;

  protected readonly ficha = signal<MiFicha | null>(null);
  protected readonly sinFicha = signal(false);
  protected readonly loading = signal(true);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);
  protected readonly notice = signal<string | null>(null);
  protected readonly pedido = signal<{ tipo: TipoAusencia; desde: string; hasta: string }>({ tipo: 'vacaciones', desde: hoy(), hasta: hoy() });

  /** Turnos agrupados por día (solo los días con horario). */
  protected readonly dias = computed(() => {
    const f = this.ficha();
    if (!f) return [];
    return [1, 2, 3, 4, 5, 6, 7]
      .map((d) => ({ dia: d, tramos: f.horario.turnos.filter((t) => t.dia_semana === d).map((t) => `${t.hora_inicio}–${t.hora_fin}`) }))
      .filter((d) => d.tramos.length);
  });

  constructor() {
    this.cargar();
  }

  private cargar(): void {
    this.loading.set(true);
    this.api.miFicha().subscribe({
      next: (f) => {
        this.ficha.set(f);
        this.loading.set(false);
      },
      error: (e) => {
        this.loading.set(false);
        if ((e as { status?: number }).status === 404) this.sinFicha.set(true);
        else this.fallo(e);
      },
    });
  }

  protected set(campo: 'tipo' | 'desde' | 'hasta', v: string): void {
    this.pedido.update((p) => {
      const n = { ...p, [campo]: v };
      // Si «hasta» queda antes que «desde», se iguala: lo normal es pedir un día o seguir desde ahí.
      if (campo === 'desde' && n.hasta < v) n.hasta = v;
      return n;
    });
  }

  protected pedir(): void {
    const p = this.pedido();
    this.hacer(this.api.solicitar(p.tipo, p.desde, p.hasta), 'Solicitud enviada a administración. Te llegará un aviso con la respuesta.');
  }

  protected retirar(a: Ausencia): void {
    this.hacer(this.api.retirar(a.id), 'Solicitud retirada.');
  }

  private hacer(op: Observable<unknown>, mensaje: string): void {
    if (this.busy()) return;
    this.busy.set(true);
    this.error.set(null);
    this.badField.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        this.notice.set(mensaje);
        this.cargar();
      },
      error: (e) => {
        this.busy.set(false);
        this.fallo(e);
      },
    });
  }

  private fallo(e: unknown): void {
    const { campo, texto } = errorRrhh(e);
    this.badField.set(campo);
    this.error.set(texto);
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo;
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
