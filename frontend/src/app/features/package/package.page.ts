import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { environment } from '../../../environments/environment';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { PACKAGE_ID_PATTERN, PackageService } from './package.service';

/** Primera pantalla de la app: se pide el ID del paquete y después el usuario. */
@Component({
  selector: 'app-package-page',
  imports: [Icon, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css', './package.page.css'],
  templateUrl: './package.page.html',
})
export class PackagePage {
  private readonly packages = inject(PackageService);
  private readonly router = inject(Router);

  /** Paquetes de prueba, solo en modo simulado (environment.development.ts). */
  /** El seguimiento necesita el módulo de envíos del backend, que aún no existe. [PROPUESTA] */
  protected readonly trackingAvailable = inject(AuthService).isModuleActive('envios');
  protected readonly demoPackages = environment.mockBackend?.demoPackages ?? [];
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
    if (!id) return this.fail('Escribe el ID del paquete.');
    if (!PACKAGE_ID_PATTERN.test(id)) return this.fail('El ID no tiene un formato válido. Ejemplo: AMS-2041.');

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
