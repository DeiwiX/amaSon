import { ChangeDetectionStrategy, Component, input } from '@angular/core';
import { Logo } from '../../shared/logo';
import { LoginForm } from './login-form';

/** Pantalla de inicio de sesión (/login): panel de marca y el formulario de acceso. */
@Component({
  selector: 'app-login-page',
  imports: [Logo, LoginForm],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css'],
  templateUrl: './login.page.html',
})
export class LoginPage {
  /** Parámetros de la URL (withComponentInputBinding). */
  readonly returnUrl = input<string>();
  readonly sessionExpired = input<string>();
}
