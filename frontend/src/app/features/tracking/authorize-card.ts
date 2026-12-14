import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from '@angular/core';
import { toApiError } from '../../core/api/api-error';
import { DOC_LABELS, DOC_PLACEHOLDERS, DocType, RELATION_LABELS, Relation, docError, normalizeDoc } from '../../shared/documento';
import { Icon } from '../../shared/icon';
import { DeliveryAuthorization, TrackingApi } from './tracking.api';

/**
 * «¿No vas a estar en casa?»: el destinatario autoriza a otra persona (p. ej. su vecino) a recibir
 * el paquete, con su documento, usando el código de verificación del aviso (PI-49, PI-51).
 * [PROPUESTA · VALIDAR con el Product Owner]
 */
@Component({
  selector: 'app-authorize-card',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './authorize-card.html',
  styleUrl: './authorize-card.css',
})
export class AuthorizeCard {
  readonly code = input.required<string>();
  readonly authorization = input.required<DeliveryAuthorization>();
  /** true cuando el repartidor acaba de avisar de que está en la puerta. */
  readonly urgent = input(false);
  readonly changed = output<DeliveryAuthorization>();

  private readonly api = inject(TrackingApi);

  protected readonly relations = Object.entries(RELATION_LABELS) as [Relation, string][];
  protected readonly docs = Object.entries(DOC_LABELS) as [DocType, string][];
  protected readonly relationLabels = RELATION_LABELS;
  protected readonly docLabels = DOC_LABELS;
  protected readonly placeholders = DOC_PLACEHOLDERS;

  protected readonly mode = signal<'idle' | 'form' | 'revoke'>('idle');
  protected readonly verificationCode = signal('');
  protected readonly name = signal('');
  protected readonly relation = signal<Relation>('vecino');
  protected readonly docType = signal<DocType>('dni');
  protected readonly docNumber = signal('');
  protected readonly notes = signal('');
  protected readonly consent = signal(false);
  protected readonly tried = signal(false);
  protected readonly sending = signal(false);
  protected readonly serverErrors = signal<Record<string, string[]>>({});
  protected readonly formError = signal<string | null>(null);
  protected readonly done = signal<string | null>(null);

  protected readonly errors = computed(() => {
    const e: Record<string, string> = {};
    if (!this.verificationCode().trim()) e['verificationCode'] = 'Escribe el código del aviso';
    if (this.mode() === 'form') {
      const n = this.name().trim();
      if (n.length < 5 || !n.includes(' ')) e['name'] = 'Escribe su nombre y al menos un apellido';
      const d = docError(this.docType(), this.docNumber());
      if (d) e['docNumber'] = d;
      if (!this.consent()) e['consent'] = 'Confirma que esta persona está de acuerdo';
    }
    for (const [k, v] of Object.entries(this.serverErrors())) e[k] ??= v[0];
    return e;
  });
  protected readonly valid = computed(() => Object.keys(this.errors()).length === 0);

  protected open(mode: 'form' | 'revoke'): void {
    this.mode.set(mode);
    this.tried.set(false);
    this.serverErrors.set({});
    this.formError.set(null);
    this.done.set(null);
    if (mode === 'form') {
      this.name.set('');
      this.relation.set('vecino');
      this.docType.set('dni');
      this.docNumber.set('');
      this.notes.set('');
      this.consent.set(false);
    }
  }

  protected cancel(): void {
    if (!this.sending()) this.mode.set('idle');
  }

  protected edit(field: string, apply: () => void): void {
    apply();
    if (this.serverErrors()[field]) {
      const { [field]: _, ...rest } = this.serverErrors();
      this.serverErrors.set(rest);
    }
  }

  protected show(field: string): string | null {
    return this.tried() || this.serverErrors()[field] ? (this.errors()[field] ?? null) : null;
  }

  protected submit(): void {
    this.tried.set(true);
    if (!this.valid() || this.sending()) return;
    this.sending.set(true);
    this.formError.set(null);
    const revoking = this.mode() === 'revoke';
    const call = revoking
      ? this.api.revoke(this.code(), this.verificationCode().trim())
      : this.api.authorize(this.code(), {
          verificationCode: this.verificationCode().trim(),
          name: this.name().trim(),
          relation: this.relation(),
          docType: this.docType(),
          docNumber: normalizeDoc(this.docNumber()),
          notes: this.notes().trim() || undefined,
          consent: this.consent(),
        });
    call.subscribe({
      next: (a) => {
        this.sending.set(false);
        this.mode.set('idle');
        this.done.set(revoking ? 'Has anulado la autorización.' : 'Listo. El repartidor ya puede entregárselo a esta persona.');
        this.changed.emit(a);
      },
      error: (e) => {
        const err = toApiError(e);
        this.sending.set(false);
        this.serverErrors.set(err.fieldErrors);
        this.formError.set(err.isValidation ? null : err.title);
      },
    });
  }
}
