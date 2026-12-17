import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { PuntoFicha, PuntosApi } from './puntos.api';
import { DIAS, diaDeHoy, direccionEnLinea, errorPuntos, euros, tp, turnosDelDia } from './puntos.textos';

/**
 * Mi punto: lo que ve la cuenta del comercio colaborador (permiso `puntos.mi_punto_gestionar`, P-14).
 * Solo consulta: los datos y el horario los cambia amaSón (decisión D-03 del 17 dic 2026). Los
 * paquetes del punto (RF-64) llegarán con el módulo de envíos; aquí queda su sitio preparado.
 */
@Component({
  selector: 'app-mi-punto-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mi-punto.page.html',
  styleUrls: ['../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './puntos.css'],
})
export class MiPuntoPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(PuntosApi);

  protected readonly tp = tp;
  protected readonly euros = euros;
  protected readonly DIAS = DIAS;
  protected readonly dias = [1, 2, 3, 4, 5, 6, 7];
  protected readonly hoy = diaDeHoy();
  protected readonly turnosDelDia = turnosDelDia;
  protected readonly direccionEnLinea = direccionEnLinea;

  protected readonly punto = signal<PuntoFicha | null>(null);
  protected readonly sinPunto = signal(false);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);

  constructor() {
    this.api.miPunto().subscribe({
      next: (p) => {
        this.punto.set(p);
        this.loading.set(false);
      },
      error: (e) => {
        this.loading.set(false);
        if ((e as { status?: number }).status === 404) this.sinPunto.set(true);
        else this.error.set(errorPuntos(e).texto);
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
