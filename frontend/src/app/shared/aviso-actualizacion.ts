import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { Actualizacion } from '../core/api/actualizacion';

/**
 * Pantalla de actualización del ejecutable de escritorio conectado (ADR-0019) [PROVISIONAL ·
 * PI-72]. Si al abrir la app hay una versión nueva, la tapa mientras se instala; después la app se
 * vuelve a abrir sola. Si falla, se puede seguir con la versión instalada. Textos en el código
 * hasta que el backend sirva `/contenidos` en esta pantalla: [PROVISIONAL · RF-139], claves
 * `actualizacion.*`.
 */
@Component({
  selector: 'app-aviso-actualizacion',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @switch (act.estado().tipo) {
      @case ('instalando') {
        <div class="fondo" role="status" aria-live="polite">
          <div class="caja">
            <strong>Actualizando amaSón a la versión {{ version() }}…</strong>
            <span>La aplicación se cerrará y se volverá a abrir sola en unos segundos.</span>
          </div>
        </div>
      }
      @case ('error') {
        <div class="fondo" role="alertdialog" aria-label="No se ha podido actualizar">
          <div class="caja">
            <strong>No se ha podido actualizar amaSón</strong>
            <span>{{ mensaje() }}</span>
            <button type="button" (click)="act.descartar()">Seguir con esta versión</button>
          </div>
        </div>
      }
    }
  `,
  styles: `
    .fondo {
      position: fixed;
      inset: 0;
      z-index: 100;
      display: grid;
      place-items: center;
      padding: 24px;
      background: rgba(16, 41, 77, 0.92);
    }
    .caja {
      display: flex;
      flex-direction: column;
      gap: 12px;
      max-width: 460px;
      padding: 24px;
      border-radius: 16px;
      background: #fff;
      color: var(--navy);
      text-align: center;
      box-shadow: var(--sh-2, 0 8px 24px rgba(16, 41, 77, 0.3));
    }
    strong {
      font-size: 18px;
    }
    button {
      align-self: center;
      border: 0;
      border-radius: 8px;
      padding: 8px 16px;
      cursor: pointer;
      font: inherit;
      font-weight: 700;
      background: var(--orange);
      color: #fff;
    }
  `,
})
export class AvisoActualizacion {
  protected readonly act = inject(Actualizacion);

  protected version(): string {
    const e = this.act.estado();
    return e.tipo === 'disponible' || e.tipo === 'instalando' ? e.version : '';
  }

  protected mensaje(): string {
    const e = this.act.estado();
    return e.tipo === 'error' ? e.mensaje : '';
  }
}
