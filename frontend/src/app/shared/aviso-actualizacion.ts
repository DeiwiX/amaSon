import { ChangeDetectionStrategy, Component, effect, inject, signal } from '@angular/core';
import { Actualizacion } from '../core/api/actualizacion';

/** Segundos que se espera antes de instalar sola la versión nueva. */
const CUENTA_ATRAS = 10;

/**
 * Aviso de versión nueva del ejecutable de escritorio conectado (ADR-0019) [PROVISIONAL · PI-72].
 * Se instala sola tras una cuenta atrás, salvo que se pulse «Más tarde» (se volverá a ofrecer al
 * abrir la app). Textos en el código hasta que el backend sirva `/contenidos` en esta pantalla:
 * [PROVISIONAL · RF-139], claves `actualizacion.*`.
 */
@Component({
  selector: 'app-aviso-actualizacion',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @switch (act.estado().tipo) {
      @case ('disponible') {
        <div
          class="aviso anim-fade-up"
          role="alertdialog"
          aria-live="assertive"
          aria-label="Versión nueva de amaSón"
        >
          <span>
            Hay una versión nueva de amaSón ({{ version() }}). Se instalará en {{ segundos() }} s y
            la app se volverá a abrir.
          </span>
          <button type="button" class="principal" (click)="act.instalar()">Actualizar ahora</button>
          <button type="button" (click)="act.descartar()">Más tarde</button>
        </div>
      }
      @case ('instalando') {
        <div class="aviso" role="status" aria-live="polite">
          <span
            >Instalando la versión {{ version() }}… La app se cerrará y se volverá a abrir
            sola.</span
          >
        </div>
      }
      @case ('error') {
        <div class="aviso" role="alert">
          <span>No se ha podido actualizar: {{ mensaje() }}</span>
          <button type="button" (click)="act.descartar()">Cerrar</button>
        </div>
      }
    }
  `,
  styles: `
    .aviso {
      position: fixed;
      left: 50%;
      transform: translateX(-50%);
      top: 16px;
      z-index: 50;
      display: flex;
      align-items: center;
      gap: 12px;
      max-width: min(720px, calc(100vw - 24px));
      padding: 12px 12px 12px 16px;
      border-radius: 12px;
      background: var(--navy);
      color: #fff;
      box-shadow: var(--sh-2, 0 8px 24px rgba(16, 41, 77, 0.3));
      font-size: 14px;
    }
    button {
      border: 1px solid rgba(255, 255, 255, 0.5);
      background: transparent;
      color: #fff;
      border-radius: 8px;
      padding: 6px 12px;
      cursor: pointer;
      white-space: nowrap;
      font: inherit;
    }
    button.principal {
      background: var(--orange);
      border-color: var(--orange);
      font-weight: 700;
    }
  `,
})
export class AvisoActualizacion {
  protected readonly act = inject(Actualizacion);
  protected readonly segundos = signal(CUENTA_ATRAS);

  constructor() {
    effect((onCleanup) => {
      if (this.act.estado().tipo !== 'disponible') return;
      this.segundos.set(CUENTA_ATRAS);
      const t = setInterval(() => {
        const quedan = this.segundos() - 1;
        this.segundos.set(quedan);
        if (quedan <= 0) {
          clearInterval(t);
          void this.act.instalar();
        }
      }, 1000);
      onCleanup(() => clearInterval(t));
    });
  }

  protected version(): string {
    const e = this.act.estado();
    return e.tipo === 'disponible' || e.tipo === 'instalando' ? e.version : '';
  }

  protected mensaje(): string {
    const e = this.act.estado();
    return e.tipo === 'error' ? e.mensaje : '';
  }
}
