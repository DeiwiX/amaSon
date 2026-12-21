import { ChangeDetectionStrategy, Component, ElementRef, inject, input, output, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { environment } from '../../../environments/environment';
import { toApiError } from '../../core/api/api-error';
import { ServidorConectado } from '../../core/api/servidor-conectado';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { PackageService } from '../package/package.service';
import { ta, tieneEspaciosEnLosExtremos } from './acceso.textos';

/**
 * Formulario de inicio de sesión (POST /api/v1/ident/sesion). Lo usan la pantalla /login y la ventana
 * emergente del carrito del Marketplace (RF-142), para que el comprador no salga del carrito al entrar.
 */
@Component({
  selector: 'app-login-form',
  imports: [Icon, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-panel.css', './login.page.css', './login-form.css'],
  templateUrl: './login-form.html',
})
export class LoginForm {
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  protected readonly packages = inject(PackageService);
  protected readonly ta = ta;

  /** Adónde ir tras entrar. Si falta, a la pantalla de inicio del usuario. */
  readonly returnUrl = input<string>();
  readonly sessionExpired = input<string>();
  /** Dentro de la ventana emergente: sin el paquete consultado ni la dirección del servidor. */
  readonly emergente = input(false);
  /** Texto bajo el título; si falta, el general. */
  readonly subtitulo = input<string>();
  /** Id del título, para que la ventana emergente lo use como nombre (aria-labelledby). */
  readonly tituloId = input('login-titulo');
  /** Se emite al entrar, antes de navegar. */
  readonly entrado = output<void>();

  /** Ejecutables conectados (ADR-0014): a qué servidor se conecta, con enlace para cambiarlo. */
  protected readonly aplicacion = environment.aplicacion ?? false;
  protected readonly servidor = inject(ServidorConectado);

  /** Solo en modo simulado (environment.development.ts). */
  protected readonly demo = environment.mockBackend?.demoLogin ?? null;
  protected readonly email = signal('');
  protected readonly password = signal('');
  protected readonly showPassword = signal(false);
  /** «Mantener la sesión iniciada» (RF-152): sin marcar, al cerrar la app hay que volver a entrar. */
  protected readonly keep = signal(false);
  protected readonly loading = signal(false);
  protected readonly error = signal<string | null>(null);

  /** Pone el foco en el correo (lo llama la ventana emergente al abrirse). */
  enfocar(): void {
    this.host.nativeElement.querySelector<HTMLInputElement>('input[type="email"]')?.focus();
  }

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
      .login({ email: this.email().trim(), password: this.password(), keep: this.keep() })
      .subscribe({
        next: (user) => {
          this.entrado.emit();
          this.router.navigateByUrl(user.mustChangePassword ? '/cambiar-contrasena' : this.returnUrl() || this.auth.homeUrl());
        },
        error: (err: unknown) => {
          this.loading.set(false);
          // La contraseña no se recorta (ADR-0009); si falla y tiene espacios en los extremos, se avisa.
          const titulo = toApiError(err).title;
          this.error.set(tieneEspaciosEnLosExtremos(this.password()) ? `${titulo}. ${ta('acceso.aviso_espacios')}` : titulo);
        },
      });
  }
}
