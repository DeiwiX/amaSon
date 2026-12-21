import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, DestroyRef, computed, effect, inject, input, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { tm } from '../marketplace/marketplace.textos';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { PackageService } from '../package/package.service';
import { AuthorizeCard } from './authorize-card';
import { Journey } from './journey';
import { LiveMap } from './live-map';
import { DeliveryAuthorization, Tracking, TrackingApi } from './tracking.api';

/** Cada cuánto se refresca el seguimiento mientras está en directo. */
const REFRESH_MS = 4_000;

/**
 * Seguimiento público por número de pedido (RF-26, PI-71), sin sesión ni código de verificación.
 * [PROPUESTA · RF-135, RN-26] El mapa muestra el punto de espera cuando corresponde y, por
 * defecto, la furgoneta durante todo el reparto.
 */
@Component({
  selector: 'app-tracking-page',
  imports: [Icon, Logo, Journey, LiveMap, RouterLink, DatePipe, AuthorizeCard],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './tracking.page.html',
  styleUrl: './tracking.page.css',
})
export class TrackingPage {
  /** Viene de la ruta /seguimiento/:id (withComponentInputBinding). */
  readonly id = input.required<string>();

  private readonly api = inject(TrackingApi);
  private readonly packages = inject(PackageService);
  protected readonly auth = inject(AuthService);
  protected readonly tx = tm;

  protected readonly refreshSeconds = REFRESH_MS / 1000;
  protected readonly refreshMs = REFRESH_MS;
  protected readonly data = signal<Tracking | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly reversedEvents = computed(() => [...(this.data()?.events ?? [])].reverse());
  /** Progreso hacia la activación del directo: con 12 paradas y umbral 7 marca el 58 %. */
  protected readonly meter = computed(() => {
    const live = this.data()?.live;
    if (!live?.stopsRemaining) return 0;
    return Math.min(100, Math.round((live.threshold / live.stopsRemaining) * 100));
  });

  /** El repartidor ha avisado de que está en la puerta y no abre nadie (PI-49). */
  protected readonly atDoor = computed(() => !!this.data()?.authorization?.doorNoticeAt);

  private timer: ReturnType<typeof setTimeout> | undefined;

  /** Tras autorizar o anular, se actualiza solo ese bloque sin esperar al siguiente refresco. */
  protected authorizationChanged(a: DeliveryAuthorization): void {
    const t = this.data();
    if (t) this.data.set({ ...t, authorization: a });
  }

  constructor() {
    inject(DestroyRef).onDestroy(() => clearTimeout(this.timer));
    effect(() => {
      const id = this.id().toUpperCase();
      this.data.set(null);
      this.error.set(null);
      this.load(id);
    });
  }

  private load(id: string): void {
    clearTimeout(this.timer);
    this.api.get(id).subscribe({
      next: (t) => {
        this.packages.remember(t.orderNumber);
        this.data.set(t);
        // En directo se refresca cada 4 s; si hay punto de espera o paradas pendientes, cada 30 s.
        if (!t.status.final && (t.live.stopsRemaining !== null || t.waitingAt)) {
          this.timer = setTimeout(() => this.load(id), t.live.enabled ? REFRESH_MS : 30_000);
        }
      },
      error: (e) => {
        const err = toApiError(e);
        if (err.status === 404) this.error.set(err.title);
        else if (this.data()) this.timer = setTimeout(() => this.load(id), REFRESH_MS * 2);
        else this.error.set(err.title);
      },
    });
  }
}
