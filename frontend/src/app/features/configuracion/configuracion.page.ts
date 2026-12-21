import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { mensajeSinCampo, toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { Parametro, ParametrosApi } from './configuracion.api';
import { BLOQUEADOS, ClaveConfiguracion, GRUPOS_CONFIGURACION, NOTAS, TEXTOS_CONFIGURACION } from './configuracion.textos';

/** Grupo de parámetros con el mismo prefijo de clave. */
export interface GrupoParametros {
  prefijo: string;
  titulo: string;
  parametros: Parametro[];
}

/** Prefijo del módulo: lo que va antes del primer punto de la clave. */
export function prefijoDe(clave: string): string {
  const i = clave.indexOf('.');
  return i > 0 ? clave.slice(0, i) : clave;
}

/** Agrupa por prefijo, con los grupos y los parámetros ordenados por título y por clave. */
export function agrupar(lista: readonly Parametro[]): GrupoParametros[] {
  const grupos = new Map<string, Parametro[]>();
  for (const p of [...lista].sort((a, b) => a.clave.localeCompare(b.clave))) {
    const titulo = GRUPOS_CONFIGURACION[prefijoDe(p.clave)] ?? prefijoDe(p.clave);
    grupos.set(titulo, [...(grupos.get(titulo) ?? []), p]);
  }
  return [...grupos.entries()]
    .sort((a, b) => a[0].localeCompare(b[0], 'es'))
    .map(([titulo, parametros]) => ({ prefijo: prefijoDe(parametros[0].clave), titulo, parametros }));
}

/** Copia del mapa sin esa clave. */
function sin(mapa: Record<string, string>, clave: string): Record<string, string> {
  const copia = { ...mapa };
  delete copia[clave];
  return copia;
}

/** Lo que se envía: los decimales siempre con punto, aunque se escriban con coma (RNF-01). */
export function valorParaEnviar(p: Parametro, escrito: string): string {
  const v = escrito.trim();
  return p.tipo === 'decimal' ? v.replace(',', '.') : v;
}

/**
 * Configuración: parámetros del sistema agrupados por módulo, con el valor editable en la propia
 * fila, como en una hoja (RNF-01). Solo para el superadministrador (`ident.parametros_gestionar`,
 * §8.1 regla 7, P-07); el servidor valida el tipo y apunta el cambio en la auditoría (RF-106).
 * No se crean ni se borran parámetros: los siembra cada módulo en sus migraciones.
 */
@Component({
  selector: 'app-configuracion-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './configuracion.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './configuracion.page.css'],
})
export class ConfiguracionPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(ParametrosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveConfiguracion) => TEXTOS_CONFIGURACION[k];
  protected readonly bloqueo = (clave: string) => BLOQUEADOS[clave] ?? null;
  protected readonly nota = (clave: string) => NOTAS[clave] ?? null;

  protected readonly parametros = signal<Parametro[]>([]);
  /** Lo que se ha escrito y aún no se ha guardado, por clave. */
  protected readonly borradores = signal<Record<string, string>>({});
  /** Error del servidor junto a cada fila, por clave. */
  protected readonly errores = signal<Record<string, string>>({});
  protected readonly guardando = signal<string | null>(null);
  protected readonly guardado = signal<string | null>(null);
  protected readonly q = signal('');
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);

  protected readonly grupos = computed(() => {
    const q = this.q().trim().toLowerCase();
    const lista = q
      ? this.parametros().filter((p) => p.clave.toLowerCase().includes(q) || (p.descripcion ?? '').toLowerCase().includes(q))
      : this.parametros();
    return agrupar(lista);
  });

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.listar().subscribe({
      next: (l) => {
        this.parametros.set(l);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  /** Valor que se ve en el control: lo escrito o, si no, el guardado. */
  protected valor(p: Parametro): string {
    return this.borradores()[p.clave] ?? p.valor;
  }

  protected cambiado(p: Parametro): boolean {
    const b = this.borradores()[p.clave];
    return b !== undefined && valorParaEnviar(p, b) !== p.valor;
  }

  protected escribir(p: Parametro, valor: string): void {
    this.borradores.update((b) => ({ ...b, [p.clave]: valor }));
    this.quitarError(p.clave);
    this.guardado.set(null);
  }

  protected deshacer(p: Parametro): void {
    this.borradores.update((b) => sin(b, p.clave));
    this.quitarError(p.clave);
  }

  protected guardar(p: Parametro): void {
    if (!this.cambiado(p) || this.bloqueo(p.clave)) return;
    this.guardando.set(p.clave);
    this.guardado.set(null);
    this.error.set(null);
    this.api.cambiar(p.clave, valorParaEnviar(p, this.valor(p))).subscribe({
      next: (nuevo) => {
        this.parametros.update((l) => l.map((x) => (x.clave === nuevo.clave ? nuevo : x)));
        this.deshacer(p);
        this.guardando.set(null);
        this.guardado.set(p.clave);
      },
      error: (e) => {
        const err = toApiError(e);
        this.guardando.set(null);
        // Un 422 se queda en la fila sin perder lo escrito; lo demás, arriba.
        if (err.isValidation) this.errores.update((m) => ({ ...m, [p.clave]: mensajeSinCampo(err.detail ?? err.title) }));
        else this.error.set(err.title);
      },
    });
  }

  /** Bytes en MB, para leer `contenidos.imagen_max_bytes` de un vistazo. */
  protected megas(p: Parametro): string | null {
    if (!p.clave.endsWith('_bytes')) return null;
    const n = Number(this.valor(p));
    return Number.isFinite(n) ? (n / 1_048_576).toLocaleString('es-ES', { maximumFractionDigits: 2 }) : null;
  }

  protected fecha(iso: string | null | undefined): string {
    return iso ? new Date(iso).toLocaleString('es-ES', { dateStyle: 'short', timeStyle: 'short' }) : this.t('configuracion.sin_cambios');
  }

  private quitarError(clave: string): void {
    this.errores.update((m) => sin(m, clave));
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
