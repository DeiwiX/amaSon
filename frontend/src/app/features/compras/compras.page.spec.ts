import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { AlmacenPage } from '../almacen/almacen.page';
import { CompraNuevaPage } from './compra-nueva.page';
import { CompraPage } from './compra.page';
import { ComprasPage } from './compras.page';
import { FacturaCompraPage } from './factura-compra.page';
import { FacturasCompraPage } from './facturas-compra.page';

/**
 * QA · Compras, pantallas (T-COMP-H01…H05; RF-113, RF-114, RNF-05, PI-98, PI-101). Datos ficticios
 * del backend simulado: COM-2026-000001 recibido, …02 recibido en parte, …03 enviado y …04 borrador;
 * la factura EF-2026-1187 tiene un pago de 200 €.
 */
describe('Compras (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'compras', component: ComprasPage },
          { path: 'compras/nuevo', component: CompraNuevaPage },
          { path: 'compras/facturas', component: FacturasCompraPage },
          { path: 'compras/facturas/:id', component: FacturaCompraPage },
          { path: 'compras/:id', component: CompraPage },
          { path: 'almacen', component: AlmacenPage },
        ]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  /** Entra con un administrador o, si se pasa `permisos`, con solo esos permisos. */
  async function abrir(url: string, permisos?: string[]) {
    const mock = TestBed.inject(MockBackend);
    if (permisos) {
      // Sin roles, para que la matriz de los módulos simulados no añada permisos (AuthService.toUser).
      mock.ident.permissionsOf = () => permisos;
      mock.ident.rolesOf = () => [];
    }
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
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

  /** Esperas cortas para el filtro de texto (300 ms de pausa). */
  async function tras(ms: number) {
    await new Promise((r) => setTimeout(r, ms));
    await estable();
  }

  function botones(el: HTMLElement, selector = 'button'): string[] {
    return [...el.querySelectorAll(selector)].map((b) => b.textContent?.trim() ?? '');
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim() === texto);
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  /** El control dentro de la etiqueta que empieza por `texto`. */
  function campo<T extends HTMLElement>(el: HTMLElement, texto: string, tipo = 'input, select'): T {
    const l = [...el.querySelectorAll('label')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!l) throw new Error(`No hay campo «${texto}»`);
    return l.querySelector(tipo) as T;
  }

  function elegir(el: HTMLElement, texto: string, valor: string) {
    const s = campo<HTMLSelectElement>(el, texto, 'select');
    s.value = valor;
    s.dispatchEvent(new Event('change'));
  }

  function escribir(input: HTMLInputElement, valor: string) {
    input.value = valor;
    input.dispatchEvent(new Event('input'));
  }

  const filas = (el: HTMLElement) => [...el.querySelectorAll<HTMLTableRowElement>('tbody tr')];
  const titulo = (el: HTMLElement) => el.querySelector('#list-h')?.textContent?.trim();
  const tituloDe = (el: HTMLElement, id: string) => el.querySelector(`#${id}`)?.textContent?.trim() ?? null;

  // --- H01 · Lista ------------------------------------------------------------------------------

  it('RF-114: la lista enseña cada pedido con proveedor, recibido y total, y los filtros se combinan (T-COMP-H01)', async () => {
    const el = await abrir('/compras');
    expect(titulo(el)).toBe('4 pedidos de compra');
    const primera = filas(el).find((r) => r.textContent?.includes('COM-2026-000002'))!;
    expect(primera.textContent).toContain('30 / 36');
    expect(primera.querySelector('.st')?.textContent?.trim()).toBe('Recibido en parte');
    expect(primera.querySelector('td.num strong')?.textContent).toMatch(/€/);

    elegir(el, 'Estado', 'recibido');
    await estable();
    expect(titulo(el)).toBe('1 pedidos de compra');
    expect(filas(el)[0].textContent).toContain('COM-2026-000001');

    // Estado + proveedor que no casan: lista vacía con el aviso de filtros.
    elegir(el, 'Proveedor', '2');
    await estable();
    expect(titulo(el)).toBe('0 pedidos de compra');
    expect(el.querySelector('.empty')?.textContent?.trim()).toBe('Ningún pedido de compra cumple los filtros.');

    boton(el, 'Quitar filtros').click();
    await estable();
    expect(titulo(el)).toBe('4 pedidos de compra');
    expect(boton(el, 'Quitar filtros').disabled).toBe(true);
  });

  it('RF-114: el filtro por artículo busca dentro de las líneas (T-COMP-H01)', async () => {
    const el = await abrir('/compras');
    // La lámpara (ART-000103) solo está en COM-2026-000003.
    escribir(campo(el, 'Artículo'), 'Lámpara');
    await tras(350);
    expect(titulo(el)).toBe('1 pedidos de compra');
    expect(filas(el)[0].textContent).toContain('COM-2026-000003');
  });

  it('RNF-05: sin permiso de crear no salen «Nuevo pedido» ni la revisión automática (T-COMP-H01)', async () => {
    const el = await abrir('/compras', ['compras.pedidos_ver']);
    const acciones = botones(el, 'header a, header button');
    expect(acciones).not.toContain('Nuevo pedido de compra');
    expect(acciones).not.toContain('Revisar pedidos sin existencias');
    expect(acciones).not.toContain('Facturas de proveedor');
    expect(titulo(el)).toBe('4 pedidos de compra');
  });

  // --- H02 · Ficha: botones de estado -----------------------------------------------------------

  const accionesFicha = (el: HTMLElement) => botones(el, 'section[aria-labelledby=datos-h] .acciones button');

  it('RF-113: un borrador se envía, se confirma y los botones cambian con el estado (T-COMP-H02)', async () => {
    const el = await abrir('/compras/4');
    expect(accionesFicha(el)).toEqual(['Marcar como enviado', 'Cancelar pedido', 'Eliminar definitivamente']);

    boton(el, 'Marcar como enviado').click();
    await estable();
    expect(el.querySelector('h1 .st')?.textContent?.trim()).toBe('Enviado');
    expect(accionesFicha(el)).toEqual(['Marcar como confirmado', 'Cancelar pedido']);

    boton(el, 'Marcar como confirmado').click();
    await estable();
    expect(el.querySelector('h1 .st')?.textContent?.trim()).toBe('Confirmado');
    expect(accionesFicha(el)).toEqual(['Cancelar pedido']);
  });

  it('PI-98: cancelar pide motivo y luego deja reactivar o eliminar (T-COMP-H02)', async () => {
    const el = await abrir('/compras/3');
    boton(el, 'Cancelar pedido').click();
    await estable();
    escribir(campo(el, 'Motivo de la cancelación'), 'El proveedor no tiene existencias');
    const confirmar = [...el.querySelectorAll<HTMLButtonElement>('.row button')].find((b) => b.textContent?.trim() === 'Cancelar pedido')!;
    confirmar.click();
    await estable();
    expect(el.querySelector('h1 .st')?.textContent?.trim()).toBe('Cancelado');
    expect(accionesFicha(el)).toEqual(['Reactivar', 'Eliminar definitivamente']);
  });

  it('PI-98: con algo recibido el pedido ya no se cancela ni se elimina (T-COMP-H02)', async () => {
    const parcial = await abrir('/compras/2');
    expect(accionesFicha(parcial)).toEqual([]);
    expect(botones(parcial)).not.toContain('Cancelar pedido');
  });

  it('RNF-05: quien solo consulta no ve botones de estado, ni recepción, ni facturas (T-COMP-H02)', async () => {
    const el = await abrir('/compras/3', ['compras.pedidos_ver']);
    expect(el.querySelector('h1 .mono')?.textContent).toBe('COM-2026-000003');
    expect(accionesFicha(el)).toEqual([]);
    expect(tituloDe(el, 'rec-h')).toBeNull();
    expect(tituloDe(el, 'fac-h')).toBeNull();
  });

  // --- H03 · Recepción --------------------------------------------------------------------------

  const llegan = (el: HTMLElement) => [...el.querySelectorAll<HTMLInputElement>('section[aria-labelledby=rec-h] input.qty')];

  it('RF-31: la recepción propone lo que falta, pide albarán y no deja recibir de más (T-COMP-H03)', async () => {
    const el = await abrir('/compras/2');
    expect(tituloDe(el, 'rec-h')).toBe('Registrar lo que llega');
    // Solo sale la línea que falta (la 1 llegó entera) y con lo pendiente ya puesto.
    const recepcion = el.querySelector('section[aria-labelledby=rec-h]')!;
    expect(recepcion.querySelectorAll('tbody tr').length).toBe(1);
    expect(llegan(el).map((i) => i.value)).toEqual(['6']);

    boton(el, 'Registrar recepción').click();
    await estable();
    expect(recepcion.textContent).toContain('Indica el número del albarán');

    escribir(llegan(el)[0], '7');
    await estable();
    expect(recepcion.textContent).toContain('No puede llegar más de lo que falta');

    escribir(campo(el, 'Albarán del proveedor'), 'ALB-QA-1');
    escribir(llegan(el)[0], '6');
    boton(el, 'Registrar recepción').click();
    await estable();
    expect(el.querySelector('h1 .st')?.textContent?.trim()).toBe('Recibido');
    expect(el.querySelectorAll('section[aria-labelledby=rcp-h] li').length).toBe(2);
    expect(tituloDe(el, 'rec-h')).toBeNull();
  });

  it('RF-31: en un borrador no se registra recepción (T-COMP-H03)', async () => {
    const el = await abrir('/compras/4');
    expect(tituloDe(el, 'rec-h')).toBeNull();
    expect(el.querySelector('section[aria-labelledby=rcp-h] .empty')?.textContent?.trim()).toBe('Todavía no ha llegado nada.');
  });

  // --- H04 · Facturas y pagos -------------------------------------------------------------------

  it('PI-101: la factura enseña desglose, pagos y lo que queda; un pago nuevo lo descuenta (T-COMP-H04)', async () => {
    const el = await abrir('/compras/facturas/1');
    expect(el.querySelector('h1 .mono')?.textContent).toBe('EF-2026-1187');
    expect(el.querySelectorAll('section[aria-labelledby=datos-h] tbody tr').length).toBe(1);
    expect(tituloDe(el, 'pagos-h')).toBe('Pagos');
    expect(el.querySelectorAll('section[aria-labelledby=pagos-h] li').length).toBe(1);
    expect(el.querySelector('h1 .st')?.textContent?.trim()).toBe('Pagada en parte');

    escribir(campo(el, 'Importe'), '10');
    boton(el, 'Registrar pago').click();
    await estable();
    expect(el.querySelectorAll('section[aria-labelledby=pagos-h] li').length).toBe(2);
  });

  it('RNF-05: sin el permiso sensible de pagos no se ven ni se registran (T-COMP-H04)', async () => {
    const el = await abrir('/compras/facturas/1', ['compras.pedidos_ver', 'compras.facturas_ver']);
    expect(el.querySelector('h1 .mono')?.textContent).toBe('EF-2026-1187');
    expect(tituloDe(el, 'pagos-h')).toBeNull();
    expect(el.textContent).not.toContain('TRF-4410');
  });

  it('RNF-05: quien registra pagos sin poder consultarlos ve el formulario pero no la lista (T-COMP-H04)', async () => {
    const el = await abrir('/compras/facturas/1', ['compras.facturas_ver', 'compras.pagos_registrar']);
    expect(tituloDe(el, 'pagos-h')).toBe('Pagos');
    expect(el.textContent).not.toContain('TRF-4410');
    expect(botones(el)).toContain('Registrar pago');
  });

  it('PI-101: la ficha del pedido enlaza sus facturas con su estado de pago (T-COMP-H04)', async () => {
    const el = await abrir('/compras/1');
    const fac = el.querySelector('section[aria-labelledby=fac-h]')!;
    expect(fac.querySelector('a.mono')?.textContent).toBe('EF-2026-1187');
    expect(fac.querySelector('.st')?.textContent?.trim()).toBe('Pagada en parte');
  });

  // --- H05 · Desde una alerta de almacén --------------------------------------------------------

  it.skip('QA-30: «Pedir al proveedor» desde una alerta de almacén abre el pedido nuevo con el artículo (T-COMP-H05)', async () => {
    const el = await abrir('/almacen');
    [...el.querySelectorAll<HTMLButtonElement>('[role=tab]')].find((b) => b.textContent?.trim().startsWith('Alertas'))!.click();
    await estable();
    const pedir = [...el.querySelectorAll<HTMLElement>('tbody a, tbody button')].find((b) => b.textContent?.trim() === 'Pedir al proveedor');
    expect(pedir).toBeDefined();
    pedir!.click();
    await estable();
    expect(harness.routeNativeElement?.querySelector('h1')?.textContent).toContain('Nuevo pedido de compra');
    expect(harness.routeNativeElement?.querySelectorAll('tbody tr').length).toBe(1);
  });
});
