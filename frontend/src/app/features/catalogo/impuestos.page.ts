import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { mensajeSinCampo, toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { EstadoImpuesto, ImpuestosApi, TipoImpuesto, estadoDe, fechaCorta, hoyIso } from './impuestos.api';
import { ClaveImpuestos, TEXTOS_IMPUESTOS } from './impuestos.textos';

interface FormNuevo {
  codigo: string;
  nombre: string;
  porcentaje: string;
  vigente_desde: string;
  vigente_hasta: string;
}

/**
 * Tipos de impuesto (PI-104, RF-126): consulta para quien ve artículos (`catalogo.articulos_ver`) y
 * alta y cambios para quien tiene `catalogo.impuestos_gestionar`. El porcentaje de un tipo no cambia
 * nunca (los pedidos y las facturas lo copian, RF-18, RN-22): para un IVA nuevo se da de alta otro tipo
 * y se cierra la vigencia del anterior. No hay baja ni borrado: cerrar la vigencia hace ese papel.
 * El servidor vuelve a comprobar permisos y datos (RNF-05) y apunta cada cambio (RF-106).
 */
@Component({
  selector: 'app-impuestos-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './impuestos.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './impuestos.page.css'],
})
export class ImpuestosPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(ImpuestosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveImpuestos) => TEXTOS_IMPUESTOS[k];
  protected readonly fecha = fechaCorta;
  protected readonly pct = (n: number) => `${n.toLocaleString('es-ES', { maximumFractionDigits: 2 })} %`;
  protected readonly estadoTexto = (e: EstadoImpuesto) => TEXTOS_IMPUESTOS[`impuestos.${e}`];
  protected readonly puedeGestionar = this.auth.hasPermission('catalogo.impuestos_gestionar');

  protected readonly tipos = signal<TipoImpuesto[]>([]);
  protected readonly soloVigentes = signal(false);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  protected readonly ok = signal<string | null>(null);

  /** Alta: abierto o no, y lo escrito. */
  protected readonly creando = signal(false);
  protected readonly nuevo = signal<FormNuevo>(this.vacio());
  protected readonly erroresNuevo = signal<Record<string, string>>({});

  /** Modificación en la fila: id del tipo, nombre y fin de vigencia. */
  protected readonly editando = signal<{ id: string; nombre: string; vigente_hasta: string } | null>(null);
  protected readonly errorFila = signal<string | null>(null);
  protected readonly ocupado = signal(false);

  protected readonly filas = computed(() => {
    const hoy = hoyIso();
    // «Cerrar hoy» deja hoy como último día de vigencia (el servidor la cuenta inclusive).
    return this.tipos().map((t) => ({ t, estado: estadoDe(t, hoy), cerrable: t.vigente && (!t.vigente_hasta || t.vigente_hasta > hoy) }));
  });

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    this.api.listar(this.soloVigentes()).subscribe({
      next: (l) => {
        this.tipos.set(l);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected filtrar(solo: boolean): void {
    this.soloVigentes.set(solo);
    this.load();
  }

  // ---- Alta ----

  protected abrirNuevo(): void {
    this.nuevo.set(this.vacio());
    this.erroresNuevo.set({});
    this.ok.set(null);
    this.creando.set(true);
  }

  protected campo(k: keyof FormNuevo, v: string): void {
    this.nuevo.update((f) => ({ ...f, [k]: v }));
  }

  protected crear(): void {
    const f = this.nuevo();
    const porcentaje = Number(f.porcentaje.trim().replace(',', '.'));
    this.ocupado.set(true);
    this.erroresNuevo.set({});
    this.api
      .crear({
        codigo: f.codigo.trim().toUpperCase(),
        nombre: f.nombre.trim(),
        porcentaje: f.porcentaje.trim() === '' ? Number.NaN : porcentaje,
        vigente_desde: f.vigente_desde,
        vigente_hasta: f.vigente_hasta || null,
      })
      .subscribe({
        next: () => {
          this.ocupado.set(false);
          this.creando.set(false);
          this.ok.set(this.t('impuestos.creado'));
          this.load();
        },
        error: (e) => {
          this.ocupado.set(false);
          const err = toApiError(e);
          if (err.status === 409) this.erroresNuevo.set({ codigo: this.t('impuestos.duplicado') });
          else if (err.isValidation) {
            const campos = Object.fromEntries(Object.entries(err.fieldErrors).map(([k, v]) => [k, mensajeSinCampo(v[0])]));
            this.erroresNuevo.set(Object.keys(campos).length ? campos : { _: err.detail ?? err.title });
          } else this.error.set(err.title);
        },
      });
  }

  // ---- Modificación ----

  protected editar(t: TipoImpuesto): void {
    this.errorFila.set(null);
    this.ok.set(null);
    this.editando.set({ id: t.id, nombre: t.nombre, vigente_hasta: t.vigente_hasta ?? '' });
  }

  protected campoEdicion(k: 'nombre' | 'vigente_hasta', v: string): void {
    this.editando.update((e) => (e ? { ...e, [k]: v } : e));
  }

  /** Solo se envía lo que cambia; el código y el porcentaje no se envían nunca. */
  protected guardarEdicion(t: TipoImpuesto): void {
    const e = this.editando();
    if (!e) return;
    const cambios: { nombre?: string; vigente_hasta?: string | null } = {};
    if (e.nombre.trim() !== t.nombre) cambios.nombre = e.nombre.trim();
    if ((e.vigente_hasta || null) !== (t.vigente_hasta ?? null)) cambios.vigente_hasta = e.vigente_hasta || null;
    if (!Object.keys(cambios).length) {
      this.editando.set(null);
      return;
    }
    this.enviarCambios(t, cambios);
  }

  /** Hoy pasa a ser su último día: desde mañana no se puede poner en artículos nuevos. */
  protected cerrarHoy(t: TipoImpuesto): void {
    this.enviarCambios(t, { vigente_hasta: hoyIso() });
  }

  private enviarCambios(t: TipoImpuesto, cambios: { nombre?: string; vigente_hasta?: string | null }): void {
    this.ocupado.set(true);
    this.errorFila.set(null);
    this.api.modificar(t.id, cambios).subscribe({
      next: () => {
        this.ocupado.set(false);
        this.editando.set(null);
        this.ok.set(`${t.codigo}: ${this.t('impuestos.guardado')}`);
        this.load();
      },
      error: (e) => {
        this.ocupado.set(false);
        const err = toApiError(e);
        if (err.isValidation) this.errorFila.set(mensajeSinCampo(err.detail ?? err.title));
        else this.error.set(err.title);
      },
    });
  }

  private vacio(): FormNuevo {
    return { codigo: '', nombre: '', porcentaje: '', vigente_desde: hoyIso(), vigente_hasta: '' };
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
