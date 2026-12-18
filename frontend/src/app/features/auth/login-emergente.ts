import { AfterViewInit, ChangeDetectionStrategy, Component, OnDestroy, input, output, viewChild } from '@angular/core';
import { Icon } from '../../shared/icon';
import { ta } from './acceso.textos';
import { LoginForm } from './login-form';

/**
 * Inicio de sesión en ventana emergente, centrada sobre la página y con el fondo difuminado. Se cierra
 * con la X, pulsando fuera o con Escape. La usa el carrito del Marketplace (RF-142) para que el comprador
 * entre sin salir del carrito.
 */
@Component({
  selector: 'app-login-emergente',
  imports: [Icon, LoginForm],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(document:keydown.escape)': 'cerrar.emit()' },
  template: `
    <div class="fondo" (click)="clicFondo($event)">
      <div class="ventana" role="dialog" aria-modal="true" aria-labelledby="login-emergente-titulo">
        <button type="button" class="cerrar" (click)="cerrar.emit()" [attr.aria-label]="ta('acceso.cerrar')" [title]="ta('acceso.cerrar')">
          <app-icon name="close" [size]="18" />
        </button>
        <app-login-form [returnUrl]="returnUrl()" [subtitulo]="subtitulo()" [emergente]="true" tituloId="login-emergente-titulo" (entrado)="cerrar.emit()" />
      </div>
    </div>
  `,
  styles: `
    .fondo { position: fixed; inset: 0; z-index: 1000; display: flex; align-items: center; justify-content: center; padding: 16px;
      overflow-y: auto; background: rgba(16, 41, 77, 0.38); backdrop-filter: blur(6px); -webkit-backdrop-filter: blur(6px);
      animation: fade-in 0.2s ease-out both; }
    .ventana { position: relative; width: 100%; max-width: 440px; margin: auto; }
    .cerrar { position: absolute; top: 12px; right: 12px; z-index: 1; width: 36px; height: 36px; border: 0; border-radius: 10px;
      display: flex; align-items: center; justify-content: center; background: transparent; color: var(--text-2); cursor: pointer; }
    .cerrar:hover { background: rgba(16, 41, 77, 0.08); color: var(--navy); }
    .cerrar:focus-visible { outline: none; box-shadow: var(--ring); }
  `,
})
export class LoginEmergente implements AfterViewInit, OnDestroy {
  /** Adónde ir tras entrar. */
  readonly returnUrl = input<string>();
  readonly subtitulo = input<string>();
  readonly cerrar = output<void>();
  protected readonly ta = ta;
  private readonly formulario = viewChild.required(LoginForm);
  private readonly overflowPrevio = document.body.style.overflow;

  ngAfterViewInit(): void {
    // Sin desplazar la página de detrás mientras la ventana está abierta.
    document.body.style.overflow = 'hidden';
    this.formulario().enfocar();
  }

  ngOnDestroy(): void {
    document.body.style.overflow = this.overflowPrevio;
  }

  /** Solo cierra si se pulsa en el fondo, no dentro de la ventana. */
  protected clicFondo(e: MouseEvent): void {
    if (e.target === e.currentTarget) this.cerrar.emit();
  }
}
