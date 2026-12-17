import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { FlotaApi, MiVehiculo } from './flota.api';
import { CARACTERISTICAS, SITUACIONES, SITUACIONES_ASIGNACION, errorFlota, fecha, fechaHora, km, tr, urgencia } from './flota.textos';

/**
 * Mi vehículo: la furgoneta que el repartidor lleva ahora y sus asignaciones en curso o previstas
 * (permiso `flota.mi_vehiculo_ver`). Solo consulta: las asignaciones las hace Logística (RF-36).
 */
@Component({
  selector: 'app-mi-vehiculo-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mi-vehiculo.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './flota.css'],
})
export class MiVehiculoPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(FlotaApi);

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly fechaHora = fechaHora;
  protected readonly km = km;
  protected readonly urgencia = urgencia;
  protected readonly SITUACIONES = SITUACIONES;
  protected readonly SIT_ASIG = SITUACIONES_ASIGNACION;
  protected readonly CARACTERISTICAS = CARACTERISTICAS;

  protected readonly datos = signal<MiVehiculo | null>(null);
  protected readonly sinFicha = signal(false);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);

  constructor() {
    this.api.miVehiculo().subscribe({
      next: (d) => {
        this.datos.set(d);
        this.loading.set(false);
      },
      error: (e) => {
        this.loading.set(false);
        if ((e as { status?: number }).status === 404) this.sinFicha.set(true);
        else this.error.set(errorFlota(e).texto);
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
