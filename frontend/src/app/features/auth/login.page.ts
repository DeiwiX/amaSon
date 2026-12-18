import { Location } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, input } from '@angular/core';
import { Router } from '@angular/router';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { ta } from './acceso.textos';
import { LoginForm } from './login-form';

/**
 * Pantalla de inicio de sesión (/login): panel de marca y el formulario de acceso.
 * «Volver» lleva a la pantalla de la que se vino (por ejemplo, el Marketplace) o, si se abrió la app
 * directamente aquí, a la pantalla pública de inicio (RNF-01).
 */
@Component({
  selector: 'app-login-page',
  imports: [Logo, LoginForm, Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css'],
  templateUrl: './login.page.html',
})
export class LoginPage {
  private readonly location = inject(Location);
  private readonly router = inject(Router);
  protected readonly t = ta;

  /** Parámetros de la URL (withComponentInputBinding). */
  readonly returnUrl = input<string>();
  readonly sessionExpired = input<string>();

  protected volver(): void {
    // Angular apunta en el historial cuántas navegaciones lleva: si hay una anterior dentro de la app, se vuelve a ella.
    const navegaciones = (this.location.getState() as { navigationId?: number } | null)?.navigationId ?? 1;
    if (navegaciones > 1) this.location.back();
    else void this.router.navigateByUrl('/paquete');
  }
}
