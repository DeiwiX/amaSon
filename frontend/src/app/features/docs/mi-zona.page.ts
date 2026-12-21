import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { Observable } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { ArchivoDeZona, CarpetaDeZona, DocsApi, FacturaDeZona, MiZona, formatTamano, tipoCorto } from './docs.api';
import { DocVisor, DocsVisor } from './visor/docs-visor';

/**
 * «Mis documentos» (RF-150, RN-28): la parte pública de la zona de documentos del cliente. Sube
 * archivos (a la parte pública o a una de sus subcarpetas), ve solo lo que ha subido él y lo cambia
 * o lo borra durante los 30 minutos siguientes a la subida; después tiene que pedírselo a un
 * responsable de amaSón. La parte privada y lo que deje amaSón no se ven aquí. El servidor vuelve
 * a comprobarlo todo (RNF-05). Lo subido se ve dentro de la aplicación con el mismo visor que
 * «Documentos» (PI-92), solo para leer: para cambiarlo está «Sustituir» mientras dure el plazo.
 *
 * Desde su primera compra tiene también la carpeta «Facturas», donde la aplicación guarda la factura
 * de cada pedido (petición del Product Owner del 21 dic 2026). Las ve y las descarga, pero no las
 * cambia ni las borra.
 *
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-mi-zona-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, DocsVisor],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mi-zona.page.html',
  styleUrl: './mi-zona.page.css',
})
export class MiZonaPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(DocsApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly tamano = formatTamano;
  protected readonly tipo = tipoCorto;

  protected readonly zona = signal<MiZona | null>(null);
  protected readonly loading = signal(true);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  /** Hora de referencia para el plazo; se refresca cada 20 segundos. */
  protected readonly ahora = signal(Date.now());

  // Subida
  protected readonly fichero = signal<File | null>(null);
  protected readonly nombre = signal('');
  protected readonly carpetaId = signal('');

  // Cambios sobre un archivo
  protected readonly renombrando = signal<string | null>(null);
  protected readonly nombreEdit = signal('');
  protected readonly borrando = signal<ArchivoDeZona | null>(null);
  /** Archivo o factura abierto en el visor. */
  protected readonly viendo = signal<(DocVisor & { nombre: string }) | null>(null);
  /** El visor lee el fichero de la zona del cliente, no de la gestión documental. */
  protected readonly leerDeMiZona = (id: string): Observable<Blob> => this.api.descargarDeMiZona(id);

  /** Carpetas de la parte pública con su ruta («Pública / Facturas»), para elegir dónde subir. */
  protected readonly carpetas = computed(() => {
    const z = this.zona();
    if (!z) return [] as { id: string; ruta: string }[];
    const porId = new Map(z.carpetas.map((c) => [c.id, c]));
    const ruta = (c: CarpetaDeZona): string => {
      const padre = c.carpeta_padre_id ? porId.get(c.carpeta_padre_id) : undefined;
      return padre ? `${ruta(padre)} / ${c.nombre}` : c.nombre;
    };
    return z.carpetas.map((c) => ({ id: c.id, ruta: ruta(c) })).sort((a, b) => a.ruta.localeCompare(b.ruta, 'es'));
  });

  constructor() {
    const t = setInterval(() => this.ahora.set(Date.now()), 20_000);
    inject(DestroyRef).onDestroy(() => clearInterval(t));
    this.cargar();
  }

  protected rutaDe(carpetaId: string): string {
    return this.carpetas().find((c) => c.id === carpetaId)?.ruta ?? '';
  }

  /** Minutos que le quedan para cambiarlo o borrarlo; 0 si ya pasó el plazo (RN-28). */
  protected minutosRestantes(a: ArchivoDeZona): number {
    const ms = new Date(a.cambiable_hasta).getTime() - this.ahora();
    return ms > 0 ? Math.ceil(ms / 60_000) : 0;
  }

  protected cargar(): void {
    this.loading.set(true);
    this.api.miZona().subscribe({
      next: (z) => {
        this.zona.set(z);
        if (!this.carpetaId()) this.carpetaId.set(z.publica_id);
        this.ahora.set(Date.now());
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(this.mensaje(e));
        this.loading.set(false);
      },
    });
  }

  protected elegirFichero(ev: Event): void {
    const f = (ev.target as HTMLInputElement).files?.[0] ?? null;
    this.fichero.set(f);
    if (f) this.nombre.set(f.name);
  }

  protected subir(): void {
    const f = this.fichero();
    if (!f || !this.nombre().trim()) return;
    this.trabajar(this.api.subirAMiZona(f, this.nombre().trim(), this.carpetaId() || null), 'Archivo subido. Tienes 30 minutos para cambiarlo o borrarlo.', () => {
      this.fichero.set(null);
      this.nombre.set('');
    });
  }

  protected descargar(a: { id: string; nombre: string }): void {
    this.api.descargarDeMiZona(a.id).subscribe({
      next: (blob) => {
        const url = URL.createObjectURL(blob);
        const enlace = document.createElement('a');
        enlace.href = url;
        enlace.download = a.nombre;
        enlace.click();
        URL.revokeObjectURL(url);
      },
      error: (e) => this.error.set(this.mensaje(e)),
    });
  }

  protected ver(a: ArchivoDeZona): void {
    this.viendo.set(a);
  }

  /** Las facturas tienen una sola versión: no se cambian. */
  protected verFactura(f: FacturaDeZona): void {
    this.viendo.set({ ...f, version_actual: 1 });
  }

  protected empezarRenombrar(a: ArchivoDeZona): void {
    this.renombrando.set(a.id);
    this.nombreEdit.set(a.nombre);
  }

  protected renombrar(a: ArchivoDeZona): void {
    const n = this.nombreEdit().trim();
    if (!n) return;
    this.trabajar(this.api.renombrarEnMiZona(a.id, n), 'Nombre cambiado.', () => this.renombrando.set(null));
  }

  protected sustituir(a: ArchivoDeZona, ev: Event): void {
    const f = (ev.target as HTMLInputElement).files?.[0];
    if (!f) return;
    this.trabajar(this.api.sustituirEnMiZona(a.id, f), `«${a.nombre}» sustituido por el fichero nuevo.`);
  }

  protected borrar(): void {
    const a = this.borrando();
    if (!a) return;
    this.trabajar(this.api.borrarDeMiZona(a.id), `«${a.nombre}» borrado.`, () => this.borrando.set(null));
  }

  private trabajar(obs: Observable<unknown>, ok: string, despues?: () => void): void {
    this.busy.set(true);
    this.error.set(null);
    this.aviso.set(null);
    obs.subscribe({
      next: () => {
        this.busy.set(false);
        despues?.();
        this.aviso.set(ok);
        this.cargar();
      },
      error: (e) => {
        this.busy.set(false);
        this.error.set(this.mensaje(e));
        this.cargar();
      },
    });
  }

  private mensaje(e: unknown): string {
    const err = toApiError(e);
    const campos = Object.values(err.fieldErrors).flat();
    if (campos.length) return `${err.title}: ${campos.join('; ')}`;
    return err.detail && err.detail !== err.title ? `${err.title}: ${err.detail}` : err.title;
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
