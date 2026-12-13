import { ChangeDetectionStrategy, Component, inject, input, signal } from '@angular/core';
import { Router } from '@angular/router';
import { environment } from '../../../environments/environment';
import { toApiError } from '../../core/api/api-error';
import { AccountType } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { PackageService } from '../package/package.service';

/** Segunda pantalla: con el paquete ya identificado, se pide el usuario. */
@Component({
  selector: 'app-login-page',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css', './login.page.css'],
  templateUrl: './login.page.html',
})
export class LoginPage {
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  protected readonly packages = inject(PackageService);

  /** Parámetros de la URL (withComponentInputBinding). */
  readonly returnUrl = input<string>();
  readonly sessionExpired = input<string>();

  /** Solo en modo simulado (environment.development.ts). */
  protected readonly demo = environment.mockBackend?.demoLogin ?? null;
  protected readonly accountType = signal<AccountType>('employee');
  protected readonly email = signal('');
  protected readonly password = signal('');
  protected readonly remember = signal(false);
  protected readonly showPassword = signal(false);
  protected readonly loading = signal(false);
  protected readonly error = signal<string | null>(null);

  protected fillDemo(): void {
    if (!this.demo) return;
    this.accountType.set('employee');
    this.email.set(this.demo.email);
    this.password.set(this.demo.password);
  }

  protected changePackage(): void {
    this.packages.clear();
    this.router.navigate(['/paquete']);
  }

  protected submit(e: Event): void {
    e.preventDefault();
    if (!this.email().trim() || !this.password()) {
      this.error.set('Escribe tu correo y tu contraseña.');
      return;
    }
    this.loading.set(true);
    this.error.set(null);
    this.auth
      .login({
        email: this.email().trim(),
        password: this.password(),
        accountType: this.accountType(),
        rememberMe: this.remember(),
        packageId: this.packages.packageId() ?? undefined,
      })
      .subscribe({
        next: () => this.router.navigateByUrl(this.returnUrl() || this.auth.homeUrl()),
        error: (err: unknown) => {
          this.loading.set(false);
          this.error.set(toApiError(err).title);
        },
      });
  }
}
