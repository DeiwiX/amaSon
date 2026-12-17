import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';
import { Icon } from '../../shared/icon';
import { Tracking } from './tracking.api';

interface Stage {
  code: string;
  name: string;
  icon: string;
  at: string | null;
  state: 'done' | 'now' | 'next';
}

/**
 * Vista gráfica del recorrido del paquete: Registrado → En almacén → En reparto → Entregado
 * (o «En punto de recogida»). El tramo completado se pinta en azul, la etapa actual en naranja
 * y, mientras va en reparto, la furgoneta avanza por el último tramo según las paradas que quedan.
 */
@Component({
  selector: 'app-journey',
  imports: [Icon, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './journey.html',
  styleUrl: './journey.css',
})
export class Journey {
  readonly tracking = input.required<Tracking>();

  protected readonly stages = computed<Stage[]>(() => {
    const t = this.tracking();
    const atOf = (code: string) => [...t.events].reverse().find((e) => e.status === code)?.at ?? null;
    // A un punto de recogida (RF-64), la última etapa es el punto hasta que el cliente lo recoge.
    const last = t.status.code === 'en_punto' || (t.pickupPoint && t.status.code !== 'entregado')
      ? { code: 'en_punto', name: 'En punto de recogida', icon: 'bag' }
      : { code: 'entregado', name: t.pickupPoint ? 'Recogido' : 'Entregado', icon: 'check' };
    const base = [
      { code: 'registrado', name: 'Registrado', icon: 'box' },
      t.fromSeller
        ? { code: 'en_almacen', name: 'Recogida en el vendedor', icon: 'stock' }
        : { code: 'en_almacen', name: 'En almacén', icon: 'stock' },
      { code: 'en_reparto', name: 'En reparto', icon: 'truck' },
      last,
    ];
    // En transporte ya ha salido del almacén: esa etapa queda hecha y la furgoneta va por el tramo
    // siguiente, sin etapa actual.
    if (t.status.code === 'en_transito') {
      const cur = base.findIndex((s) => s.code === 'en_almacen');
      return base.map((s, i) => ({ ...s, at: i <= cur ? atOf(s.code) : null, state: i <= cur ? 'done' : 'next' }));
    }
    // Etapa actual: la del estado del paquete; si es otro (incidencia, devuelto…), la del último evento conocido.
    let cur = base.findIndex((s) => s.code === t.status.code);
    if (cur < 0) cur = Math.max(0, ...base.map((s, i) => (atOf(s.code) ? i : 0)));
    return base.map((s, i) => ({
      ...s,
      at: i <= cur ? atOf(s.code) : null,
      state: i < cur ? 'done' : i === cur ? (t.status.final ? 'done' : 'now') : 'next',
    }));
  });

  protected readonly current = computed(() => this.stages().find((s) => s.state === 'now')?.name ?? this.tracking().status.name);

  /** Tramo en el que va la furgoneta: del almacén al reparto en transporte, del reparto a la entrega en reparto; o -1. */
  protected readonly vanOn = computed(() => {
    const code = this.tracking().status.code;
    return code === 'en_reparto' ? 2 : code === 'en_transito' ? 1 : -1;
  });

  /** Avance del tramo de reparto: sin directo, un primer cuarto; en directo, según las paradas que quedan. */
  private readonly routeProgress = computed(() => {
    const live = this.tracking().live;
    if (live.stopsRemaining === null) return 10;
    if (!live.enabled) return 25;
    return Math.round(40 + 55 * ((live.threshold - live.stopsRemaining) / live.threshold));
  });

  protected segFill(i: number): number {
    const st = this.stages();
    if (st[i + 1].state === 'done' || st[i + 1].state === 'now') return 100;
    if (this.vanOn() !== i) return 0;
    return this.tracking().status.code === 'en_transito' ? 50 : this.routeProgress();
  }

  protected readonly stopsNote = computed(() => {
    const t = this.tracking();
    const n = t.live.stopsRemaining;
    if (t.status.code !== 'en_reparto' || n === null) return null;
    return n === 1 ? 'La furgoneta va camino de tu parada.' : `La furgoneta está a ${n} paradas de la tuya.`;
  });
}
