import { ChangeDetectionStrategy, Component, inject, input, signal } from '@angular/core';
import { Router } from '@angular/router';
import { environment } from '../../../environments/environment';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { PackageService } from '../package/package.service';

/** Inicio de sesión con el backend real (POST /api/v1/ident/sesion, sesión en cookie). */
@Component({
  selector: 'app-login-page',
  imports: [Icon, Logo],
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
  protected readonly email = signal('');
  protected readonly password = signal('');
  protected readonly showPassword = signal(false);
  protected readonly loading = signal(false);
  protected readonly error = signal<string | null>(null);

  protected fillDemo(): void {
    if (!this.demo) return;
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
      .login({ email: this.email().trim(), password: this.password() })
      .subscribe({
        next: (user) =>
          this.router.navigateByUrl(user.mustChangePassword ? '/cambiar-contrasena' : this.returnUrl() || this.auth.homeUrl()),
        error: (err: unknown) => {
          this.loading.set(false);
          this.error.set(toApiError(err).title);
        },
      });
  }
}
