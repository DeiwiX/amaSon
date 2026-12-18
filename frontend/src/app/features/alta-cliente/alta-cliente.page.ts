import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { MarketplaceBarra } from '../marketplace/marketplace-barra';
import { AltaClienteApi, PeticionAltaCliente } from './alta-cliente.api';
import { CAMPOS_ALTA, tac } from './alta-cliente.textos';

interface Formulario {
  tipo: 'particular' | 'empresa';
  nombre: string;
  apellidos: string;
  documento_fiscal: string;
  email: string;
  telefono: string;
  linea1: string;
  linea2: string;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  contrasena: string;
  repetir: string;
  comentario: string;
}

const VACIO: Formulario = {
  tipo: 'particular', nombre: '', apellidos: '', documento_fiscal: '', email: '', telefono: '', linea1: '', linea2: '',
  codigo_postal: '', localidad: '', provincia: '', contrasena: '', repetir: '', comentario: '',
};

/**
 * Solicitar el alta como cliente, sin sesión (PI-68, precisión del 17 dic 2026; RN-21). El cliente no
 * se registra él mismo: la solicitud entra en «Solicitudes» y, cuando administración la acepta, se
 * crean su ficha y su cuenta ya vinculadas y puede comprar (RF-142) o enviar paquetes.
 */
@Component({
  selector: 'app-alta-cliente-page',
  imports: [RouterLink, MarketplaceBarra],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './alta-cliente.page.html',
  styleUrls: ['../../shared/controles.css', '../marketplace/marketplace.css', './alta-cliente.page.css'],
})
export class AltaClientePage {
  private readonly api = inject(AltaClienteApi);
  protected readonly t = tac;

  protected readonly form = signal<Formulario>({ ...VACIO });
  protected readonly enviando = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly campo = signal<string | null>(null);
  protected readonly hecho = signal(false);

  protected set<K extends keyof Formulario>(k: K, v: Formulario[K]): void {
    this.form.update((f) => ({ ...f, [k]: v }));
  }

  protected bad(c: string): boolean {
    return this.campo() === c;
  }

  protected enviar(): void {
    if (this.enviando()) return;
    const f = this.form();
    const fallo = (c: string, msg: string) => {
      this.campo.set(c);
      this.error.set(msg);
    };
    if (f.contrasena !== f.contrasena.trim()) return fallo('contrasena', this.t('alta_cliente.espacios'));
    if ([...f.contrasena].length < 10) return fallo('contrasena', this.t('alta_cliente.corta'));
    if (f.contrasena !== f.repetir) return fallo('repetir', this.t('alta_cliente.no_coinciden'));
    const p: PeticionAltaCliente = {
      tipo: f.tipo,
      nombre: f.nombre.trim(),
      apellidos: f.tipo === 'particular' ? f.apellidos.trim() || null : null,
      documento_fiscal: f.documento_fiscal.trim(),
      email: f.email.trim(),
      telefono: f.telefono.trim(),
      direccion: {
        linea1: f.linea1.trim(), linea2: f.linea2.trim() || null, codigo_postal: f.codigo_postal.trim(),
        localidad: f.localidad.trim(), provincia: f.provincia.trim(), pais: 'ES',
      },
      // La contraseña va tal cual: el servidor la compara sin recortarla (ADR-0009).
      contrasena: f.contrasena,
      comentario: f.comentario.trim() || null,
    };
    this.enviando.set(true);
    this.error.set(null);
    this.campo.set(null);
    this.api.solicitar(p).subscribe({
      next: () => {
        this.enviando.set(false);
        this.form.set({ ...VACIO });
        this.hecho.set(true);
      },
      error: (e) => {
        this.enviando.set(false);
        const err = toApiError(e);
        const c = Object.keys(err.fieldErrors)[0] ?? null;
        if (c) {
          const msg = err.fieldErrors[c][0].replace(/^dato no válido en «[^»]*»:\s*/, '');
          const nombre = CAMPOS_ALTA[c] ? this.t(CAMPOS_ALTA[c]) : c;
          fallo(c, `${nombre}: ${msg}`);
        } else {
          this.error.set(err.detail || err.title);
        }
      },
    });
  }
}
