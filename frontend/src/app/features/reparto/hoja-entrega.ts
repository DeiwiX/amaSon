import { ChangeDetectionStrategy, Component, DestroyRef, ElementRef, computed, inject, input, output, signal, viewChild } from '@angular/core';
import { DOC_LABELS, DOC_PLACEHOLDERS, DocType, docError, normalizeDoc } from '../../shared/documento';
import { Icon } from '../../shared/icon';
import { FichaBulto, ReceptorEntrega } from './reparto.models';
import { SignaturePad } from './signature-pad';

/** Lo que devuelve la hoja: una entrega con su prueba, o un intento fallido porque no firma (PI-53). */
export type ResultadoHoja =
  | { tipo: 'entregar'; receptor: ReceptorEntrega; observaciones?: string }
  | { tipo: 'sin_firma'; observaciones: string };

/**
 * Hoja de entrega de un bulto: quién recibe, su documento y su firma (RN-02, PI-48, PI-51, PI-52).
 * Mismos campos y comprobaciones que «Mi reparto» de origin/feature/frontend (commit cdae4bf), que
 * reutiliza documento.ts y signature-pad. En el móvil ocupa toda la pantalla y se ajusta al teclado
 * para que «Confirmar entrega» siga a la vista.
 * [PROVISIONAL, PI-112] DNI y firma están pendientes de validación legal.
 */
@Component({
  selector: 'app-hoja-entrega',
  imports: [Icon, SignaturePad],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './hoja-entrega.html',
  styleUrl: './hoja-entrega.css',
  host: { '[style.height.px]': 'alto()', '[style.top.px]': 'arriba()' },
})
export class HojaEntrega {
  readonly ficha = input.required<FichaBulto>();
  readonly enviando = input(false);
  /** Error que ha devuelto el servidor al confirmar. */
  readonly error = input<string | null>(null);
  readonly confirmar = output<ResultadoHoja>();
  readonly cancelar = output<void>();

  protected readonly tipos = Object.keys(DOC_LABELS) as DocType[];
  protected readonly nombresDoc = DOC_LABELS;
  protected readonly ejemplos = DOC_PLACEHOLDERS;

  protected readonly esDestinatario = signal(true);
  protected readonly nombre = signal('');
  protected readonly autorizacion = signal('');
  protected readonly docTipo = signal<DocType>('dni');
  protected readonly docNumero = signal('');
  protected readonly firma = signal<string | null>(null);
  protected readonly niegaFirmar = signal(false);
  protected readonly observaciones = signal('');
  /** Los errores de cada campo solo se enseñan tras el primer intento de confirmar. */
  protected readonly intentado = signal(false);

  /** Alto y posición de la hoja según el teclado del móvil (visualViewport); null deja el CSS. */
  protected readonly alto = signal<number | null>(null);
  protected readonly arriba = signal<number | null>(null);

  private readonly campoNombre = viewChild<ElementRef<HTMLInputElement>>('campoNombre');

  protected readonly errores = computed(() => {
    const e: Record<string, string> = {};
    if (this.nombre().trim().length < 2) e['nombre'] = 'Escribe el nombre de quien recibe.';
    if (!this.esDestinatario() && !this.autorizacion().trim()) e['autorizacion'] = 'Indica cómo consta la autorización del destinatario (PI-51).';
    if (this.niegaFirmar()) {
      if (!this.observaciones().trim()) e['observaciones'] = 'Explica por qué no firma.';
    } else {
      const doc = docError(this.docTipo(), this.docNumero());
      if (doc) e['documento'] = doc + '.';
      if (!this.firma()) e['firma'] = 'Falta la firma de quien recibe.';
    }
    return e;
  });
  protected readonly valido = computed(() => Object.keys(this.errores()).length === 0);

  constructor() {
    const vv = typeof window !== 'undefined' ? window.visualViewport : null;
    if (vv) {
      // En iOS el teclado encoge la parte visible, no la ventana: la hoja se ajusta a lo visible.
      const ajustar = () => {
        const movil = window.matchMedia?.('(max-width: 720px)').matches;
        this.alto.set(movil ? Math.round(vv.height) : null);
        this.arriba.set(movil ? Math.round(vv.offsetTop) : null);
      };
      ajustar();
      vv.addEventListener('resize', ajustar);
      vv.addEventListener('scroll', ajustar);
      inject(DestroyRef).onDestroy(() => {
        vv.removeEventListener('resize', ajustar);
        vv.removeEventListener('scroll', ajustar);
      });
    }
    setTimeout(() => this.campoNombre()?.nativeElement.focus());
  }

  protected error$(campo: string): string | null {
    return this.intentado() ? (this.errores()[campo] ?? null) : null;
  }

  protected enviar(e: Event): void {
    e.preventDefault();
    this.intentado.set(true);
    if (!this.valido() || this.enviando()) return;
    const observaciones = this.observaciones().trim();
    if (this.niegaFirmar()) return this.confirmar.emit({ tipo: 'sin_firma', observaciones });
    this.confirmar.emit({
      tipo: 'entregar',
      receptor: {
        nombre: this.nombre().trim(),
        es_destinatario: this.esDestinatario(),
        ...(this.esDestinatario() ? {} : { autorizacion: this.autorizacion().trim() }),
        documento_tipo: this.docTipo(),
        documento_numero: normalizeDoc(this.docNumero()),
        documento_metodo: 'manual',
        firma: this.firma()!,
      },
      ...(observaciones ? { observaciones } : {}),
    });
  }
}
