import { ChangeDetectionStrategy, Component, computed, inject, output } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { NavigationEnd, Router, RouterLink } from '@angular/router';
import { filter, map } from 'rxjs';
import { AuthService } from '../core/auth/auth.service';
import { ClaveBarra, tb } from './barra-superior.textos';
import { CampanaAvisos } from './campana-avisos';
import { Icon } from './icon';
import { Logo } from './logo';

/** Atajo de la barra: se enseña si el usuario tiene alguno de los permisos y el módulo está activo. */
export interface Atajo {
  clave: ClaveBarra;
  ruta: string;
  icono: string;
  permisos: string[];
  modulo: string;
  /** [PROVISIONAL] Pantalla que solo funciona con el módulo simulado (ver AppModule.soloSimulado). */
  soloSimulado?: boolean;
}

const A = {
  marketplace: { clave: 'barra.marketplace', ruta: '/marketplace', icono: 'bag', permisos: ['marketplace.comprar'], modulo: 'marketplace' },
  misPedidos: { clave: 'barra.mis_pedidos', ruta: '/pedidos', icono: 'cart', permisos: ['pedidos.mis_pedidos_ver'], modulo: 'pedidos' },
  pedidos: { clave: 'barra.pedidos', ruta: '/pedidos', icono: 'cart', permisos: ['pedidos.pedidos_ver'], modulo: 'pedidos' },
  nuevoPedido: { clave: 'barra.nuevo_pedido', ruta: '/pedidos/nuevo', icono: 'plus', permisos: ['pedidos.pedidos_crear'], modulo: 'pedidos' },
  seguir: { clave: 'barra.seguir', ruta: '/paquete', icono: 'truck', permisos: [], modulo: '' },
  articulos: { clave: 'barra.articulos', ruta: '/catalogo/articulos', icono: 'box', permisos: ['catalogo.articulos_ver'], modulo: 'catalogo' },
  impuestos: { clave: 'barra.impuestos', ruta: '/catalogo/impuestos', icono: 'invoice', permisos: ['catalogo.articulos_ver'], modulo: 'catalogo' },
  configuracion: { clave: 'barra.configuracion', ruta: '/configuracion', icono: 'gear', permisos: ['ident.parametros_gestionar'], modulo: 'ident' },
  ordenes: { clave: 'barra.ordenes', ruta: '/logistica/ordenes', icono: 'truck', permisos: ['envios.ordenes_ver'], modulo: 'envios' },
  clientes: { clave: 'barra.clientes', ruta: '/clientes', icono: 'people', permisos: ['terceros.clientes_ver'], modulo: 'terceros' },
  proveedores: { clave: 'barra.proveedores', ruta: '/proveedores', icono: 'factory', permisos: ['terceros.proveedores_ver'], modulo: 'terceros' },
  solicitudes: { clave: 'barra.solicitudes', ruta: '/solicitudes', icono: 'inbox', permisos: ['terceros.solicitudes_ver'], modulo: 'terceros' },
  documentos: { clave: 'barra.documentos', ruta: '/documentos', icono: 'archive', permisos: ['docs.documentos_ver'], modulo: 'docs' },
  correo: { clave: 'barra.correo', ruta: '/correo', icono: 'mail', permisos: ['correo.mi_buzon_usar'], modulo: 'correo' },
  usuarios: { clave: 'barra.usuarios', ruta: '/panel/usuarios', icono: 'shield', permisos: ['ident.usuarios_ver'], modulo: 'ident' },
  auditoria: { clave: 'barra.auditoria', ruta: '/auditoria', icono: 'eye', permisos: ['ident.auditoria_ver'], modulo: 'ident' },
  miReparto: { clave: 'barra.mi_reparto', ruta: '/reparto', icono: 'route', permisos: ['reparto.mis_rutas_ver'], modulo: 'reparto', soloSimulado: true },
  plantilla: { clave: 'barra.plantilla', ruta: '/plantilla', icono: 'badge', permisos: ['rrhh.empleados_ver', 'rrhh.horarios_ver', 'rrhh.ausencias_ver'], modulo: 'rrhh' },
  miFicha: { clave: 'barra.mi_ficha', ruta: '/mi-ficha', icono: 'badge', permisos: ['rrhh.mi_ficha_ver'], modulo: 'rrhh' },
  flota: { clave: 'barra.flota', ruta: '/flota', icono: 'van', permisos: ['flota.vehiculos_ver'], modulo: 'flota' },
  miVehiculo: { clave: 'barra.mi_vehiculo', ruta: '/mi-vehiculo', icono: 'van', permisos: ['flota.mi_vehiculo_ver'], modulo: 'flota' },
  puntos: { clave: 'barra.puntos', ruta: '/puntos', icono: 'pin', permisos: ['puntos.puntos_ver'], modulo: 'puntos' },
  escanear: { clave: 'barra.escanear', ruta: '/reparto/escanear', icono: 'box', permisos: ['reparto.mis_entregas_registrar'], modulo: 'reparto', soloSimulado: true },
} satisfies Record<string, Atajo>;

/**
 * Atajos por pantalla: lo que más se necesita desde cada una (RNF-01). Se busca el prefijo más largo
 * de la ruta actual. [PROPUESTA] Lista inicial para revisar con los departamentos.
 */
export const ATAJOS_POR_PANTALLA: [string, Atajo[]][] = [
  ['/panel/usuarios', [A.auditoria, A.plantilla, A.correo]],
  ['/panel', [A.marketplace, A.pedidos, A.misPedidos, A.ordenes, A.correo, A.seguir]],
  ['/pedidos', [A.nuevoPedido, A.marketplace, A.clientes, A.ordenes, A.seguir]],
  ['/logistica', [A.ordenes, A.pedidos, A.articulos, A.seguir]],
  ['/catalogo', [A.articulos, A.impuestos, A.pedidos, A.proveedores, A.ordenes]],
  ['/clientes', [A.pedidos, A.proveedores, A.solicitudes, A.documentos]],
  ['/proveedores', [A.clientes, A.pedidos, A.solicitudes, A.documentos]],
  ['/solicitudes', [A.clientes, A.proveedores, A.puntos, A.correo]],
  ['/puntos', [A.solicitudes, A.ordenes, A.usuarios]],
  ['/documentos', [A.correo, A.clientes, A.proveedores]],
  ['/correo', [A.documentos, A.solicitudes, A.clientes]],
  ['/auditoria', [A.usuarios, A.plantilla, A.configuracion]],
  ['/configuracion', [A.usuarios, A.auditoria]],
  ['/plantilla', [A.usuarios, A.flota, A.documentos, A.miFicha]],
  ['/mi-ficha', [A.correo, A.miReparto, A.miVehiculo]],
  ['/flota', [A.plantilla, A.ordenes, A.documentos]],
  ['/mi-vehiculo', [A.miReparto, A.miFicha, A.correo]],
  ['/reparto/escanear', [A.miReparto, A.correo]],
  ['/reparto', [A.escanear, A.miVehiculo, A.correo]],
];

/** Atajos de una ruta, sin el de la propia pantalla. */
export function atajosDe(url: string): Atajo[] {
  const ruta = url.split(/[?#]/)[0];
  const par = [...ATAJOS_POR_PANTALLA].sort((a, b) => b[0].length - a[0].length)
    .find(([p]) => ruta === p || ruta.startsWith(p + '/'));
  return (par?.[1] ?? []).filter((a) => a.ruta !== ruta);
}

/**
 * Barra superior común de las pantallas con sesión (la misma idea que la del Marketplace):
 * inicio, atajos de la pantalla según los permisos, «Mi panel», quién eres y «Cerrar sesión».
 * La interfaz solo oculta: los permisos los vuelve a comprobar el servidor (RNF-05).
 */
@Component({
  selector: 'app-barra-superior',
  imports: [RouterLink, Icon, Logo, CampanaAvisos],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <nav class="barra" [attr.aria-label]="t('barra.atajos')">
      <a class="marca" routerLink="/panel" [attr.aria-label]="t('barra.inicio')"><app-logo [size]="28" /><span>amaSón</span></a>
      <span class="atajos">
        @for (a of atajos(); track a.ruta + a.clave) {
          <a class="enlace" [routerLink]="a.ruta" [attr.aria-label]="t(a.clave)" [title]="t(a.clave)"><app-icon [name]="a.icono" [size]="16" /><span>{{ t(a.clave) }}</span></a>
        }
      </span>
      <span class="hueco"></span>
      @if (!enPanel()) {
        <a class="enlace" routerLink="/panel" [attr.aria-label]="t('barra.panel')" [title]="t('barra.panel')"><app-icon name="dashboard" [size]="16" /><span>{{ t('barra.panel') }}</span></a>
      }
      @if (verAvisos()) { <app-campana-avisos /> }
      @if (auth.user(); as u) { <span class="quien" [title]="u.email">{{ u.fullName }}</span> }
      <button type="button" class="enlace" (click)="salir.emit()" [attr.aria-label]="t('barra.salir')" [title]="t('barra.salir')"><app-icon name="logout" [size]="16" /><span>{{ t('barra.salir') }}</span></button>
    </nav>
  `,
  styles: `
    :host { display: block; position: sticky; top: 0; z-index: 3; view-transition-name: barra-superior; }
    .barra { display: flex; align-items: center; gap: 6px; min-height: 52px; padding: calc(6px + env(safe-area-inset-top)) calc(24px + env(safe-area-inset-right)) 6px 24px; background: var(--grad-navy); color: #fff; box-shadow: var(--sh-navy); }
    .marca { display: none; align-items: center; gap: 8px; color: #fff; text-decoration: none; font-weight: 800; font-size: 16px; margin-right: 8px; }
    .atajos { display: flex; flex-wrap: wrap; gap: 4px; min-width: 0; }
    .hueco { flex: 1 1 auto; }
    .enlace { display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 10px; border-radius: 10px; color: var(--on-navy); text-decoration: none;
      font-weight: 600; font-size: 13px; border: 0; background: transparent; cursor: pointer; font-family: inherit; white-space: nowrap; }
    .enlace:hover { color: #fff; background: rgba(255, 255, 255, 0.1); }
    .quien { color: var(--on-navy); font-size: 13px; font-weight: 600; padding: 0 6px; max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    @media (max-width: 1100px) { .atajos .enlace span, .quien { display: none; } }
  `,
})
export class BarraSuperior {
  protected readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  protected readonly t = tb;
  /** Cada pantalla ya sabe cerrar sesión (limpia lo suyo y vuelve a /paquete). */
  readonly salir = output<void>();

  private readonly url = toSignal(
    this.router.events.pipe(filter((e) => e instanceof NavigationEnd), map(() => this.router.url)),
    { initialValue: this.router.url },
  );

  /** La campana de avisos (RF-55, RNF-12) solo si hay permiso y el servidor tiene el módulo notif. */
  protected readonly verAvisos = computed(() => {
    this.auth.user();
    return this.auth.hasPermission('notif.mis_avisos_ver') && this.auth.isModuleActive('notif');
  });

  protected readonly enPanel = computed(() => this.url().split(/[?#]/)[0] === '/panel');

  protected readonly atajos = computed(() => {
    this.auth.user();
    const vistos = new Set<string>();
    // Si dos atajos llevan al mismo sitio (Pedidos y Mis pedidos), se queda el primero que se pueda usar.
    return atajosDe(this.url()).filter((a) =>
      (a.permisos.length === 0 || a.permisos.some((p) => this.auth.hasPermission(p)))
      && (a.modulo === '' || this.auth.isModuleActive(a.modulo))
      && (!a.soloSimulado || this.auth.isModuleSimulated(a.modulo))
      && !vistos.has(a.ruta) && !!vistos.add(a.ruta));
  });
}
