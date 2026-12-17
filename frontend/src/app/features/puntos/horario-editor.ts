import { ChangeDetectionStrategy, Component, computed, input, output } from '@angular/core';
import { Icon } from '../../shared/icon';
import type { Turno } from './puntos.api';
import { DIAS, errorHorario, tp } from './puntos.textos';

/**
 * Editor del horario de apertura de un punto (PI-44): una fila por día, con hasta 4 turnos. Emite la
 * lista completa cada vez que cambia; quien lo usa decide cuándo guardarla. Comprueba lo mismo que
 * el servidor, que vuelve a comprobarlo.
 */
@Component({
  selector: 'app-horario-editor',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="horario" role="group" aria-label="Horario de apertura">
      @for (d of dias; track d) {
        <div class="dia">
          <span class="nombre">{{ DIAS[d] }}</span>
          <span class="turnos">
            @for (t of turnosDe(d); track t.i) {
              <span class="turno">
                <input type="time" [attr.aria-label]="DIAS[d] + ', apertura'" [value]="t.apertura" (change)="cambiar(t.i, 'apertura', $any($event.target).value)">
                <span aria-hidden="true">–</span>
                <input type="time" [attr.aria-label]="DIAS[d] + ', cierre'" [value]="t.cierre" (change)="cambiar(t.i, 'cierre', $any($event.target).value)">
                <button type="button" class="ghost icon-btn sm" (click)="quitar(t.i)" [attr.aria-label]="'Quitar turno del ' + DIAS[d].toLowerCase()"><app-icon name="close" [size]="12" /></button>
              </span>
            } @empty { <span class="cerrado">{{ tp('horario.sin_turnos') }}</span> }
            @if (turnosDe(d).length < 4) {
              <button type="button" class="ghost sm" (click)="anadir(d)" [attr.aria-label]="tp('horario.anadir') + ' el ' + DIAS[d].toLowerCase()"><app-icon name="plus" [size]="12" /></button>
            }
          </span>
        </div>
      }
      <div class="pie">
        <button type="button" class="ghost sm" [disabled]="!turnosDe(1).length" (click)="copiarLunes()">{{ tp('horario.copiar') }}</button>
        <button type="button" class="ghost sm" [disabled]="!valor().length" (click)="cambio.emit([])">{{ tp('horario.vaciar') }}</button>
      </div>
      @if (error(); as e) { <p class="error" role="alert">{{ e }}</p> } @else { <p class="hint">{{ tp('horario.ayuda') }}</p> }
    </div>
  `,
  styles: `
    .ghost { display: inline-flex; align-items: center; justify-content: center; gap: 4px; height: 30px; padding: 0 10px; border-radius: 8px; font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
    .ghost.icon-btn { width: 26px; height: 26px; padding: 0; }
    .ghost:disabled { opacity: 0.5; cursor: default; }
    .horario { display: flex; flex-direction: column; gap: 6px; }
    .dia { display: grid; grid-template-columns: 96px 1fr; align-items: center; gap: 8px; min-height: 36px; }
    .nombre { font-size: 13px; font-weight: 600; color: var(--navy); }
    .turnos { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
    .turno { display: inline-flex; align-items: center; gap: 4px; padding: 2px 4px; border: 1px solid var(--border); border-radius: 8px; background: #fff; }
    .turno input { height: 30px; border: 1px solid var(--field-border); border-radius: 6px; padding: 0 4px; font: inherit; font-size: 13px; }
    .cerrado { font-size: 12px; color: var(--text-2); }
    .pie { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 4px; }
    .error { margin: 0; font-size: 12px; color: #8a1f1f; }
    .hint { margin: 0; font-size: 12px; color: var(--text-2); }
    @media (max-width: 560px) { .dia { grid-template-columns: 1fr; } }
  `,
})
export class HorarioEditor {
  readonly valor = input.required<Turno[]>();
  readonly cambio = output<Turno[]>();

  protected readonly tp = tp;
  protected readonly DIAS = DIAS;
  protected readonly dias = [1, 2, 3, 4, 5, 6, 7];
  protected readonly error = computed(() => errorHorario(this.valor()));

  /** Turnos del día con su posición en la lista, ordenados por la apertura. */
  protected turnosDe(dia: number): (Turno & { i: number })[] {
    return this.valor()
      .map((t, i) => ({ ...t, i }))
      .filter((t) => t.dia_semana === dia)
      .sort((a, b) => a.apertura.localeCompare(b.apertura));
  }

  protected anadir(dia: number): void {
    const previos = this.turnosDe(dia);
    const ultimo = previos[previos.length - 1];
    const nuevo: Turno = ultimo ? { dia_semana: dia, apertura: ultimo.cierre < '17:00' ? '17:00' : ultimo.cierre, cierre: '20:30' } : { dia_semana: dia, apertura: '09:30', cierre: '14:00' };
    this.cambio.emit([...this.valor(), nuevo]);
  }

  protected quitar(i: number): void {
    this.cambio.emit(this.valor().filter((_, j) => j !== i));
  }

  protected cambiar(i: number, campo: 'apertura' | 'cierre', v: string): void {
    this.cambio.emit(this.valor().map((t, j) => (j === i ? { ...t, [campo]: v } : t)));
  }

  /** Copia los turnos del lunes a martes, miércoles, jueves y viernes. */
  protected copiarLunes(): void {
    const lunes = this.valor().filter((t) => t.dia_semana === 1);
    const resto = this.valor().filter((t) => t.dia_semana === 1 || t.dia_semana > 5);
    const copias = [2, 3, 4, 5].flatMap((d) => lunes.map((t) => ({ ...t, dia_semana: d })));
    this.cambio.emit([...resto, ...copias]);
  }
}
