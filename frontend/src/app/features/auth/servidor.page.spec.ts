import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { EstadoServidor, ServidorConectado } from '../../core/api/servidor-conectado';
import { EstadoServidorPropio, ServidorPropio } from '../../core/api/servidor-propio';
import { ServidorPage } from './servidor.page';

/** Doble de ServidorConectado: lo que hace la red lo decide cada prueba. */
class ServidorFalso {
  readonly estado = signal<EstadoServidor>('conectado');
  readonly direccion = signal<string | null>('http://192.168.1.20:8080');
  readonly manual = signal<string | null>(null);
  responde = true;
  encuentra = true;
  readonly probadas: string[] = [];
  readonly fijadas: (string | null)[] = [];
  descubrir = vi.fn(async () => this.encuentra);
  probar = vi.fn(async (direccion: string) => {
    this.probadas.push(direccion);
    return this.responde;
  });
  fijarManual(direccion: string | null): void {
    this.fijadas.push(direccion);
    this.manual.set(direccion);
  }
}

/** Doble de ServidorPropio: fuera de Tauri no hay servidor dentro, salvo que la prueba lo diga. */
class PropioFalso {
  readonly estado = signal<EstadoServidorPropio | null>(null);
  readonly error = signal<string | null>(null);
  cargar = vi.fn(async () => undefined);
  marcar = vi.fn(async () => null as string | null);
}

/** QA · núcleo del frontend (T-FE-N05, ADR-0021, ADR-0014): pantalla «Servidor» de los ejecutables conectados. */
describe('ServidorPage (T-FE-N05)', () => {
  let servidor: ServidorFalso;
  let propio: PropioFalso;
  let navegar: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    servidor = new ServidorFalso();
    propio = new PropioFalso();
    TestBed.configureTestingModule({
      imports: [ServidorPage],
      providers: [
        provideRouter([]),
        { provide: ServidorConectado, useValue: servidor },
        { provide: ServidorPropio, useValue: propio },
      ],
    });
    // Al conectar, la pantalla va al acceso y recarga la app: aquí se queda en la navegación.
    navegar = vi.fn(() => new Promise<boolean>(() => undefined));
    TestBed.inject(Router).navigate = navegar as unknown as Router['navigate'];
  });

  function montar() {
    const fixture = TestBed.createComponent(ServidorPage);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    const escribir = (id: string, valor: string) => {
      const input = el.querySelector<HTMLInputElement>(`#${id}`)!;
      input.value = valor;
      input.dispatchEvent(new Event('input'));
    };
    const pintar = async () => {
      await fixture.whenStable();
      await new Promise((r) => setTimeout(r, 0));
      fixture.detectChanges();
    };
    const pulsar = async (texto: string) => {
      [...el.querySelectorAll<HTMLButtonElement>('button')]
        .find((b) => b.textContent?.includes(texto))!
        .click();
      await pintar();
    };
    const enviar = async () => {
      el.querySelector('form')!.dispatchEvent(new Event('submit'));
      await pintar();
    };
    const alerta = () => el.querySelector('[role="alert"]')?.textContent?.trim();
    return { fixture, el, escribir, pulsar, enviar, alerta, pintar };
  }

  it('ADR-0014: dice a qué servidor está conectada la app (T-FE-N05)', () => {
    const { el } = montar();
    expect(el.querySelector('[role="status"]')?.textContent).toContain(
      'Conectado a http://192.168.1.20:8080',
    );
  });

  it('ADR-0014: sin servidor lo avisa con la última dirección probada (T-FE-N05)', () => {
    servidor.estado.set('sin-servidor');
    servidor.direccion.set('http://10.0.0.5:8080');
    const { alerta } = montar();
    expect(alerta()).toContain('Sin conexión');
    expect(alerta()).toContain('http://10.0.0.5:8080');
  });

  it('ADR-0014: una dirección escrita a mano que no es válida no se prueba y se explica el formato (T-FE-N05)', async () => {
    const { escribir, enviar, alerta } = montar();
    escribir('direccion', 'esto no es una dirección');
    await enviar();
    expect(servidor.probar).not.toHaveBeenCalled();
    expect(alerta()).toContain('http://192.168.1.20:8080');
  });

  it('ADR-0014: si en la dirección escrita no contesta amaSón, no la guarda y lo dice (T-FE-N05)', async () => {
    servidor.responde = false;
    const { escribir, enviar, alerta } = montar();
    escribir('direccion', 'http://192.168.1.99:8080');
    await enviar();
    expect(servidor.probadas).toEqual(['http://192.168.1.99:8080']);
    expect(servidor.fijadas).toEqual([]);
    expect(alerta()).toContain('En http://192.168.1.99:8080 no responde ningún servidor de amaSón');
    expect(navegar).not.toHaveBeenCalled();
  });

  it('ADR-0014: si contesta, guarda la dirección, se conecta y vuelve al acceso (T-FE-N05)', async () => {
    const { escribir, enviar } = montar();
    escribir('direccion', 'http://192.168.1.30:8080');
    await enviar();
    expect(servidor.fijadas).toEqual(['http://192.168.1.30:8080']);
    expect(servidor.descubrir).toHaveBeenCalled();
    expect(navegar).toHaveBeenCalledWith(['/login']);
  });

  it('ADR-0014: «Buscar el servidor otra vez» olvida la dirección escrita y vuelve a buscar (T-FE-N05)', async () => {
    servidor.manual.set('http://192.168.1.30:8080');
    const { el, pulsar } = montar();
    expect(el.querySelector<HTMLInputElement>('#direccion')!.value).toBe(
      'http://192.168.1.30:8080',
    );
    await pulsar('Buscar el servidor otra vez');
    expect(servidor.fijadas).toEqual([null]);
    expect(servidor.descubrir).toHaveBeenCalled();
    expect(el.querySelector<HTMLInputElement>('#direccion')!.value).toBe('');
    expect(navegar).toHaveBeenCalledWith(['/login']);
  });

  it('R1: mientras busca lo indica y no deja pulsar otra vez; al terminar, vuelve a dejar (T-FE-N05)', async () => {
    let terminar!: (encontrado: boolean) => void;
    servidor.descubrir.mockImplementation(() => new Promise<boolean>((r) => (terminar = r)));
    const { el, fixture, pulsar, alerta, pintar } = montar();
    await pulsar('Buscar el servidor otra vez');
    fixture.detectChanges();
    const botones = () => [...el.querySelectorAll<HTMLButtonElement>('button')];
    expect(botones()[0].textContent).toContain('Buscando…');
    expect(botones()[0].querySelector('.spinner')).not.toBeNull();
    expect(botones().every((b) => b.disabled)).toBe(true);
    terminar(false);
    await pintar();
    expect(botones().some((b) => b.disabled)).toBe(false);
    expect(botones()[0].textContent).toContain('Buscar el servidor otra vez');
    expect(alerta()).toContain('misma red');
  });

  it('ADR-0016: si no encuentra el servidor en la red, explica qué comprobar y no sale de la pantalla (T-FE-N05)', async () => {
    servidor.encuentra = false;
    const { pulsar, alerta } = montar();
    await pulsar('Buscar el servidor otra vez');
    expect(alerta()).toContain('misma red');
    expect(navegar).not.toHaveBeenCalled();
  });

  it('ADR-0021: fuera del escritorio con servidor dentro no ofrece marcar el equipo como servidor (T-FE-N05)', () => {
    const { el } = montar();
    expect(el.textContent).not.toContain('Este equipo es el servidor');
    expect(el.querySelector('#carpeta')).toBeNull();
  });

  it('ADR-0021: para marcar el equipo como servidor pide la carpeta antes de nada (T-FE-N05)', async () => {
    propio.estado.set({ incluido: true, directorio: null, enMarcha: false });
    const { pulsar, alerta } = montar();
    await pulsar('Este equipo es el servidor');
    expect(propio.marcar).not.toHaveBeenCalled();
    expect(alerta()).toContain('carpeta');
  });

  it('ADR-0021: con la carpeta, marca el equipo y busca el servidor que acaba de arrancar (T-FE-N05)', async () => {
    propio.estado.set({ incluido: true, directorio: null, enMarcha: false });
    const { escribir, pulsar } = montar();
    escribir('carpeta', 'C:\\amaSon\\backend');
    await pulsar('Este equipo es el servidor');
    expect(propio.marcar).toHaveBeenCalledWith('C:\\amaSon\\backend');
    expect(servidor.descubrir).toHaveBeenCalled();
  });

  it('RNF-01 (R9): cada campo tiene su etiqueta y cada botón, nombre y foco con el teclado (T-FE-N05)', () => {
    propio.estado.set({ incluido: true, directorio: 'C:\\amaSon\\backend', enMarcha: true });
    const { el } = montar();
    for (const input of el.querySelectorAll('input')) {
      expect(
        el.querySelector(`label[for="${input.id}"]`)?.textContent?.trim(),
        input.id,
      ).toBeTruthy();
    }
    const botones = [...el.querySelectorAll<HTMLButtonElement>('button')];
    expect(botones.length).toBe(4);
    for (const boton of botones) {
      expect(boton.textContent?.trim()).toBeTruthy();
      expect(boton.disabled, boton.textContent!).toBe(false);
      // Se llega con el tabulador (un tabindex="-1" lo sacaría del orden) y recibe el foco.
      expect(boton.tabIndex, boton.textContent!).toBe(0);
      boton.focus();
      expect(document.activeElement, boton.textContent!).toBe(boton);
    }
    // Con Intro en la dirección se envía el formulario: el botón de guardar es el de envío.
    const enviar = el.querySelector<HTMLButtonElement>('form button[type="submit"]');
    expect(enviar?.textContent).toContain('Usar esta dirección');
    expect(el.querySelector('form')!.contains(el.querySelector('#direccion'))).toBe(true);
  });
});
