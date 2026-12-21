import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { environment } from '../../../environments/environment';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { tm } from '../marketplace/marketplace.textos';
import { tp } from '../puntos/puntos.textos';
import { PACKAGE_ID_PATTERN, PackageService } from './package.service';

/** Primera pantalla de la app: seguimiento sin cuenta por número de pedido; o iniciar sesión. */
@Component({
  selector: 'app-package-page',
  imports: [Icon, Logo, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css', '../../shared/auth-panel.css', './package.page.css'],
  templateUrl: './package.page.html',
})
export class PackagePage {
  private readonly packages = inject(PackageService);
  protected readonly auth = inject(AuthService);
  protected readonly t = tm;
  protected readonly tp = tp;
  private readonly router = inject(Router);

  /** Pedidos de prueba, solo con el seguimiento simulado (desarrollo y demo). */
  protected readonly demoPackages = environment.mockBackend?.demoPackages ?? [];
  /** El seguimiento necesita el módulo de envíos del backend, o el simulado. [PROPUESTA] */
  protected readonly trackingAvailable = this.auth.isModuleActive('envios') || this.demoPackages.length > 0;
  protected readonly value = signal(this.packages.packageId() ?? '');
  protected readonly error = signal<string | null>(null);
  protected readonly loading = signal(false);
  protected readonly shake = signal(false);

  protected onInput(v: string): void {
    this.value.set(v.toUpperCase());
    this.error.set(null);
  }

  protected submit(e: Event): void {
    e.preventDefault();
    const id = PackageService.normalize(this.value());
    if (!id) return this.fail('Escribe el número de pedido.');
    if (!PACKAGE_ID_PATTERN.test(id)) return this.fail('El número no tiene un formato válido. Ejemplo: PED-2041.');

    this.loading.set(true);
    this.packages.verify(id).subscribe({
      next: (checked) => this.router.navigate(['/seguimiento', checked]),
      error: (err: unknown) => {
        this.loading.set(false);
        this.fail(toApiError(err).title);
      },
    });
  }

  private fail(message: string): void {
    this.error.set(message);
    this.shake.set(false);
    queueMicrotask(() => this.shake.set(true));
  }
}
