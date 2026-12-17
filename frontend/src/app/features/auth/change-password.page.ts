import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Logo } from '../../shared/logo';
import { ta, tieneEspaciosEnLosExtremos } from './acceso.textos';

/**
 * Cambio de la contraseña propia (POST /api/v1/ident/sesion/cambiar-contrasena).
 * Obligatorio con la contraseña inicial: hasta entonces el servidor no deja hacer nada más.
 * Política del ADR-0009: entre 10 y 128 caracteres, sin espacios al principio ni al final y distinta
 * del correo.
 */
@Component({
  selector: 'app-change-password-page',
  imports: [Logo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css', '../../shared/auth-panel.css', './login.page.css'],
  templateUrl: './change-password.page.html',
})
export class ChangePasswordPage {
  protected readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly current = signal('');
  protected readonly next = signal('');
  protected readonly repeat = signal('');
  protected readonly loading = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly forced = computed(() => this.auth.user()?.mustChangePassword ?? false);

  protected submit(e: Event): void {
    e.preventDefault();
    const problem = this.validate();
    if (problem) {
      this.error.set(problem);
      return;
    }
    this.loading.set(true);
    this.error.set(null);
    this.auth.changePassword(this.current(), this.next()).subscribe({
      next: () => this.router.navigateByUrl(this.auth.homeUrl()),
      error: (err: unknown) => {
        this.loading.set(false);
        const e = toApiError(err);
        this.error.set(e.detail ?? e.title);
      },
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => this.router.navigate(['/login']));
  }

  private validate(): string | null {
    const next = this.next();
    if (!this.current() || !next) return 'Escribe tu contraseña actual y la nueva.';
    if (next.length < 10 || next.length > 128) return 'La nueva contraseña debe tener entre 10 y 128 caracteres.';
    if (tieneEspaciosEnLosExtremos(next)) return ta('cambio_clave.espacios');
    if (next.toLowerCase() === (this.auth.user()?.email ?? '').toLowerCase()) return 'La nueva contraseña no puede ser tu correo.';
    if (next !== this.repeat()) return 'Las dos contraseñas nuevas no coinciden.';
    return null;
  }
}
