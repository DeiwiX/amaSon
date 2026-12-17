import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { AlmacenPage } from './almacen.page';
import { conSigno, variacionDe } from './almacen.textos';

/** QA · Almacén (RF-30, RF-31, RF-114, RF-117; PI-19, PI-22, PI-100). Datos ficticios. */
describe('AlmacenPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'almacen', component: AlmacenPage }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(url = '/almacen', email = 'lucia.moreno@amason.es') {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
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

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  function escribir(el: HTMLElement, id: string, valor: string, evento = 'input') {
    const input = el.querySelector<HTMLInputElement | HTMLSelectElement>(`#${id}`)!;
    input.value = valor;
    input.dispatchEvent(new Event(evento));
  }

  async function pestana(el: HTMLElement, nombre: string) {
    [...el.querySelectorAll<HTMLButtonElement>('[role=tab]')].find((b) => b.textContent?.trim().startsWith(nombre))!.click();
    await estable();
  }

  async function registrar(el: HTMLElement, tipo: string, cantidad: string) {
    escribir(el, 'alm-f-tipo', tipo, 'change');
    escribir(el, 'alm-f-cantidad', cantidad);
    el.querySelector<HTMLButtonElement>('.ficha button[type=submit]')!.click();
    await estable();
  }

  function filaDe(el: HTMLElement, codigo: string): HTMLTableRowElement {
    return [...el.querySelectorAll<HTMLTableRowElement>('tbody tr')].find((r) => r.textContent?.includes(codigo))!;
  }

  it('lista las existencias con su mínimo y marca las que están bajo mínimo', async () => {
    const el = await abrir();
    const pestanas = [...el.querySelectorAll('[role=tab]')].map((b) => b.childNodes[0].textContent?.trim());
    expect(pestanas).toEqual(['Existencias', 'Movimientos', 'Alertas']);
    expect(el.querySelector('.cuenta')?.textContent?.trim()).toBe('2');
    expect(el.querySelectorAll('tbody tr').length).toBe(6);
    expect(el.querySelectorAll('.st.bajo').length).toBe(2);
    // Con un solo almacén no sale la columna ni el filtro de almacén.
    expect([...el.querySelectorAll('th')].some((th) => th.textContent?.trim() === 'Almacén')).toBe(false);
    expect(filaDe(el, 'ART-000106').textContent).toContain('10');
  });

  it('filtra por texto y por «solo bajo mínimo» (RF-114)', async () => {
    const el = await abrir('/almacen?buscar=mochila');
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    boton(el, 'Quitar filtros').click();
    await estable();
    el.querySelector<HTMLInputElement>('.check input')!.click();
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
  });

  it('registra una salida desde la fila y avisa de la alerta nueva (PI-19, RF-117)', async () => {
    const el = await abrir();
    filaDe(el, 'ART-000101').click();
    await estable();
    expect(el.querySelector('.elegido')?.textContent).toContain('ART-000101');
    await registrar(el, 'salida', '100');
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('Ahora hay 42 unidades');
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('se ha abierto una alerta');
    expect(el.querySelector('.cuenta')?.textContent?.trim()).toBe('3');
  });

  it('el recuento igual no apunta nada y la salida de más da error (PI-22, PI-97)', async () => {
    const el = await abrir();
    filaDe(el, 'ART-000103').click();
    await estable();
    await registrar(el, 'inventario', '95');
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('no se ha apuntado nada');
    await registrar(el, 'salida', '96');
    expect(el.querySelector('.ficha .error')?.textContent).toContain('hay 95');
    await registrar(el, 'salida', '1,5');
    expect(el.querySelector('#alm-f-cantidad')?.closest('.field')?.classList).toContain('invalid');
  });

  it('cambia el mínimo del artículo y puede volver al general (PI-100)', async () => {
    const el = await abrir();
    filaDe(el, 'ART-000106').click();
    await estable();
    escribir(el, 'alm-f-umbral', '20');
    boton(el, 'Guardar mínimo').click();
    await estable();
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('Mínimo guardado');
    expect(filaDe(el, 'ART-000106').querySelector('.st.bajo')).not.toBeNull();
    boton(el, 'Guardar mínimo').click();
    await estable();
    expect(filaDe(el, 'ART-000106').textContent).toContain('50');
  });

  it('atiende una alerta abierta y el contador baja', async () => {
    const el = await abrir('/almacen?pestana=alertas');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    boton(el, 'Marcar como atendida').click();
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    expect(el.querySelector('.cuenta')?.textContent?.trim()).toBe('1');
  });

  it('desde el panel abre los movimientos del artículo, con su signo', async () => {
    const el = await abrir();
    filaDe(el, 'ART-000104').click();
    await estable();
    boton(el, 'Ver sus movimientos').click();
    await estable();
    const filas = [...el.querySelectorAll('tbody tr')];
    expect(filas.length).toBe(3);
    expect(filas.every((f) => f.textContent?.includes('ART-000104'))).toBe(true);
    expect(el.querySelector('td.neg')?.textContent?.trim()).toBe('−1');
    expect(el.querySelector('.filters .elegido')?.textContent).toContain('ART-000104');
  });

  it('el administrador también puede registrar movimientos', async () => {
    const el = await abrir('/almacen', 'ernesto.cazzo@amason.es');
    expect(boton(el, 'Registrar movimiento')).toBeTruthy();
    expect(TestBed.inject(AuthService).hasPermission('almacen.existencias_ver')).toBe(true);
  });

  it('pinta la variación con su signo', () => {
    expect(conSigno(variacionDe({ cantidad: -3 }))).toBe('−3');
    expect(conSigno(variacionDe({ cantidad: 8 }))).toBe('+8');
  });
});
