import { ChangeDetectionStrategy, Component, OnInit, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { ServidorConectado, normalizarDireccion } from '../../core/api/servidor-conectado';
import { ServidorPropio } from '../../core/api/servidor-propio';
import { Logo } from '../../shared/logo';

/**
 * Pantalla «Servidor» de los ejecutables conectados (ADR-0014, ADR-0016) [PROVISIONAL · PI-72].
 * Normalmente no hace falta: la app prueba sola las direcciones del equipo del servidor en la red
 * local que lleva dentro y, si no responden, recorre la red en la que está el aparato (escritorio
 * y Android). Aquí se ve a cuál está conectada, se puede buscar otra vez o escribir una a mano
 * (por ejemplo, http://192.168.1.20:8080). En el escritorio, además, se marca el equipo que hace
 * de servidor (ADR-0021): la app de ese equipo arranca el servidor al abrirse.
 * Textos [PROVISIONAL] RF-139: pasarán a claves `servidor.*` cuando el componente los lea de /contenidos.
 */
@Component({
  selector: 'app-servidor-page',
  imports: [Logo],
  changeDetection: ChangeDetectionStrategy.OnPush,
  styleUrls: ['../../shared/auth-layout.css', '../../shared/auth-panel.css', './login.page.css'],
  templateUrl: './servidor.page.html',
})
export class ServidorPage implements OnInit {
  protected readonly servidor = inject(ServidorConectado);
  protected readonly propio = inject(ServidorPropio);
  private readonly router = inject(Router);

  protected readonly texto = signal(this.servidor.manual() ?? '');
  protected readonly trabajando = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly carpeta = signal('');
  protected readonly errorPropio = signal<string | null>(null);

  ngOnInit(): void {
    void this.propio.cargar().then(() => this.carpeta.set(this.propio.estado()?.directorio ?? ''));
  }

  /** Marca este equipo como el servidor con la carpeta de su `.env` y lo arranca. */
  protected async serServidor(): Promise<void> {
    const carpeta = this.carpeta().trim();
    if (!carpeta) {
      this.errorPropio.set(
        'Escribe la carpeta del servidor: la que tiene el fichero .env (por ejemplo, la carpeta backend del proyecto).',
      );
      return;
    }
    this.trabajando.set(true);
    this.errorPropio.set(null);
    const fallo = await this.propio.marcar(carpeta);
    this.trabajando.set(false);
    if (fallo) this.errorPropio.set(fallo);
    else await this.buscar();
  }

  /** Este equipo deja de ser el servidor y lo cierra. */
  protected async dejarDeSerServidor(): Promise<void> {
    this.trabajando.set(true);
    this.errorPropio.set(await this.propio.marcar(null));
    this.trabajando.set(false);
  }

  protected async buscar(): Promise<void> {
    this.trabajando.set(true);
    this.error.set(null);
    this.servidor.fijarManual(null);
    this.texto.set('');
    const ok = await this.servidor.descubrir();
    this.trabajando.set(false);
    if (ok) this.volver();
    else
      this.error.set(
        'No se encuentra el servidor. Comprueba que está arrancado y que este aparato está en la misma red (wifi o punto de acceso) que el equipo del servidor.',
      );
  }

  protected async guardar(e: Event): Promise<void> {
    e.preventDefault();
    const direccion = normalizarDireccion(this.texto());
    if (!direccion) {
      this.error.set(
        'Escribe una dirección como http://192.168.1.20:8080 o http://nombre-del-equipo:8080.',
      );
      return;
    }
    this.trabajando.set(true);
    this.error.set(null);
    const ok = await this.servidor.probar(direccion);
    if (!ok) {
      this.trabajando.set(false);
      this.error.set(`En ${direccion} no responde ningún servidor de amaSón.`);
      return;
    }
    this.servidor.fijarManual(direccion);
    await this.servidor.descubrir();
    this.trabajando.set(false);
    this.volver();
  }

  private volver(): void {
    // Se recarga para que la sesión y los módulos se lean del servidor nuevo.
    this.router.navigate(['/login']).then(() => globalThis.location?.reload());
  }
}
