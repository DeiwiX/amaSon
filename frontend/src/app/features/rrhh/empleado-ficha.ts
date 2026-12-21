import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from '@angular/core';
import { Observable } from 'rxjs';
import { AdminUser, IdentApi } from '../../core/auth/app-modules';
import { DEPARTMENT_NAMES } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { scrollIntoViewOnOpen } from '../../shared/scroll-into-view';
import {
  CuentaParaFicha,
  DatosEmpleado,
  DocumentoEmpleado,
  EmpleadoFicha,
  RrhhApi,
  TipoDocumento,
  cambiosDeEmpleado,
  rellenarDesdeCuenta,
} from './rrhh.api';
import { TIPOS_DOCUMENTO, errorRrhh, fecha, guardarFichero, tamano, tr } from './rrhh.textos';

type Modo = 'ver' | 'editar' | 'baja';

function vacio(): DatosEmpleado {
  return {
    nombre: '', apellidos: '', documento_identidad: '', email_corporativo: '', telefono: '',
    direccion: { linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES' },
    departamento: 'ADM', sector: '', puesto: '', es_repartidor: false, permiso_conducir: '', usuario_id: '',
  };
}

function datosDe(f: EmpleadoFicha): DatosEmpleado {
  return {
    nombre: f.nombre, apellidos: f.apellidos, documento_identidad: f.documento_identidad, email_corporativo: f.email_corporativo,
    telefono: f.telefono, direccion: { linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES', ...(f.direccion ?? {}) },
    departamento: f.departamento, sector: f.sector ?? '', puesto: f.puesto ?? '', es_repartidor: f.es_repartidor,
    permiso_conducir: f.permiso_conducir ?? '', usuario_id: f.usuario_id ?? '',
  };
}

/** Cuenta de empleado → datos que se copian a su ficha (el departamento, el de su primer rol). */
export function cuentaParaFicha(u: AdminUser): CuentaParaFicha {
  return { id: u.id, nombre: u.fullName, correo: u.email, departamento: u.roles.find((r) => r.department)?.department ?? null };
}

/**
 * Ficha de un empleado (RF-04, PI-101, PI-03): la consulta, el alta (`id` = «nuevo»), la
 * modificación, la baja con motivo, la reactivación, la eliminación de una ficha de baja y sus
 * contratos y nóminas. Las validaciones (letra del DNI/NIE, permiso de conducir del repartidor,
 * duplicados) las hace el servidor y su mensaje se enseña junto al campo.
 * La cuenta con la que entra se elige en una lista (con `ident.usuarios_ver`) en vez de escribir su
 * número; al elegirla en una ficha nueva se copian su nombre, su correo y su departamento. Si se abre
 * con `cuenta` (desde «Gestión de cuentas» o «Mi ficha»), la ficha nueva sale ya rellena con esa cuenta.
 * [PROVISIONAL · PI-112] Datos de RR. HH. pendientes de validación legal.
 */
@Component({
  selector: 'app-empleado-ficha',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './empleado-ficha.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', './rrhh.css'],
})
export class EmpleadoFichaPanel {
  private readonly api = inject(RrhhApi);
  private readonly auth = inject(AuthService);
  private readonly ident = inject(IdentApi);

  /** Id de la ficha, o «nuevo» para el alta. */
  readonly id = input.required<string>();
  /** En el alta, cuenta de la que se copian los datos. */
  readonly cuenta = input<string | null>(null);
  readonly changed = output<{ message: string; id?: string }>();
  readonly closed = output<void>();

  protected readonly tr = tr;
  protected readonly fecha = fecha;
  protected readonly tamano = tamano;
  protected readonly departamentos = Object.entries(DEPARTMENT_NAMES);
  protected readonly tiposDocumento = Object.entries(TIPOS_DOCUMENTO) as [TipoDocumento, string][];
  protected readonly nombreTipoDocumento = TIPOS_DOCUMENTO;

  protected readonly isNew = computed(() => this.id() === 'nuevo');
  protected readonly canEdit = computed(() => this.auth.hasPermission('rrhh.empleados_modificar'));
  protected readonly canDeactivate = computed(() => this.auth.hasPermission('rrhh.empleados_dar_baja'));
  protected readonly canDelete = computed(() => this.auth.hasPermission('rrhh.empleados_eliminar'));

  /** Cuentas de empleado activas para enlazar; null si no se pueden listar (se escribe el número). */
  protected readonly cuentas = signal<AdminUser[] | null>(null);
  protected readonly ficha = signal<EmpleadoFicha | null>(null);
  protected readonly documentos = signal<DocumentoEmpleado[]>([]);
  protected readonly form = signal<DatosEmpleado>(vacio());
  protected readonly mode = signal<Modo>('ver');
  protected readonly motivo = signal('');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);

  /** Formulario para archivar un documento. */
  protected readonly docTipo = signal<TipoDocumento>('nomina');
  protected readonly docPeriodo = signal('');
  protected readonly docDescripcion = signal('');

  constructor() {
    scrollIntoViewOnOpen();
    effect(() => {
      const id = this.id();
      this.cuenta();
      untracked(() => this.load(id));
    });
    if (this.auth.hasPermission('ident.usuarios_ver')) {
      this.ident.users({ size: 200 }).subscribe({
        next: (p) => {
          this.cuentas.set(p.datos.filter((u) => u.type === 'interno' && u.status !== 'baja').sort((a, b) => a.fullName.localeCompare(b.fullName, 'es')));
          this.prefill();
        },
        error: () => this.cuentas.set(null),
      });
    }
  }

  /** En el alta abierta con una cuenta, copia sus datos en cuanto se conoce la lista de cuentas. */
  private prefill(): void {
    const id = this.cuenta();
    if (!this.isNew() || !id || this.mode() !== 'editar') return;
    const c = this.cuentas()?.find((u) => u.id === id);
    if (c) this.form.update((f) => rellenarDesdeCuenta(f, cuentaParaFicha(c)));
    else this.set('usuario_id', id);
  }

  /** Elegir la cuenta enlazada; en una ficha nueva se copian sus datos en lo que siga vacío. */
  protected elegirCuenta(id: string): void {
    const c = this.cuentas()?.find((u) => u.id === id);
    if (!id || !c) {
      this.set('usuario_id', id);
      return;
    }
    if (this.isNew()) this.form.update((f) => rellenarDesdeCuenta(f, cuentaParaFicha(c)));
    else this.set('usuario_id', id);
  }

  /** La cuenta enlazada no está en la lista (de baja o de otra clase): se enseña por su número. */
  protected cuentaFueraDeLista(id: string): boolean {
    return !!id && !(this.cuentas() ?? []).some((u) => u.id === id);
  }

  /** Nombre de la cuenta enlazada, para la vista de la ficha. */
  protected nombreCuenta(id: string | null | undefined): string | null {
    if (!id) return null;
    const c = this.cuentas()?.find((u) => u.id === id);
    return c ? `${c.fullName} (${c.email})` : null;
  }

  private load(id: string): void {
    this.error.set(null);
    this.badField.set(null);
    this.motivo.set('');
    this.documentos.set([]);
    if (id === 'nuevo') {
      this.ficha.set(null);
      this.form.set(vacio());
      this.mode.set('editar');
      this.prefill();
      return;
    }
    this.mode.set('ver');
    this.ficha.set(null);
    this.api.empleado(id).subscribe({ next: (f) => this.ficha.set(f), error: (e) => this.fail(e) });
    this.loadDocs(id);
  }

  private loadDocs(id: string): void {
    this.api.documentos(id).subscribe({ next: (d) => this.documentos.set(d.datos), error: () => this.documentos.set([]) });
  }

  protected set<K extends keyof DatosEmpleado>(k: K, v: DatosEmpleado[K]): void {
    this.form.update((f) => ({ ...f, [k]: v }));
  }

  protected setDir(k: keyof DatosEmpleado['direccion'], v: string): void {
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
    if (this.isNew()) {
      this.run(this.api.crear(this.form()), (r) => {
        const c = r as { id: string; codigo: string };
        this.changed.emit({ message: `Ficha creada con el código ${c.codigo}.`, id: c.id });
      });
      return;
    }
    const antes = this.ficha();
    if (!antes) return;
    const cambios = cambiosDeEmpleado(antes, this.form());
    if (!Object.keys(cambios).length) {
      this.mode.set('ver');
      return;
    }
    this.run(this.api.modificar(antes.id, cambios), () => {
      this.load(antes.id);
      this.changed.emit({ message: 'Ficha guardada.' });
    });
  }

  protected deactivate(): void {
    const f = this.ficha();
    if (!f || this.busy()) return;
    this.run(this.api.darDeBaja(f.id, this.motivo()), () => {
      this.load(f.id);
      this.changed.emit({ message: `${f.nombre} ${f.apellidos} queda de baja. La ficha se conserva y se puede reactivar.` });
    });
  }

  protected reactivate(): void {
    const f = this.ficha();
    if (!f || this.busy()) return;
    this.run(this.api.reactivar(f.id), () => {
      this.load(f.id);
      this.changed.emit({ message: `${f.nombre} ${f.apellidos} vuelve a estar de alta.` });
    });
  }

  protected remove(): void {
    const f = this.ficha();
    if (!f || this.busy()) return;
    this.run(this.api.eliminar(f.id), () => {
      this.changed.emit({ message: `Ficha ${f.codigo} eliminada.` });
      this.closed.emit();
    });
  }

  protected upload(input: HTMLInputElement): void {
    const f = this.ficha();
    const file = input.files?.[0];
    if (!f || !file || this.busy()) return;
    const datos = {
      tipo: this.docTipo(), nombre: file.name,
      periodo: this.docTipo() === 'nomina' ? this.docPeriodo() : undefined,
      descripcion: this.docDescripcion().trim() || undefined,
    };
    this.run(this.api.archivar(f.id, datos, file), () => {
      input.value = '';
      this.docDescripcion.set('');
      this.loadDocs(f.id);
      this.changed.emit({ message: `${TIPOS_DOCUMENTO[datos.tipo]} archivado en la ficha de ${f.nombre}.` });
    });
  }

  protected download(d: DocumentoEmpleado): void {
    const f = this.ficha();
    if (!f) return;
    this.api.descargar(f.id, d.documento_id).subscribe({ next: (b) => guardarFichero(b, d.nombre), error: (e) => this.fail(e) });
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
    const { campo, texto } = errorRrhh(e);
    this.badField.set(campo);
    this.error.set(texto);
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo;
  }
}
