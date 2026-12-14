import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { documentoFiscal } from '../../core/mock/mock-terceros';
import { TercerosPage } from './terceros.page';

/** QA · Clientes y proveedores: listado con filtros, alta, ficha, baja y reactivación (RF-03, RF-112, RF-114, PI-98). */
describe('TercerosPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'clientes', component: TercerosPage, data: { kind: 'clientes' } },
          { path: 'proveedores', component: TercerosPage, data: { kind: 'proveedores' } },
        ]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(url: string, email = 'ernesto.cazzo@amason.es') {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl(url, TercerosPage);
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  function escribir(el: HTMLElement, id: string, valor: string) {
    const input = el.querySelector<HTMLInputElement>(`#${id}`)!;
    input.value = valor;
    input.dispatchEvent(new Event('input'));
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  it('lista solo los clientes de alta y filtra por estado y por texto', async () => {
    const el = await abrir('/clientes');
    expect(el.querySelector('h1')?.textContent).toContain('Clientes');
    expect(el.querySelectorAll('tbody tr').length).toBe(3);
    const estado = el.querySelector<HTMLSelectElement>('#t-estado')!;
    estado.value = 'baja';
    estado.dispatchEvent(new Event('change'));
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    expect(el.querySelector('tbody')?.textContent).toContain('Rosa');
    estado.value = '';
    estado.dispatchEvent(new Event('change'));
    escribir(el, 't-buscar', 'taller');
    await new Promise((r) => setTimeout(r, 300));
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    expect(el.querySelector('tbody')?.textContent).toContain('CLI-000002');
  });

  it('da de alta un cliente, que ya sale para hacerle un pedido', async () => {
    const el = await abrir('/clientes');
    boton(el, 'Nuevo cliente').click();
    await estable();
    for (const [id, v] of [
      ['tf-nombre', 'Marta'], ['tf-apellidos', 'Inventada Ruiz'], ['tf-doc', '12345678z'], ['tf-email', 'marta@ejemplo.test'],
      ['tf-tel', '600 200 300'], ['tf-l1', 'Calle Nueva 1'], ['tf-cp', '41001'], ['tf-loc', 'Sevilla'], ['tf-prov', 'Sevilla'],
    ]) escribir(el, id, v);
    el.querySelector('form[aria-label="Alta"]')!.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('[role="status"]')?.textContent).toContain('CLI-000005');
    expect(el.querySelector('tbody')?.textContent).toContain('Marta Inventada Ruiz');
    // La ficha recién creada queda abierta, con el documento normalizado por el servidor.
    expect(el.querySelector('.ficha')?.textContent).toContain('12345678Z');
    const cliente = TestBed.inject(MockBackend).terceros.clientes.find((c) => c.codigo === 'CLI-000005');
    expect(cliente?.telefono).toBe('600200300');
  });

  it('enseña junto al campo el error del servidor si el DNI no es válido o está repetido', async () => {
    const el = await abrir('/clientes');
    boton(el, 'Nuevo cliente').click();
    await estable();
    for (const [id, v] of [
      ['tf-nombre', 'Pepe'], ['tf-apellidos', 'Prueba'], ['tf-doc', '12345678A'], ['tf-email', 'pepe@ejemplo.test'],
      ['tf-tel', '600200301'], ['tf-l1', 'Calle 2'], ['tf-cp', '41001'], ['tf-loc', 'Sevilla'], ['tf-prov', 'Sevilla'],
    ]) escribir(el, id, v);
    const form = el.querySelector('form[aria-label="Alta"]')!;
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('[role="alert"]')?.textContent).toContain('Documento fiscal');
    expect(el.querySelector('#tf-doc')?.closest('label')?.classList).toContain('bad');
    escribir(el, 'tf-doc', '00000000T'); // el de Laura
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('[role="alert"]')?.textContent).toContain('ya existe un cliente con ese documento fiscal');
  });

  it('modifica una ficha enviando solo lo que cambia, la da de baja con motivo y la reactiva', async () => {
    const el = await abrir('/clientes');
    (el.querySelector('button[aria-label="Ficha de Andrés Muestra Lara"]') as HTMLButtonElement).click();
    await estable();
    boton(el, 'Modificar').click();
    await estable();
    escribir(el, 'tf-tel', '611222333');
    el.querySelector('form[aria-label="Modificar la ficha"]')!.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('.ficha')?.textContent).toContain('611222333');

    boton(el, 'Dar de baja').click();
    await estable();
    escribir(el, 'tf-motivo', 'Se ha mudado');
    el.querySelector('form[aria-label="Dar de baja"]')!.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('.ficha')?.textContent).toContain('Se ha mudado');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    boton(el, 'Reactivar').click();
    await estable();
    expect(el.querySelector('[role="status"]')?.textContent).toContain('vuelve a estar de alta');
    expect(el.querySelectorAll('tbody tr').length).toBe(3);
  });

  it('gestiona proveedores en la misma pantalla, con razón social y condiciones', async () => {
    const el = await abrir('/proveedores');
    expect(el.querySelector('h1')?.textContent).toContain('Proveedores');
    expect(el.querySelector('#t-tipo')).toBeNull();
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    boton(el, 'Nuevo proveedor').click();
    await estable();
    expect(el.querySelector('#tf-apellidos')).toBeNull();
    for (const [id, v] of [
      ['tf-nombre', 'Muebles Ficticios, S. L.'], ['tf-doc', 'B00000042'], ['tf-email', 'pedidos@muebles.example'],
      ['tf-tel', '955000004'], ['tf-l1', 'Polígono Sur 3'], ['tf-cp', '41012'], ['tf-loc', 'Sevilla'], ['tf-prov', 'Sevilla'],
    ]) escribir(el, id, v);
    const cond = el.querySelector<HTMLTextAreaElement>('#tf-cond')!;
    cond.value = 'Pago a 60 días';
    cond.dispatchEvent(new Event('input'));
    el.querySelector('form[aria-label="Alta"]')!.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('[role="status"]')?.textContent).toContain('PRV-000004');
    expect(el.querySelector('.ficha')?.textContent).toContain('Pago a 60 días');
  });

  it('sin permiso para crear no ofrece el alta, y sin permiso para ver enseña el aviso del servidor', async () => {
    // Sergio es repartidor: no ve clientes. El guardia de la ruta ya lo para; aquí, el servidor.
    const el = await abrir('/clientes', 'sergio.pardo@amason.es');
    expect(el.querySelector('[role="alert"]')?.textContent).toContain('terceros.clientes_ver');
    expect([...el.querySelectorAll('button')].some((b) => b.textContent?.includes('Nuevo cliente'))).toBe(false);
  });
});

describe('Documento fiscal del simulado (PI-97)', () => {
  it('comprueba la letra del DNI y del NIE y el control del CIF, como el servidor', () => {
    expect(documentoFiscal('12345678-z')).toBe('12345678Z');
    expect(documentoFiscal('12345678A')).toBeNull();
    expect(documentoFiscal('X1234567L')).toBe('X1234567L');
    expect(documentoFiscal('A58818501')).toBe('A58818501');
    expect(documentoFiscal('A58818502')).toBeNull();
  });
});
