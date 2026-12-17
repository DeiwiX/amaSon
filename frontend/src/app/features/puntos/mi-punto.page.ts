import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { SignaturePad } from '../reparto/signature-pad';
import { Router, RouterLink } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { PaqueteDePunto, PaquetesDeMiPunto, PuntoFicha, PuntosApi } from './puntos.api';
import { ClavePuntos, DIAS, diaDeHoy, direccionEnLinea, errorPuntos, euros, tp, turnosDelDia } from './puntos.textos';

/**
 * Mi punto: lo que ve la cuenta del comercio colaborador (permiso `puntos.mi_punto_gestionar`, P-14).
 * Los datos y el horario los cambia amaSón (decisión D-03 del 17 dic 2026). El comercio sí gestiona
 * sus paquetes (RF-64, GET /envios/mi-punto/paquetes): marca los que llegan (empieza la custodia,
 * PI-45) y entrega cada uno con el nombre, el DNI o NIE y la firma de quien lo recoge (PI-48,
 * [PROVISIONAL · PI-112]). Solo ve número, nombre, estado y bultos (P-14).
 */
@Component({
  selector: 'app-mi-punto-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, SignaturePad],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mi-punto.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/admin-panel.css', '../terceros/tercero-ficha.css', '../panel/users.page.css', '../rrhh/rrhh.css', './puntos.css'],
})
export class MiPuntoPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);
  private readonly api = inject(PuntosApi);

  protected readonly tp = tp;
  protected readonly euros = euros;
  protected readonly DIAS = DIAS;
  protected readonly dias = [1, 2, 3, 4, 5, 6, 7];
  protected readonly hoy = diaDeHoy();
  protected readonly turnosDelDia = turnosDelDia;
  protected readonly direccionEnLinea = direccionEnLinea;

  protected readonly punto = signal<PuntoFicha | null>(null);
  protected readonly sinPunto = signal(false);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);

  protected readonly paquetes = signal<PaquetesDeMiPunto | null>(null);
  protected readonly errorPaquetes = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  protected readonly ocupado = signal(false);
  protected readonly codigoLlegada = signal('');
  protected readonly entregando = signal<PaqueteDePunto | null>(null);
  protected readonly nombre = signal('');
  protected readonly documento = signal('');
  protected readonly firma = signal<string | null>(null);
  protected readonly faltaFirma = signal(false);

  constructor() {
    this.api.miPunto().subscribe({
      next: (p) => {
        this.punto.set(p);
        this.loading.set(false);
        this.cargarPaquetes();
      },
      error: (e) => {
        this.loading.set(false);
        if ((e as { status?: number }).status === 404) this.sinPunto.set(true);
        else this.error.set(errorPuntos(e).texto);
      },
    });
  }

  protected estadoPaquete(estado: PaqueteDePunto['estado']): string {
    return tp(`mi_punto.estado.${estado}` as ClavePuntos);
  }

  /** «20/12/2026 10:00» en la hora local. */
  protected fechaHora(iso: string | null): string {
    if (!iso) return '—';
    const d = new Date(iso);
    const dos = (n: number) => String(n).padStart(2, '0');
    return `${dos(d.getDate())}/${dos(d.getMonth() + 1)}/${d.getFullYear()} ${dos(d.getHours())}:${dos(d.getMinutes())}`;
  }

  private cargarPaquetes(): void {
    this.api.paquetesDeMiPunto().subscribe({
      next: (p) => this.paquetes.set(p),
      error: (e) => this.errorPaquetes.set(errorPuntos(e).texto),
    });
  }

  protected llegada(codigo: string): void {
    if (!codigo.trim() || this.ocupado()) return;
    this.ocupado.set(true);
    this.aviso.set(null);
    this.errorPaquetes.set(null);
    this.api.registrarLlegada(codigo).subscribe({
      next: (q) => {
        this.ocupado.set(false);
        this.codigoLlegada.set('');
        this.aviso.set(tp('mi_punto.llegada_hecha', { codigo: q.codigo, fecha: this.fechaHora(q.vence_en) }));
        this.cargarPaquetes();
      },
      error: (e) => {
        this.ocupado.set(false);
        this.errorPaquetes.set(errorPuntos(e).texto);
      },
    });
  }

  protected abrirEntrega(q: PaqueteDePunto): void {
    this.entregando.set(q);
    this.nombre.set('');
    this.documento.set('');
    this.firma.set(null);
    this.faltaFirma.set(false);
    this.aviso.set(null);
    this.errorPaquetes.set(null);
  }

  protected confirmarEntrega(): void {
    const q = this.entregando();
    const firma = this.firma();
    if (!q || this.ocupado()) return;
    this.faltaFirma.set(!firma);
    if (!this.nombre().trim() || !this.documento().trim() || !firma) {
      this.errorPaquetes.set(tp('mi_punto.entregar_falta'));
      return;
    }
    this.ocupado.set(true);
    this.errorPaquetes.set(null);
    this.api.entregar(q.codigo, { nombre: this.nombre().trim(), documento: this.documento().trim(), firma }).subscribe({
      next: (r) => {
        this.ocupado.set(false);
        this.entregando.set(null);
        this.aviso.set(tp('mi_punto.entrega_hecha', { codigo: r.codigo, nombre: this.nombre().trim() }));
        this.cargarPaquetes();
      },
      error: (e) => {
        this.ocupado.set(false);
        this.errorPaquetes.set(errorPuntos(e).texto);
      },
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
