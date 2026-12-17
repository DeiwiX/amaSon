import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { scrollIntoViewOnOpen } from '../../shared/scroll-into-view';
import { DatosAceptacion, Solicitud, SolicitudesApi, TipoColaborador } from './solicitudes.api';
import { ESTADOS, ORIGENES, TIPOS } from './solicitudes.page';

type Modo = 'ver' | 'aceptar' | 'aceptar_alta' | 'rechazar';

function vacio(s: Solicitud | null): DatosAceptacion {
  const tipo: TipoColaborador = s?.tipo === 'proveedor' || s?.tipo === 'punto_recogida' ? s.tipo : 'cliente';
  return {
    tipo, nombre: s?.nombre ?? '', documento_fiscal: '', telefono: s?.telefono ?? '',
    direccion: { linea1: '', linea2: '', codigo_postal: '', localidad: '', provincia: '', pais: 'ES' },
    motivo: '', capacidad_maxima: null, persona_contacto: '',
  };
}

/**
 * Una solicitud de colaboración: el correo recibido, la conversación con el solicitante y las
 * acciones de quien la resuelve (RF-98). Responder le llega también por correo; aceptar lo da de
 * alta como empresa cliente, proveedor o punto de recogida (RN-13, PI-114) y desde ese momento se
 * le puede escribir desde el correo (RF-95); rechazar exige motivo. Lo decide una persona (RN-16).
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-solicitud-ficha',
  imports: [Icon, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './solicitud-ficha.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', './solicitudes.page.css'],
})
export class SolicitudFichaPanel {
  private readonly api = inject(SolicitudesApi);
  private readonly auth = inject(AuthService);

  readonly id = input.required<string>();
  readonly changed = output<string>();
  readonly closed = output<void>();

  protected readonly estados = ESTADOS;
  protected readonly origenes = ORIGENES;
  protected readonly tipos = TIPOS;
  protected readonly canResolve = computed(() => this.auth.hasPermission('terceros.solicitudes_resolver'));
  /** Aceptar como punto de recogida lo hace el módulo de puntos (RN-13), con su propio permiso. */
  protected readonly canPunto = computed(() => this.auth.hasPermission('puntos.puntos_crear') && this.auth.isModuleActive('puntos'));
  protected readonly canMail = computed(() => this.auth.hasPermission('correo.mi_buzon_usar') && this.auth.isModuleActive('correo'));

  protected readonly sol = signal<Solicitud | null>(null);
  protected readonly mode = signal<Modo>('ver');
  protected readonly respuesta = signal('');
  protected readonly motivo = signal('');
  protected readonly form = signal<DatosAceptacion>(vacio(null));
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly ok = signal<string | null>(null);
  protected readonly badField = signal<string | null>(null);

  constructor() {
    scrollIntoViewOnOpen();
    effect(() => {
      const id = this.id();
      untracked(() => this.load(id));
    });
  }

  private load(id: string, ok: string | null = null): void {
    this.error.set(null);
    this.badField.set(null);
    this.ok.set(ok);
    this.mode.set('ver');
    this.api.get(id).subscribe({
      next: (s) => this.sol.set(s),
      error: (e) => this.fail(e),
    });
  }

  protected cuando(iso: string | null | undefined): string {
    if (!iso) return '';
    const d = new Date(iso);
    return isNaN(d.getTime()) ? iso : d.toLocaleString('es-ES', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  }

  protected set<K extends keyof DatosAceptacion>(k: K, v: DatosAceptacion[K]): void {
    this.form.update((f) => ({ ...f, [k]: v }));
  }

  protected setDir(k: keyof DatosAceptacion['direccion'], v: string): void {
    this.form.update((f) => ({ ...f, direccion: { ...f.direccion, [k]: v } }));
  }

  protected abrirAceptar(): void {
    this.form.set(vacio(this.sol()));
    if (this.form().tipo === 'punto_recogida' && !this.canPunto()) this.set('tipo', 'cliente');
    this.error.set(null);
    this.badField.set(null);
    this.ok.set(null);
    this.mode.set('aceptar');
  }

  /** Solicitud de alta como cliente (PI-68): se acepta con sus propios datos, sin formulario. */
  protected abrirAceptarAlta(): void {
    this.motivo.set('');
    this.error.set(null);
    this.badField.set(null);
    this.ok.set(null);
    this.mode.set('aceptar_alta');
  }

  protected aceptarAlta(): void {
    const s = this.sol();
    if (!s || this.busy()) return;
    this.run(this.api.aceptarAlta(s.id, this.motivo()), (r) => {
      const a = r as { codigo: string };
      this.load(s.id, `Alta aceptada: ${s.nombre} ya es cliente con el código ${a.codigo} y puede entrar con ${s.email}. Se le ha avisado por correo.`);
      this.changed.emit(`Solicitud nº ${s.id} aceptada (${a.codigo}).`);
    });
  }

  protected abrirRechazar(): void {
    this.motivo.set('');
    this.error.set(null);
    this.ok.set(null);
    this.mode.set('rechazar');
  }

  protected responder(): void {
    const s = this.sol();
    if (!s || this.busy()) return;
    if (!this.respuesta().trim()) {
      this.error.set('Escribe la respuesta.');
      return;
    }
    this.run(this.api.responder(s.id, this.respuesta()), () => {
      this.respuesta.set('');
      this.load(s.id, `Respuesta enviada a ${s.email}.`);
    });
  }

  protected rechazar(): void {
    const s = this.sol();
    if (!s || this.busy()) return;
    if (!this.motivo().trim()) {
      this.badField.set('motivo');
      this.error.set('Motivo: indica por qué no se acepta.');
      return;
    }
    this.run(this.api.rechazar(s.id, this.motivo()), () => {
      this.load(s.id, `Solicitud rechazada. Se le ha avisado a ${s.email} con el motivo.`);
      this.changed.emit(`Solicitud nº ${s.id} rechazada.`);
    });
  }

  protected aceptar(): void {
    const s = this.sol();
    if (!s || this.busy()) return;
    const f = this.form();
    if (f.tipo === 'punto_recogida' && !(f.capacidad_maxima && f.capacidad_maxima > 0)) {
      this.badField.set('capacidad_maxima');
      this.error.set('Capacidad: indica cuántos paquetes puede guardar a la vez.');
      return;
    }
    this.run(this.api.aceptar(s.id, f), (r) => {
      const a = r as { tipo: string; codigo: string };
      const como = (TIPOS[a.tipo] ?? a.tipo).toLowerCase();
      this.load(s.id, `Aceptada: ${s.nombre} queda de alta como ${como} con el código ${a.codigo}. Ya le puedes escribir a ${s.email}.`);
      this.changed.emit(`Solicitud nº ${s.id} aceptada (${a.codigo}).`);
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
    const msg = campo ? err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '') : '';
    this.error.set(campo ? `${NOMBRES_CAMPO[campo] ?? campo}: ${msg}` : err.detail || err.title);
  }

  protected bad(campo: string): boolean {
    return this.badField() === campo;
  }
}

/** Nombre de cada campo en los mensajes de error del servidor. */
const NOMBRES_CAMPO: Record<string, string> = {
  nombre: 'Razón social', apellidos: 'Apellidos', email: 'Correo', nombre_comercio: 'Nombre del comercio', documento_fiscal: 'Documento fiscal', telefono: 'Teléfono',
  linea1: 'Dirección', linea2: 'Piso, puerta…', codigo_postal: 'Código postal', localidad: 'Localidad', provincia: 'Provincia',
  pais: 'País', motivo: 'Motivo', texto: 'Respuesta', capacidad_maxima: 'Capacidad', persona_contacto: 'Persona de contacto',
};
