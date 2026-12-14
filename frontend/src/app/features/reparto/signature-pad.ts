import { ChangeDetectionStrategy, Component, ElementRef, afterNextRender, input, output, signal, viewChild } from '@angular/core';

/**
 * Recuadro de firma con dedo, lápiz o ratón (Pointer Events). Emite la firma como PNG
 * en base64 (data URL) cada vez que se levanta el trazo, o null al borrarla.
 */
@Component({
  selector: 'app-signature-pad',
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './signature-pad.html',
  styleUrl: './signature-pad.css',
})
export class SignaturePad {
  readonly disabled = input(false);
  readonly invalid = input(false);
  readonly signed = output<string | null>();

  private readonly canvas = viewChild.required<ElementRef<HTMLCanvasElement>>('canvas');
  protected readonly empty = signal(true);
  private ctx: CanvasRenderingContext2D | null = null;
  private drawing = false;
  private last: { x: number; y: number; k: number } | null = null;

  constructor() {
    afterNextRender(() => this.setup());
  }

  clear(): void {
    const c = this.canvas().nativeElement;
    this.ctx?.clearRect(0, 0, c.width, c.height);
    this.empty.set(true);
    this.signed.emit(null);
  }

  private setup(): void {
    const c = this.canvas().nativeElement;
    // Resolución real de la pantalla para que el trazo no salga pixelado.
    const ratio = window.devicePixelRatio || 1;
    const box = c.getBoundingClientRect();
    c.width = Math.round(box.width * ratio);
    c.height = Math.round(box.height * ratio);
    this.ctx = c.getContext('2d');
    if (!this.ctx) return;
    this.ctx.lineCap = 'round';
    this.ctx.lineJoin = 'round';
    this.ctx.strokeStyle = '#10294d';
  }

  /**
   * Punto en píxeles internos del lienzo. Se recalcula la escala en cada trazo porque el recuadro
   * puede haberse medido mientras el diálogo se animaba (escalado) o cambiar de tamaño después.
   */
  private point(e: PointerEvent) {
    const c = this.canvas().nativeElement;
    const r = c.getBoundingClientRect();
    const k = c.width / r.width;
    if (this.ctx) this.ctx.lineWidth = 2.4 * k;
    return { x: (e.clientX - r.left) * k, y: (e.clientY - r.top) * (c.height / r.height), k };
  }

  protected down(e: PointerEvent): void {
    if (this.disabled()) return;
    // Con el recuadro aún vacío se vuelve a medir: así la resolución es la del tamaño final.
    if (this.empty()) this.setup();
    if (!this.ctx) return;
    e.preventDefault();
    this.canvas().nativeElement.setPointerCapture(e.pointerId);
    this.drawing = true;
    this.last = this.point(e);
    // Un toque sin arrastrar también deja marca (un punto).
    this.ctx.beginPath();
    this.ctx.arc(this.last.x, this.last.y, 1.2 * this.last.k, 0, Math.PI * 2);
    this.ctx.fillStyle = '#10294d';
    this.ctx.fill();
  }

  protected move(e: PointerEvent): void {
    if (!this.drawing || !this.ctx || !this.last) return;
    e.preventDefault();
    const p = this.point(e);
    this.ctx.beginPath();
    this.ctx.moveTo(this.last.x, this.last.y);
    this.ctx.lineTo(p.x, p.y);
    this.ctx.stroke();
    this.last = p;
    this.empty.set(false);
  }

  protected up(): void {
    if (!this.drawing) return;
    this.drawing = false;
    this.last = null;
    if (!this.empty()) this.signed.emit(this.canvas().nativeElement.toDataURL('image/png'));
  }
}
