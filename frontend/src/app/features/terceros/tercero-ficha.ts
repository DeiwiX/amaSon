import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from '@angular/core';
import { Router } from '@angular/router';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { scrollIntoViewOnOpen } from '../../shared/scroll-into-view';
import { DocsApi } from '../docs/docs.api';
import { DatosTercero, FichaTercero, TercerosApi, TipoTercero, cambiosDeTercero } from './terceros.api';

type Modo = 'ver' | 'editar' | 'baja';

function vacio(kind: TipoTercero): DatosTercero {
  return {
    tipo: kind === 'clientes' ? 'particular' : null, nombre: '', apellidos: '', documento_fiscal: '', email: '', telefono: '',
    direccion: { linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES' },
    es_comercial: true, es_logistico: false, condiciones: '',
  };
}

function datosDe(f: FichaTercero): DatosTercero {
  return {
    tipo: f.tipo, nombre: f.nombre, apellidos: f.apellidos ?? '', documento_fiscal: f.documento_fiscal, email: f.email, telefono: f.telefono,
    direccion: { linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES', ...(f.direccion ?? {}) },
    es_comercial: f.es_comercial, es_logistico: f.es_logistico, condiciones: f.condiciones ?? '',
  };
}

/**
 * Ficha de un cliente o proveedor: la consulta, el alta (`id` = «nuevo»), la modificación y la baja
 * con motivo o la reactivación (RF-03, RF-112, PI-98). Los campos son los de PI-02 y PI-97; las
 * validaciones (letra del DNI/NIE, CIF, teléfono, código postal, duplicados) las hace el servidor y
 * su mensaje se enseña junto al campo que falla.
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 * La foto de perfil (PI-02) y las condiciones de facturación aún no están en el servidor.
 */
@Component({
  selector: 'app-tercero-ficha',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './tercero-ficha.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', './tercero-ficha.css'],
})
export class TerceroFichaPanel {
  private readonly api = inject(TercerosApi);
  private readonly auth = inject(AuthService);
  private readonly docs = inject(DocsApi);
  private readonly router = inject(Router);

  readonly kind = input.required<TipoTercero>();
  /** Id de la ficha, o «nuevo» para el alta. */
  readonly id = input.required<string>();
  readonly changed = output<{ message: string; id?: string }>();
  readonly closed = output<void>();

  protected readonly isNew = computed(() => this.id() === 'nuevo');
  protected readonly isClient = computed(() => this.kind() === 'clientes');
  protected readonly canEdit = computed(() => this.auth.hasPermission(`terceros.${this.kind()}_modificar`));
  /** La zona de documentos del cliente (RF-150) la abre quien usa la gestión documental. */
  protected readonly canDocs = computed(() => this.isClient() && this.auth.hasPermission('docs.documentos_ver'));
  protected readonly canDeactivate = computed(() => this.auth.hasPermission(`terceros.${this.kind()}_dar_baja`));

  protected readonly ficha = signal<FichaTercero | null>(null);
  protected readonly form = signal<DatosTercero>(vacio('clientes'));
  protected readonly mode = signal<Modo>('ver');
  protected readonly motivo = signal('');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  /** Campo que ha rechazado el servidor (`campo` del problema), para marcarlo. */
  protected readonly badField = signal<string | null>(null);

  constructor() {
    scrollIntoViewOnOpen();
    effect(() => {
      const id = this.id();
      const kind = this.kind();
      untracked(() => this.load(kind, id));
    });
  }

  private load(kind: TipoTercero, id: string): void {
    this.error.set(null);
    this.badField.set(null);
    this.motivo.set('');
    if (id === 'nuevo') {
      this.ficha.set(null);
      this.form.set(vacio(kind));
      this.mode.set('editar');
      return;
    }
    this.mode.set('ver');
    this.ficha.set(null);
    this.api.get(kind, id).subscribe({
      next: (f) => this.ficha.set(f),
      error: (e) => this.fail(e),
    });
  }

  protected set<K extends keyof DatosTercero>(k: K, v: DatosTercero[K]): void {
    this.form.update((f) => ({ ...f, [k]: v }));
  }

  protected setDir(k: keyof DatosTercero['direccion'], v: string): void {
    this.form.update((f) => ({ ...f, direccion: { ...f.direccion, [k]: v } }));
  }

  protected edit(): void {
    const f = this.ficha();
    if (!f) return;
    this.form.set(datosDe(f));
    this.error.set(null);
    this.badField.set(null);
    this.mode.set('editar');
  }

  protected cancel(): void {
    if (this.isNew()) this.closed.emit();
    else {
      this.error.set(null);
      this.badField.set(null);
      this.mode.set('ver');
    }
  }

  protected save(): void {
    if (this.busy()) return;
    const kind = this.kind();
    const uno = kind === 'clientes' ? 'Cliente' : 'Proveedor';
    if (this.isNew()) {
      this.run(this.api.create(kind, this.form()), (r) => {
        const c = r as { id: string; codigo: string };
        this.changed.emit({ message: `${uno} dado de alta con el código ${c.codigo}.`, id: c.id });
      });
      return;
    }
    const antes = this.ficha();
    if (!antes) return;
    const cambios = cambiosDeTercero(kind, antes, this.form());
    if (!Object.keys(cambios).length) {
      this.mode.set('ver');
      return;
    }
    this.run(this.api.update(kind, antes.id, cambios), () => {
      this.load(kind, antes.id);
      this.changed.emit({ message: 'Ficha guardada.' });
    });
  }

  /** Abre (y crea si falta) la carpeta del cliente en /documentos, con su parte privada y su parte pública. */
  protected abrirDocumentos(): void {
    const f = this.ficha();
    if (!f) return;
    this.busy.set(true);
    this.docs.zonaDeCliente(f.id).subscribe({
      next: (z) => {
        this.busy.set(false);
        this.router.navigate(['/documentos'], { queryParams: { carpeta: z.carpeta_id } });
      },
      error: (e) => {
        this.busy.set(false);
        this.error.set(toApiError(e).message);
      },
    });
  }

  protected deactivate(): void {
    const f = this.ficha();
    if (!f || this.busy()) return;
    this.run(this.api.deactivate(this.kind(), f.id, this.motivo()), () => {
      this.load(this.kind(), f.id);
      this.changed.emit({ message: `${f.nombre} queda de baja. Su ficha se conserva y se puede reactivar.` });
    });
  }

  protected reactivate(): void {
    const f = this.ficha();
    if (!f || this.busy()) return;
    this.run(this.api.reactivate(this.kind(), f.id), () => {
      this.load(this.kind(), f.id);
      this.changed.emit({ message: `${f.nombre} vuelve a estar de alta.` });
    });
  }

  private run(op: Observable<unknown>, ok: (r: unknown) => void): void {
    this.busy.set(true);
    this.error.set(null);
    this.badField.set(null);
    op.subscribe({
      next: (r) => {
        this.busy.set(false);
        ok(r);
      },
      error: (e) => {
        this.busy.set(false);
        this.fail(e);
      },
    });
  }

  private fail(e: unknown): void {
    const err = toApiError(e);
    const campo = Object.keys(err.fieldErrors)[0] ?? null;
    this.badField.set(campo);
    // El servidor ya nombra el campo («dato no válido en «telefono»: …»): se cambia por su nombre visible.
    const msg = campo ? err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '') : '';
    this.error.set(campo ? `${NOMBRES_CAMPO[campo] ?? campo}: ${msg}` : err.detail || err.title);
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo;
  }
}

/** Nombre de cada campo en los mensajes de error del servidor. */
const NOMBRES_CAMPO: Record<string, string> = {
  nombre: 'Nombre', razon_social: 'Razón social', apellidos: 'Apellidos', documento_fiscal: 'Documento fiscal',
  email: 'Correo', telefono: 'Teléfono', linea1: 'Dirección', linea2: 'Piso, puerta…', codigo_postal: 'Código postal',
  localidad: 'Localidad', provincia: 'Provincia', pais: 'País', es_comercial: 'Uso', condiciones: 'Condiciones', motivo: 'Motivo',
};

