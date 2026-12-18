import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter, withComponentInputBinding } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { EnviosApi } from './envios.api';
import { OrdenPage } from './orden.page';
import { OrdenesPage } from './ordenes.page';

/**
 * QA · Bandeja de Logística (RF-143, RF-144, RL2 §4; envios.ordenes_ver / envios.ordenes_gestionar):
 * tabla con filtro por estado y búsqueda, ficha con historial y cambio de estado. [PROPUESTA · RL2]
 */
describe('Bandeja de Logística (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter(
          [
            { path: 'logistica/ordenes', component: OrdenesPage },
            { path: 'logistica/ordenes/:id', component: OrdenPage },
          ],
          withComponentInputBinding(),
        ),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function entrar(email = 'lucia.moreno@amason.es') {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
  }

  async function abrir(url: string, email?: string) {
    await entrar(email);
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl(url);
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  const filas = (el: HTMLElement) => [...el.querySelectorAll('tbody tr')].map((tr) => tr.textContent ?? '');

  function elegir(sel: HTMLSelectElement, valor: string) {
    sel.value = valor;
    sel.dispatchEvent(new Event('change'));
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  describe('bandeja', () => {
    it('lista las órdenes con pedido, destino y estado, la más reciente primero', async () => {
      const el = await abrir('/logistica/ordenes');
      expect(el.querySelector('h1')?.textContent).toContain('Envíos');
      expect(el.querySelector('h2')?.textContent).toContain('3 órdenes');
      const f = filas(el);
      expect(f.length).toBe(3);
      expect(f[0]).toContain('ENV-2026-000003');
      expect(f[0]).toContain('PED-2041');
      expect(f[0]).toContain('41010 Sevilla');
      expect(f[0]).toContain('En preparación');
      expect(f[0]).toContain('Almacén propio');
      // La dirección exacta solo se ve en la ficha.
      expect(f.join(' ')).not.toContain('Calle Ejemplo');
    });

    it('filtra por estado y vuelve a mostrarlas todas con «Quitar filtros»', async () => {
      const el = await abrir('/logistica/ordenes');
      const quitar = boton(el, 'Quitar filtros');
      expect(quitar.disabled).toBe(true);
      // El primero es el tipo (entrega o devolución); el segundo, el estado.
      elegir(el.querySelectorAll('select')[1], 'en_reparto');
      await estable();
      expect(filas(el).length).toBe(2);
      expect(filas(el).every((f) => f.includes('En reparto'))).toBe(true);
      expect(quitar.disabled).toBe(false);

      elegir(el.querySelectorAll('select')[1], 'entregada');
      await estable();
      expect(filas(el).length).toBe(0);
      expect(el.querySelector('.empty')?.textContent).toContain('Ninguna orden cumple los filtros');

      quitar.click();
      await estable();
      expect(filas(el).length).toBe(3);
    });

    it('busca por número de pedido, por código de orden y por código postal', async () => {
      const el = await abrir('/logistica/ordenes');
      const buscar = async (texto: string) => {
        const input = el.querySelector<HTMLInputElement>('input[type="search"]')!;
        input.value = texto;
        input.dispatchEvent(new Event('input'));
        await new Promise((r) => setTimeout(r, 320));
        await estable();
        return filas(el);
      };
      expect(await buscar('ped-2017')).toEqual([expect.stringContaining('ENV-2026-000001')]);
      expect(await buscar('ENV-2026-000002')).toEqual([expect.stringContaining('PED-2038')]);
      expect((await buscar('41010')).length).toBe(2);
      expect(await buscar('Cádiz')).toEqual([]);
    });

    it('sin envios.ordenes_ver el servidor la niega aunque se abra la dirección a mano (RNF-05)', async () => {
      const el = await abrir('/logistica/ordenes', 'sergio.pardo@amason.es');
      expect(el.querySelector('[role="alert"]')?.textContent).toContain('No tienes permiso');
      expect(filas(el).length).toBe(0);
    });
  });

  describe('ficha de la orden', () => {
    it('enseña los datos, el destino completo y el historial del más reciente al más antiguo', async () => {
      const el = await abrir('/logistica/ordenes/2');
      expect(el.querySelector('h1')?.textContent).toContain('ENV-2026-000002');
      const datos = el.querySelector('dl.datos')!.textContent!;
      expect(datos).toContain('PED-2038');
      expect(datos).toContain('Laura Prueba Gómez');
      expect(datos).toContain('Calle Ejemplo 12, 3º B');
      expect(datos).toContain('41010 Sevilla');
      const hist = [...el.querySelectorAll('.historial li')].map((li) => li.textContent ?? '');
      expect(hist.length).toBe(4);
      expect(hist[0]).toContain('En reparto');
      expect(hist[0]).toContain('Ruta de la mañana');
      expect(hist[3]).toContain('Recibida en admisión');
    });

    it('solo ofrece los estados a los que se puede pasar desde el actual', async () => {
      const el = await abrir('/logistica/ordenes/3');
      const opciones = [...el.querySelectorAll<HTMLOptionElement>('form.cambio select option')].map((o) => o.value).filter(Boolean);
      expect(opciones).toEqual(['en_transito', 'incidencia', 'cancelada']);
    });

    it('cambia el estado con una nota, lo añade al historial y se ve en la bandeja y en el seguimiento', async () => {
      const el = await abrir('/logistica/ordenes/3');
      elegir(el.querySelector('form.cambio select')!, 'en_transito');
      const nota = el.querySelector<HTMLTextAreaElement>('form.cambio textarea')!;
      nota.value = 'Sale en la ruta de la tarde';
      nota.dispatchEvent(new Event('input'));
      await estable();
      boton(el, 'Guardar el cambio').click();
      await estable();
      expect(el.querySelector('[role="status"]')?.textContent).toContain('Se avisa al comprador');
      expect(el.querySelector('header .st')?.textContent).toContain('En transporte');
      const hist = el.querySelector('.historial li')!.textContent!;
      expect(hist).toContain('En transporte');
      expect(hist).toContain('Sale en la ruta de la tarde');
      expect(hist).toContain('Lucía Moreno Prieto');

      const pagina = await firstValueFrom(TestBed.inject(EnviosApi).ordenes({ estado: 'en_transito' }));
      expect(pagina.datos.map((o) => o.pedido_codigo)).toEqual(['PED-2041']);
      // El comprador lo ve en el seguimiento público, sin la nota interna (RF-144).
      const s = await firstValueFrom(TestBed.inject(EnviosApi).seguimiento('PED-2041'));
      expect(s.estado).toBe('en_transito');
      expect(s.eventos.every((e) => !e.nota)).toBe(true);
    });

    it('exige la nota al pasar a «incidencia»', async () => {
      const el = await abrir('/logistica/ordenes/3');
      elegir(el.querySelector('form.cambio select')!, 'incidencia');
      await estable();
      expect(el.querySelector('form.cambio label.invalid')?.textContent).toContain('obligatoria');
      expect(boton(el, 'Guardar el cambio').disabled).toBe(true);
      const nota = el.querySelector<HTMLTextAreaElement>('form.cambio textarea')!;
      nota.value = 'Dirección incompleta';
      nota.dispatchEvent(new Event('input'));
      await estable();
      expect(boton(el, 'Guardar el cambio').disabled).toBe(false);
    });

    it('el servidor rechaza un salto de estado no permitido (409) y una incidencia sin nota (422)', async () => {
      await entrar();
      const api = TestBed.inject(EnviosApi);
      await expect(firstValueFrom(api.cambiarEstado('3', 'entregada', null))).rejects.toMatchObject({ status: 409 });
      await expect(firstValueFrom(api.cambiarEstado('3', 'incidencia', '  '))).rejects.toMatchObject({ status: 422 });
    });

    it('una orden entregada queda cerrada y no ofrece cambios', async () => {
      await entrar();
      const api = TestBed.inject(EnviosApi);
      await firstValueFrom(api.cambiarEstado('2', 'entregada', null));
      harness = await RouterTestingHarness.create();
      await harness.navigateByUrl('/logistica/ordenes/2');
      await estable();
      const el = harness.routeNativeElement as HTMLElement;
      expect(el.querySelector('form.cambio')).toBeNull();
      expect(el.textContent).toContain('La orden está cerrada');
    });

    it('Almacén marca los paquetes como preparados y la orden sigue en preparación (RF-51, ADR-0023)', async () => {
      const el = await abrir('/logistica/ordenes/3');
      boton(el, 'Marcar los paquetes como preparados').click();
      await estable();
      expect(el.querySelector('[role="status"]')?.textContent).toContain('Paquetes preparados');
      expect(el.textContent).toContain('Paquetes preparados el');
      expect(el.querySelector('header .st')?.textContent).toContain('En preparación');
      // Dos veces no (409); una orden que no está en preparación, tampoco.
      const api = TestBed.inject(EnviosApi);
      await expect(firstValueFrom(api.marcarPreparada('3'))).rejects.toMatchObject({ status: 409 });
      await expect(firstValueFrom(api.marcarPreparada('2'))).rejects.toMatchObject({ status: 409 });
    });

    it('el cliente cancela el envío de su pedido; Logística no puede usar esa ruta (RF-74)', async () => {
      await entrar();
      const api = TestBed.inject(EnviosApi);
      await expect(firstValueFrom(api.cancelarMiEnvio('3', null))).rejects.toMatchObject({ status: 403 });
      await entrar('cliente@ejemplo.test');
      const r = await firstValueFrom(api.cancelarMiEnvio('2', 'Ya no lo necesito'));
      expect(r).toMatchObject({ pedido_codigo: 'PED-2017', anterior: 'en_reparto', durante_reparto: true });
      // Ya cancelado: no se cancela otra vez (409).
      await expect(firstValueFrom(api.cancelarMiEnvio('2', null))).rejects.toMatchObject({ status: 409 });
    });

    it('una orden que no existe muestra el aviso del servidor', async () => {
      const el = await abrir('/logistica/ordenes/999');
      expect(el.querySelector('[role="alert"]')?.textContent).toContain('No encontramos esa orden');
    });
  });
});
