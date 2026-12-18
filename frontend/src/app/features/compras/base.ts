import { inject } from '@angular/core';
import { Router } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { formatImporte } from '../pedidos/pedidos.api';
import { tc, te } from './compras.textos';

/** Lo común de las pantallas de compras: sesión, textos, importes y cierre de sesión. */
export abstract class PantallaCompras {
  protected readonly auth = inject(AuthService);
  protected readonly viewport = inject(Viewport);
  protected readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  protected readonly tc = tc;
  protected readonly te = te;
  protected readonly importe = formatImporte;
  protected readonly eur = (centimos: number | null | undefined) =>
    formatImporte(centimos === null || centimos === undefined ? null : { centimos, moneda: 'EUR' });

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
