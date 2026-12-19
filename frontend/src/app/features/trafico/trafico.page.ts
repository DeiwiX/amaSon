import { DatePipe, DecimalPipe, PercentPipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { CambioSimulador, EstadoSimulador, TraficoApi } from './trafico.api';
import { ClaveTrafico, TEXTOS_TRAFICO } from './trafico.textos';

/**
 * «Tráfico» (PI-34, ADR-0023; QA-41): enciende y apaga el simulador del reparto y cambia su
 * velocidad. Lo ve quien ve las rutas (`reparto.rutas_ver`); lo cambia solo quien gestiona los
 * parámetros (`ident.parametros_gestionar`, el superadministrador, §8.1 P-07). La interfaz solo
 * oculta: protege el servidor (RNF-05).
 */
@Component({
  selector: 'app-trafico-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, DecimalPipe, PercentPipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './trafico.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../logistica/logistica.css'],
})
export class TraficoPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(TraficoApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveTrafico) => TEXTOS_TRAFICO[k];
  protected readonly puedeCambiar = this.auth.hasPermission('ident.parametros_gestionar');

  protected readonly estado = signal<EstadoSimulador | null>(null);
  protected readonly velocidad = signal(1);
  protected readonly loading = signal(true);
  protected readonly ocupado = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.estado().subscribe({
      next: (e) => this.mostrar(e),
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected encender(activo: boolean): void {
    this.cambiar({ activo });
  }

  protected guardarVelocidad(): void {
    this.cambiar({ velocidad: this.velocidad() });
  }

  private cambiar(c: CambioSimulador): void {
    this.ocupado.set(true);
    this.error.set(null);
    this.aviso.set(null);
    this.api.cambiar(c).subscribe({
      next: (e) => {
        this.mostrar(e);
        this.ocupado.set(false);
        this.aviso.set(this.t('trafico.cambiado'));
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.ocupado.set(false);
      },
    });
  }

  private mostrar(e: EstadoSimulador): void {
    this.estado.set(e);
    this.velocidad.set(e.velocidad);
    this.loading.set(false);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
