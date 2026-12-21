import { ChangeDetectionStrategy, Component, DestroyRef, computed, effect, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { DOC_LABELS, RELATION_LABELS, normalizeDoc } from '../../shared/documento';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import {
  DeliveryResult,
  DeliveryRoute,
  DeliveryStop,
  DocType,
  RESULT_LABELS,
  RepartoApi,
  docError,
} from './reparto.api';
import { SignaturePad } from './signature-pad';
import { prepararFoto } from './foto-justificante';

const REFRESCO_MS = 20_000;

/** Campos del servidor real (POST /reparto/paradas/{id}/intentos) → campos del formulario. */
const CAMPOS: Record<string, string> = {
  nombre: 'receiverName',
  receptor_nombre: 'receiverName',
  documento_tipo: 'docNumber',
  documento_numero: 'docNumber',
  firma: 'signature',
  autorizacion: 'authNote',
  observaciones: 'notes',
};

function campos(errores: Record<string, string[]>): Record<string, string[]> {
  return Object.fromEntries(Object.entries(errores).map(([k, v]) => [CAMPOS[k] ?? k, v]));
}
/** Con el formulario abierto y sin autorización, cada cuánto se mira si el destinatario ya ha autorizado a alguien. */
const AUTORIZACION_MS = 6_000;

/**
 * «Mi reparto»: vista propia del repartidor, junto al resto del ERP. Muestra su ruta del día
 * y, al llegar a cada parada, el formulario de entrega con el documento y la firma del cliente
 * (intento_entrega + prueba_entrega, PI-52). [PROPUESTA · VALIDAR] con el Product Owner.
 */
@Component({
  selector: 'app-reparto-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, SignaturePad],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './reparto.page.html',
  styleUrl: './reparto.page.css',
})
export class RepartoPage {
  protected readonly auth = inject(AuthService);
  /** Ver la ruta pide reparto.mis_rutas_ver; empezarla, terminarla y registrar paradas,
   * reparto.mis_entregas_registrar (QA-40, RF-49, §8.1 P-15). La interfaz solo oculta (RNF-05). */
  protected readonly puedeRegistrar = this.auth.hasPermission('reparto.mis_entregas_registrar');
  protected readonly viewport = inject(Viewport);
  private readonly api = inject(RepartoApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly labels = RESULT_LABELS;
  protected readonly relationLabels = RELATION_LABELS;
  protected readonly docLabels = DOC_LABELS;
  protected readonly results = Object.keys(RESULT_LABELS) as DeliveryResult[];
  protected readonly today = new Date().toLocaleDateString('es-ES', { weekday: 'long', day: 'numeric', month: 'long' });

  /** Servidor real: solo resultado y observaciones; DNI y firma esperan a PI-112. */
  protected readonly real = this.api.real;
  protected readonly route = signal<DeliveryRoute | null | undefined>(undefined);
  protected readonly changing = signal(false);
  protected readonly loadError = signal<string | null>(null);
  protected readonly toast = signal<string | null>(null);

  protected readonly stops = computed(() => this.route()?.stops ?? []);
  protected readonly done = computed(() => this.stops().filter((s) => s.status !== 'pendiente').length);
  protected readonly delivered = computed(() => this.stops().filter((s) => s.status === 'completada').length);
  protected readonly progress = computed(() => (this.stops().length ? Math.round((this.done() / this.stops().length) * 100) : 0));
  protected readonly next = computed(() => this.stops().find((s) => s.status === 'pendiente') ?? null);

  // ---------------------------------------------------------------- formulario de entrega
  protected readonly open = signal<DeliveryStop | null>(null);
  protected readonly result = signal<DeliveryResult>('entregado');
  protected readonly receiverName = signal('');
  protected readonly isRecipient = signal(true);
  protected readonly docType = signal<DocType>('dni');
  protected readonly docNumber = signal('');
  protected readonly signature = signal<string | null>(null);
  protected readonly refused = signal(false);
  protected readonly notes = signal('');
  /** Servidor real: cómo consta la autorización si recibe otra persona [PROVISIONAL · PI-51]. */
  protected readonly authNote = signal('');
  protected readonly tried = signal(false);
  protected readonly sending = signal(false);
  protected readonly serverErrors = signal<Record<string, string[]>>({});
  protected readonly formError = signal<string | null>(null);
  protected readonly notifying = signal(false);
  /** Foto del justificante de la entrega fallida, ya reducida (RF-136). Solo con el servidor real. */
  protected readonly photo = signal<string | null>(null);
  protected readonly photoError = signal<string | null>(null);
  protected readonly preparingPhoto = signal(false);
  /** Hay que esperar a que el destinatario autorice a alguien: se consulta cada pocos segundos. */
  protected readonly waitingAuthorization = computed(
    () => !this.real && !!this.open() && this.delivering() && !this.isRecipient() && !this.open()!.authorized);

  protected readonly delivering = computed(() => this.result() === 'entregado');
  protected readonly errors = computed(() => {
    const e: Record<string, string> = {};
    if (this.delivering()) {
      if (this.receiverName().trim().length < 2) e['receiverName'] = 'Escribe el nombre de quien recibe';
      const d = docError(this.docType(), this.docNumber());
      if (d) e['docNumber'] = d;
      // Otra persona: solo con autorización del destinatario y enseñando ESE documento (PI-51).
      if (!this.isRecipient() && this.real) {
        if (!this.authNote().trim()) e['authNote'] = 'Indica cómo consta la autorización del destinatario';
      } else if (!this.isRecipient()) {
        const a = this.open()?.authorized;
        if (!a) e['receiverIsRecipient'] = 'Falta la autorización del destinatario';
        else if (!d && (a.docType !== this.docType() || !normalizeDoc(this.docNumber()).endsWith(a.docMasked.slice(-3)))) {
          e['docNumber'] = 'No coincide con el documento que autorizó el destinatario';
        }
      }
      if (this.refused()) {
        if (!this.notes().trim()) e['notes'] = 'Explica por qué no firma';
      } else if (!this.signature()) e['signature'] = 'Falta la firma del cliente';
    } else if (this.result() === 'otro' && !this.notes().trim()) {
      e['notes'] = 'Explica qué ha pasado';
    }
    for (const [k, v] of Object.entries(this.serverErrors())) e[k] ??= v[0];
    return e;
  });
  protected readonly valid = computed(() => Object.keys(this.errors()).length === 0);

  constructor() {
    this.load();
    const timer = setInterval(() => !this.open() && this.load(true), REFRESCO_MS);
    inject(DestroyRef).onDestroy(() => clearInterval(timer));
    // Mientras se espera la autorización del destinatario, se consulta cada pocos segundos.
    effect((onCleanup) => {
      if (!this.waitingAuthorization()) return;
      const id = this.open()!.id;
      const t = setInterval(() => this.api.authorization(id).subscribe({ next: (r) => this.applyAuthorization(id, r), error: () => {} }),
        AUTORIZACION_MS);
      onCleanup(() => clearInterval(t));
    });
  }

  protected load(quiet = false): void {
    this.api.route().subscribe({
      next: (r) => { this.route.set(r.route); this.loadError.set(null); },
      error: (e) => { if (!quiet) { const err = toApiError(e); this.loadError.set(err.detail ? `${err.title}: ${err.detail}` : err.title); } },
    });
  }

  /** Empezar o terminar la ruta (servidor real): sin ruta en curso el servidor no admite intentos. */
  protected changeRoute(action: 'iniciar' | 'cerrar'): void {
    const r = this.route();
    if (!r || this.changing()) return;
    this.changing.set(true);
    this.api.changeRoute(r.id, action).subscribe({
      next: (nueva) => {
        this.changing.set(false);
        this.route.set(nueva);
        this.flash(action === 'iniciar' ? 'Ruta iniciada' : 'Ruta terminada');
      },
      error: (e) => {
        this.changing.set(false);
        this.loadError.set(toApiError(e).title);
      },
    });
  }

  protected startDelivery(stop: DeliveryStop): void {
    this.open.set(stop);
    this.result.set('entregado');
    this.receiverName.set(stop.recipient.name ?? '');
    this.isRecipient.set(true);
    this.docType.set('dni');
    this.docNumber.set('');
    this.signature.set(null);
    this.refused.set(false);
    this.notes.set('');
    this.authNote.set('');
    this.photo.set(null);
    this.photoError.set(null);
    this.tried.set(false);
    this.serverErrors.set({});
    this.formError.set(null);
  }

  protected close(): void {
    if (!this.sending()) this.open.set(null);
  }

  /** Foto hecha con la cámara del móvil o elegida del equipo. */
  protected async pickPhoto(input: HTMLInputElement): Promise<void> {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    this.photoError.set(null);
    this.preparingPhoto.set(true);
    try {
      this.photo.set(await prepararFoto(file));
    } catch (e) {
      this.photo.set(null);
      this.photoError.set(e instanceof Error ? e.message : 'No se ha podido leer la foto.');
    } finally {
      this.preparingPhoto.set(false);
    }
  }

  protected setResult(r: DeliveryResult): void {
    // El recuadro de firma se vuelve a crear vacío al volver a «Entregado».
    if (r !== 'entregado') this.signature.set(null);
    this.result.set(r);
    this.serverErrors.set({});
  }

  protected setRecipient(value: boolean): void {
    this.isRecipient.set(value);
    const stop = this.open();
    const name = stop?.recipient.name ?? '';
    if (value) this.receiverName.set(name);
    else if (stop?.authorized) this.useAuthorized(stop);
    else if (this.receiverName() === name) this.receiverName.set('');
    this.serverErrors.set({});
  }

  /** «No abre nadie»: avisa al destinatario para que autorice a otra persona desde su seguimiento. */
  protected notifyRecipient(): void {
    const stop = this.open();
    if (!stop || this.notifying()) return;
    this.notifying.set(true);
    this.api.notifyAbsence(stop.id).subscribe({
      next: (r) => {
        this.notifying.set(false);
        if (r.at) this.open.set({ ...this.open()!, absenceNoticeAt: r.at });
        this.flash(r.sent ? 'Aviso enviado al destinatario' : 'Ya se le avisó hace un momento');
      },
      error: (e) => {
        this.notifying.set(false);
        this.formError.set(toApiError(e).title);
      },
    });
  }

  private applyAuthorization(stopId: string, r: { authorized: DeliveryStop['authorized']; absenceNoticeAt: string | null }): void {
    const stop = this.open();
    if (!stop || stop.id !== stopId) return;
    const updated = { ...stop, authorized: r.authorized, absenceNoticeAt: r.absenceNoticeAt };
    this.open.set(updated);
    if (r.authorized) {
      this.useAuthorized(updated);
      this.flash(`El destinatario ha autorizado a ${r.authorized.name}`);
    }
  }

  private useAuthorized(stop: DeliveryStop): void {
    if (!stop.authorized) return;
    this.receiverName.set(stop.authorized.name);
    this.docType.set(stop.authorized.docType);
  }

  /** Limpia el error que devolvió el servidor para un campo en cuanto se corrige. */
  protected edit(field: string, apply: () => void): void {
    apply();
    if (this.serverErrors()[field]) {
      const { [field]: _, ...rest } = this.serverErrors();
      this.serverErrors.set(rest);
    }
  }

  protected submit(): void {
    this.tried.set(true);
    const stop = this.open();
    if (!stop || !this.valid() || this.sending()) return;
    this.sending.set(true);
    this.formError.set(null);
    const delivering = this.delivering();
    this.api
      .confirm(stop.id, {
        result: this.result(),
        notes: this.notes().trim() || undefined,
        photo: stop.type === 'entrega' && (!delivering || this.refused()) && this.photo() ? this.photo()! : undefined,
        ...(delivering
          ? {
              receiverName: this.receiverName().trim(),
              receiverIsRecipient: this.isRecipient(),
              authorization: this.isRecipient() ? undefined : this.authNote().trim(),
              docType: this.docType(),
              docNumber: this.docNumber(),
              refusedToSign: this.refused(),
              signature: this.refused() ? undefined : this.signature()!,
            }
          : {}),
      })
      .subscribe({
        next: (r) => {
          this.sending.set(false);
          this.open.set(null);
          if (this.real && delivering && this.refused()) this.flash(`Parada ${stop.order}: sin firma no se entrega`);
          else this.flash(delivering ? `Parada ${stop.order} entregada${this.isRecipient() ? '' : ' a la persona autorizada'}`
            : `Parada ${stop.order}: ${RESULT_LABELS[this.result()].toLowerCase()}${r.notified ? '. Hemos avisado al destinatario' : ''}${this.photo() ? '. Foto guardada y Flota avisada' : ''}`);
          this.load(true);
        },
        error: (e) => {
          const err = toApiError(e);
          this.sending.set(false);
          this.serverErrors.set(this.real ? campos(err.fieldErrors) : err.fieldErrors);
          this.formError.set(err.title);
          if (err.status === 409) this.load(true);
        },
      });
  }

  protected show(field: string): string | null {
    return this.tried() || this.serverErrors()[field] ? (this.errors()[field] ?? null) : null;
  }

  /** «Juan Vecino Pérez» → «Juan V.» para las etiquetas cortas de la lista. */
  protected short(name: string): string {
    const [first, second] = name.split(' ');
    return second ? `${first} ${second[0]}.` : first;
  }

  protected time(isoDate: string | null): string {
    return isoDate ? new Date(isoDate).toLocaleTimeString('es-ES', { hour: '2-digit', minute: '2-digit' }) : '—';
  }

  protected mapUrl(s: DeliveryStop): string | null {
    const { lat, lng } = s.address;
    return lat == null || lng == null ? null : `https://www.openstreetmap.org/?mlat=${lat}&mlon=${lng}#map=18/${lat}/${lng}`;
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }

  private flash(text: string): void {
    this.toast.set(text);
    setTimeout(() => this.toast() === text && this.toast.set(null), 3500);
  }
}
