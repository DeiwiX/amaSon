import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { tp } from './puntos.textos';
import { SelectorPunto } from './selector-punto';

/**
 * Puntos de recogida disponibles para los clientes (RF-63). Pública, sin sesión: solo nombre,
 * dirección y horario, sin datos de contacto ni condiciones (decisión D-01 del 17 dic 2026, sobre la
 * ruta pública GET /puntos/disponibles de la PR 43).
 */
@Component({
  selector: 'app-puntos-disponibles-page',
  imports: [RouterLink, Icon, Logo, SelectorPunto],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/controles.css', '../marketplace/marketplace.css'],
  template: `
    <nav class="barra" aria-label="amaSón">
      <a class="marca" routerLink="/paquete"><app-logo [size]="30" /><span>amaSón</span></a>
      <span class="hueco"></span>
      <a class="enlace" routerLink="/paquete"><app-icon name="truck" [size]="18" /><span class="txt">{{ tp('puntos_disponibles.seguir') }}</span></a>
      @if (auth.isAuthenticated()) {
        <a class="enlace" routerLink="/panel"><app-icon name="dashboard" [size]="18" /><span class="txt">{{ tp('puntos_disponibles.panel') }}</span></a>
      } @else {
        <a class="enlace" routerLink="/login"><app-icon name="user" [size]="18" /><span class="txt">{{ tp('puntos_disponibles.entrar') }}</span></a>
      }
    </nav>
    <header>
      <h1>{{ tp('puntos_disponibles.titulo') }}</h1>
      <p>{{ tp('puntos_disponibles.subtitulo') }}</p>
    </header>
    <main>
      <section class="card anim-fade-up"><app-selector-punto /></section>
    </main>
  `,
  styles: `
    .barra { display: flex; align-items: center; gap: 8px; padding: 12px 32px; background: var(--grad-navy); color: #fff; box-shadow: var(--sh-navy); }
    .marca { display: flex; align-items: center; gap: 10px; color: #fff; text-decoration: none; font-weight: 800; font-size: 18px; }
    .hueco { flex: 1 1 auto; }
    .enlace { display: inline-flex; align-items: center; gap: 6px; height: 36px; padding: 0 12px; border-radius: 10px; color: var(--on-navy); text-decoration: none; font-weight: 600; font-size: 13px; }
    .enlace:hover { color: #fff; background: rgba(255, 255, 255, 0.08); }
    @media (max-width: 720px) { .barra { padding: 10px 14px; } .txt { display: none; } }
  `,
})
export class PuntosDisponiblesPage {
  protected readonly auth = inject(AuthService);
  protected readonly tp = tp;
}
