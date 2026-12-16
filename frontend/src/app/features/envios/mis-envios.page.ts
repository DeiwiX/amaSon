import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { MarketplaceBarra } from '../marketplace/marketplace-barra';
import { formatImporte } from '../pedidos/pedidos.api';
import { Envio, ParticularesApi } from './particulares.api';
import { ESTADO_ENVIO_TEXTOS, te } from './particulares.textos';

/** Mis envíos (RF-26, RF-70; envios.mis_envios_ver): los que ha contratado el cliente, con el pago simulado. [PROPUESTA · RL2] */
@Component({
  selector: 'app-mis-envios-page',
  imports: [RouterLink, MarketplaceBarra, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mis-envios.page.html',
  styleUrl: './envios.css',
})
export class MisEnviosPage {
  private readonly api = inject(ParticularesApi);
  protected readonly t = te;
  protected readonly estadoTexto = ESTADO_ENVIO_TEXTOS;
  protected readonly importe = formatImporte;
  protected readonly envios = signal<Envio[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.api.misEnvios({ tam: 100 }).subscribe({
      next: (p) => {
        this.envios.set(p.datos);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected pagar(e: Envio): void {
    this.api.pagar(e.id).subscribe({
      next: (f) => this.envios.update((l) => l.map((x) => (x.id === f.id ? f : x))),
      error: (err) => this.error.set(toApiError(err).title),
    });
  }
}
