import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { TODOS_LOS_PERMISOS } from '../../core/auth/matriz-permisos';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD, MOCK_USERS } from '../../core/mock/mock-data';
import { ARTICULOS } from '../../core/mock/mock-pedidos';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { ArticulosPage } from './articulos.page';

/**
 * QA-22 (T-CAT-H01): el listado solo busca por texto y no permite ordenar por columna.
 * QA-23 (T-CAT-H02): faltan alta y edición de la ficha y su precio.
 * QA-24 (T-CAT-H03): falta la ficha con los proveedores del artículo.
 */
describe('ArticulosPage (QA)', () => {
  let harness: RouterTestingHarness;
  let backend: MockBackend;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'catalogo/articulos', component: ArticulosPage }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    backend = TestBed.inject(MockBackend);
    backend.latencyMs = 0;
    backend.reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(email: string): Promise<HTMLElement> {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl('/catalogo/articulos');
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  function filas(el: HTMLElement): HTMLTableRowElement[] {
    return [...el.querySelectorAll<HTMLTableRowElement>('tbody tr')];
  }

  function boton(el: HTMLElement, texto: RegExp): HTMLButtonElement {
    const encontrado = [...el.querySelectorAll('button')].find((b) =>
      texto.test(b.textContent?.trim() ?? ''),
    );
    if (!encontrado) throw new Error('Falta el botón ' + texto);
    return encontrado;
  }

  function poner(el: HTMLInputElement | HTMLSelectElement, valor: string) {
    el.value = valor;
    el.dispatchEvent(new Event(el instanceof HTMLSelectElement ? 'change' : 'input'));
  }

  function campo(el: HTMLElement, texto: RegExp): HTMLInputElement | HTMLSelectElement {
    const etiqueta = [...el.querySelectorAll('label')].find((label) =>
      texto.test(label.textContent ?? ''),
    );
    const control = etiqueta?.control;
    if (control instanceof HTMLInputElement || control instanceof HTMLSelectElement) return control;
    throw new Error('Falta el campo ' + texto);
  }

  it('RF-114: busca por código en la tabla de artículos (T-CAT-H01)', async () => {
    const el = await abrir(MOCK_USERS[1].email);
    expect(filas(el).length).toBeGreaterThan(1);
    poner(el.querySelector<HTMLInputElement>('input[type="search"]')!, 'art-000103');
    await vi.waitFor(async () => {
      await estable();
      expect(filas(el)).toHaveLength(1);
      expect(filas(el)[0].textContent).toContain('Lámpara LED de escritorio');
    });
  });

  // QA-22: faltan los controles de rango, existencias y orden en la tabla.
  it.skip('RF-114: combina existencia y precio y ordena por columna (T-CAT-H01)', async () => {
    const el = await abrir(MOCK_USERS[1].email);
    const lista = vi.spyOn(backend.pedidos, 'handle');
    poner(campo(el, /existencias/i), 'true');
    poner(campo(el, /precio mínimo/i), '20');
    poner(campo(el, /precio máximo/i), '40');
    await vi.waitFor(() => {
      const consulta = lista.mock.calls.find(([metodo, ruta, q]) =>
        metodo === 'GET' && ruta === '/catalogo/articulos' &&
        q.get('con_existencias') === 'true' &&
        q.get('precio_desde') === '2000' && q.get('precio_hasta') === '4000',
      );
      expect(consulta).toBeDefined();
    });

    const orden = boton(el, /^Precio$/i);
    orden.click();
    await estable();
    const codigos = () => filas(el).map((fila) => fila.cells[0].textContent?.trim());
    const ascendente = codigos();
    expect(ascendente.length).toBeGreaterThan(1);
    expect(ascendente).not.toContain('ART-000104');
    orden.click();
    await estable();
    expect(codigos()).toEqual([...ascendente].reverse());
  });

  // QA-23: la pantalla solo permite cambiar el origen de la mercancía.
  it.skip('RF-05: valida alta y edición en castellano y admite la coma decimal (T-CAT-H02)', async () => {
    const el = await abrir(MOCK_USERS[1].email);
    const peticiones = vi.spyOn(backend.pedidos, 'handle');
    const nombre = 'Artículo ficticio de catálogo';
    boton(el, /nuevo artículo/i).click();
    await estable();
    const alta = el.querySelector('form')!;
    poner(campo(alta, /nombre/i), nombre);
    poner(campo(alta, /precio de venta/i), '-1');
    poner(campo(alta, /impuesto/i), 'IVA21');
    boton(alta, /guardar/i).click();
    await estable();
    expect(alta.textContent).toMatch(/precio.*(?:cero|negativo|válido)/is);
    peticiones.mockClear();
    poner(campo(alta, /precio de venta/i), '12,50');
    boton(alta, /guardar/i).click();
    await estable();
    expect(peticiones.mock.calls.find(([metodo, ruta]) =>
      metodo === 'POST' && ruta === '/catalogo/articulos',
    )?.[3]).toMatchObject({ nombre, precio_venta: { centimos: 1250, moneda: 'EUR' } });

    const fila = filas(el).find((f) => f.textContent?.includes(nombre))!;
    boton(fila, /editar|modificar/i).click();
    await estable();
    const edicion = el.querySelector('form')!;
    poner(campo(edicion, /precio de venta/i), '15,75');
    boton(edicion, /guardar/i).click();
    await estable();
    expect(peticiones.mock.calls.find(([metodo, ruta]) =>
      metodo === 'PATCH' && ruta.startsWith('/catalogo/articulos/'),
    )?.[3]).toMatchObject({ precio_venta: { centimos: 1575, moneda: 'EUR' } });
  });

  // QA-24: desde la tabla no se puede abrir una ficha con proveedores.
  it.skip('RF-113: muestra los proveedores y el preferente en la ficha (T-CAT-H03)', async () => {
    const manejar = backend.pedidos.handle.bind(backend.pedidos);
    vi.spyOn(backend.pedidos, 'handle').mockImplementation((...args) => {
      if (args[0] !== 'GET' || args[1] !== '/catalogo/articulos/1') return manejar(...args);
      return {
        status: 200,
        body: {
          ...ARTICULOS[0],
          origen_stock: 'almacen_propio',
          proveedores: [{
            proveedor_id: '91',
            codigo: 'PRV-000091',
            razon_social: 'Cerámica Ficticia',
            estado_proveedor: 'alta',
            precio_compra: { centimos: 425, moneda: 'EUR' },
            preferente: true,
          }],
        },
      };
    });
    const el = await abrir(MOCK_USERS[1].email);
    const fila = filas(el).find((f) => f.textContent?.includes('ART-000101'))!;
    boton(fila, /ver ficha|ver artículo/i).click();
    await estable();
    const proveedores = [...el.querySelectorAll<HTMLElement>('section')].find((seccion) =>
      /proveedores/i.test(seccion.querySelector('h2, h3')?.textContent ?? ''),
    );
    const proveedor = [...(proveedores?.querySelectorAll('tbody tr, li') ?? [])]
      .find((f) => f.textContent?.includes('Cerámica Ficticia'));
    expect(proveedor?.textContent).toMatch(/preferente/i);
  });

  it('RNF-05: oculta alta y edición sin permisos de escritura (T-CAT-H05)', async () => {
    const cuenta = MOCK_USERS[2];
    const jefe = backend.ident.userRows([cuenta])[0].roles.find((r) => r.rol === 'JEFE_DEPTO')!;
    const baja = backend.ident.handle(
      'DELETE', '/ident/usuarios/3/roles/' + jefe.id, null, MOCK_USERS[0], [...TODOS_LOS_PERMISOS],
    );
    expect(baja?.status).toBe(204);
    const el = await abrir(cuenta.email);
    expect(filas(el).length).toBeGreaterThan(0);
    expect(el.querySelector('tbody select')).toBeNull();
    expect([...el.querySelectorAll('main button')].map((b) => b.textContent).join(' '))
      .not.toMatch(/nuevo artículo|editar|modificar/i);
  });

  it('RNF-05: habilita el cambio de origen con permiso de edición (T-CAT-H05)', async () => {
    const el = await abrir(MOCK_USERS[1].email);
    const origen = filas(el)[0].querySelector('select')!;
    expect(origen.value).toBe('almacen_propio');
    poner(origen, 'vendedor');
    await estable();
    expect(backend.pedidos.origenStock('1')).toBe('vendedor');
    expect(el.querySelector('main [role="status"]')?.textContent).toContain('ART-000101');
  });
});
