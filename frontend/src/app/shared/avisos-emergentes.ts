import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { Router } from '@angular/router';
import { Aviso } from '../core/avisos/avisos.api';
import { AvisosService } from '../core/avisos/avisos.service';
import { tav } from './avisos.textos';
import { Icon } from './icon';

/**
 * Avisos que no pueden esperar (RNF-12, RF-55): los críticos y los que piden confirmación se
 * enseñan en cuanto llegan por el canal, en cualquier pantalla. Va una sola vez, en `app.html`.
 */
@Component({
  selector: 'app-avisos-emergentes',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (avisos.emergentes().length) {
      <div class="pila" role="region" [attr.aria-label]="t('avisos.critico')">
        @for (a of avisos.emergentes(); track a.id) {
          <article class="aviso" [class.critico]="a.prioridad === 'critica'" role="alert">
            <app-icon name="alert" [size]="20" />
            <div class="txt">
              <strong>{{ a.titulo }}</strong>
              @if (a.cuerpo) { <span>{{ a.cuerpo }}</span> }
            </div>
            <div class="acc">
              @if (avisos.enlace(a)) { <button type="button" class="ver" (click)="ver(a)">{{ t('avisos.ver') }}</button> }
              @if (a.requiere_confirmacion) {
                <button type="button" class="conf" (click)="avisos.confirmar(a)">{{ t('avisos.confirmar') }}</button>
              } @else {
                <button type="button" class="x" (click)="cerrar(a)" [attr.aria-label]="t('avisos.cerrar')"><app-icon name="close" [size]="16" /></button>
              }
            </div>
          </article>
        }
      </div>
    }
  `,
  styles: `
    .pila { position: fixed; top: 64px; right: 24px; z-index: 60; display: flex; flex-direction: column; gap: 10px; width: min(420px, calc(100vw - 32px)); }
    .aviso { display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px; border-radius: 14px; background: var(--navy); color: #fff;
      box-shadow: 0 18px 40px -12px rgba(16, 32, 64, 0.5); animation: entra 0.25s ease-out; }
    .aviso.critico { background: #8a1f1f; }
    .txt { flex: 1; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
    .txt strong { font-size: 14px; }
    .acc { display: flex; flex-direction: column; gap: 6px; align-items: flex-end; }
    .ver, .conf { height: 30px; padding: 0 12px; border: 0; border-radius: 8px; font: inherit; font-size: 12px; font-weight: 700; cursor: pointer; }
    .ver { background: rgba(255, 255, 255, 0.15); color: #fff; }
    .conf { background: #fff; color: var(--navy); }
    .x { display: flex; padding: 4px; border: 0; border-radius: 8px; background: transparent; color: #fff; cursor: pointer; }
    @keyframes entra { from { opacity: 0; transform: translateY(-8px); } }
    @media (max-width: 720px) { .pila { top: 12px; right: 16px; } }
  `,
})
export class AvisosEmergentes {
  protected readonly avisos = inject(AvisosService);
  private readonly router = inject(Router);
  protected readonly t = tav;

  protected ver(a: Aviso): void {
    const ruta = this.avisos.enlace(a);
    this.avisos.marcarLeido(a);
    if (!a.requiere_confirmacion) this.avisos.cerrarEmergente(a.id);
    if (ruta) this.router.navigateByUrl(ruta);
  }

  protected cerrar(a: Aviso): void {
    this.avisos.marcarLeido(a);
    this.avisos.cerrarEmergente(a.id);
  }
}
