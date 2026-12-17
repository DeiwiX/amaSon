import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, ElementRef, inject, input, signal } from '@angular/core';
import { Router } from '@angular/router';
import { Aviso } from '../core/avisos/avisos.api';
import { AvisosService } from '../core/avisos/avisos.service';
import { tav } from './avisos.textos';
import { Icon } from './icon';

/**
 * Campana de avisos (RF-88, RNF-12): el globo con los no leídos llega en directo por el canal
 * `/api/v1/eventos` (AvisosService). Al abrirla se ven los últimos avisos; al pulsar uno se marca
 * como leído y, si se refiere a un registro, se abre su pantalla.
 * Solo aparece si el usuario puede ver sus avisos y el servidor tiene el módulo notif.
 */
@Component({
  selector: 'app-campana',
  imports: [Icon, DatePipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(document:click)': 'fuera($event)', '(document:keydown.escape)': 'abierta.set(false)' },
  template: `
    @if (avisos.modo() !== 'apagado') {
      <button type="button" class="boton" [class.claro]="tono() === 'claro'" (click)="alternar()" [attr.aria-expanded]="abierta()"
        [attr.aria-label]="avisos.noLeidos() ? t('avisos.campana_sin_leer', { n: avisos.noLeidos() }) : t('avisos.campana')" [title]="t('avisos.campana')">
        <app-icon name="bell" [size]="18" />
        @if (avisos.noLeidos()) {
          <span class="globo" [class.critico]="(avisos.resumen()?.criticos_no_leidos ?? 0) > 0" aria-hidden="true">{{ avisos.noLeidos() > 99 ? '99+' : avisos.noLeidos() }}</span>
        }
      </button>
      @if (abierta()) {
        <section class="panel" role="dialog" [attr.aria-label]="t('avisos.titulo')">
          <header>
            <strong>{{ t('avisos.titulo') }}</strong>
            <button type="button" class="enlace" [disabled]="!avisos.noLeidos()" (click)="avisos.marcarTodos()">{{ t('avisos.marcar_todos') }}</button>
          </header>
          @if (avisos.modo() === 'conectando') { <p class="nota">{{ t('avisos.sin_directo') }}</p> }
          @if (!avisos.recientes().length) {
            <p class="vacio">{{ t('avisos.vacio') }}</p>
          } @else {
            <ul>
              @for (a of avisos.recientes(); track a.id) {
                <li [class.nuevo]="!a.leido_en" [class.critico]="a.prioridad === 'critica'">
                  <button type="button" class="aviso" (click)="abrir(a)">
                    <span class="titulo">{{ a.titulo }}</span>
                    @if (a.cuerpo) { <span class="cuerpo">{{ a.cuerpo }}</span> }
                    <span class="cuando">{{ a.creado_en | date: 'd MMM, HH:mm' }}</span>
                  </button>
                  @if (a.requiere_confirmacion) {
                    @if (a.confirmado_en) { <span class="ok">{{ t('avisos.confirmado') }}</span> }
                    @else { <button type="button" class="confirmar" (click)="avisos.confirmar(a)">{{ t('avisos.confirmar') }}</button> }
                  }
                </li>
              }
            </ul>
          }
        </section>
      }
    }
  `,
  styles: `
    :host { position: relative; display: inline-flex; }
    .boton { position: relative; display: inline-flex; align-items: center; justify-content: center; width: 36px; height: 34px; border: 0; border-radius: 10px;
      background: transparent; color: var(--on-navy); cursor: pointer; }
    .boton:hover { color: #fff; background: rgba(255, 255, 255, 0.1); }
    .boton.claro { color: var(--navy); }
    .boton.claro:hover { background: #eef2f8; color: var(--navy); }
    .globo { position: absolute; top: 2px; right: 0; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; background: var(--orange); color: #fff;
      font-size: 11px; font-weight: 800; line-height: 18px; text-align: center; }
    .globo.critico { background: #c62828; }
    .panel { position: absolute; top: calc(100% + 8px); right: 0; z-index: 50; width: min(380px, calc(100vw - 24px)); max-height: 70vh; overflow: auto;
      background: #fff; color: var(--text); border-radius: 14px; box-shadow: var(--sh-1), 0 18px 40px -12px rgba(16, 32, 64, 0.35); }
    header { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 12px 14px; border-bottom: 1px solid var(--border); position: sticky; top: 0; background: #fff; }
    .enlace { border: 0; background: none; color: var(--navy); font: inherit; font-size: 12px; font-weight: 700; cursor: pointer; }
    .enlace:disabled { color: var(--text-2); cursor: default; }
    ul { list-style: none; margin: 0; padding: 4px; }
    li { display: flex; flex-direction: column; gap: 6px; padding: 4px; border-radius: 10px; }
    li.nuevo { background: #f3f6fb; }
    li.critico { box-shadow: inset 3px 0 0 #c62828; }
    .aviso { display: flex; flex-direction: column; gap: 2px; width: 100%; padding: 6px 8px; border: 0; background: none; text-align: left; font: inherit; color: inherit; cursor: pointer; border-radius: 8px; }
    .aviso:hover { background: #eef2f8; }
    .titulo { font-weight: 700; font-size: 13px; }
    li.nuevo .titulo::before { content: ''; display: inline-block; width: 7px; height: 7px; margin-right: 6px; border-radius: 50%; background: var(--orange); vertical-align: middle; }
    .cuerpo { font-size: 12px; color: var(--text-2); }
    .cuando { font-size: 11px; color: var(--text-2); }
    .confirmar { align-self: flex-start; margin: 0 8px 6px; height: 30px; padding: 0 12px; border: 0; border-radius: 8px; background: var(--navy); color: #fff; font: inherit; font-size: 12px; font-weight: 700; cursor: pointer; }
    .ok { margin: 0 8px 6px; font-size: 12px; color: #1d6b3a; font-weight: 700; }
    .vacio, .nota { margin: 0; padding: 14px; font-size: 13px; color: var(--text-2); }
    .nota { padding-bottom: 0; font-size: 12px; }
  `,
})
export class Campana {
  protected readonly avisos = inject(AvisosService);
  private readonly router = inject(Router);
  private readonly el = inject(ElementRef<HTMLElement>);
  protected readonly t = tav;
  /** `oscuro` sobre la barra marino; `claro` sobre fondo blanco (cabecera del móvil). */
  readonly tono = input<'oscuro' | 'claro'>('oscuro');
  protected readonly abierta = signal(false);

  protected alternar(): void {
    this.abierta.update((v) => !v);
    if (this.abierta()) this.avisos.cargarRecientes();
  }

  protected abrir(a: Aviso): void {
    this.avisos.marcarLeido(a);
    const ruta = this.avisos.enlace(a);
    if (ruta) {
      this.abierta.set(false);
      this.router.navigateByUrl(ruta);
    }
  }

  protected fuera(ev: Event): void {
    if (this.abierta() && !this.el.nativeElement.contains(ev.target as Node)) this.abierta.set(false);
  }
}
