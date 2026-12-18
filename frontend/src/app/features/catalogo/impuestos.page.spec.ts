import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { permittedModules } from '../../core/auth/app-modules';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD, MOCK_USERS } from '../../core/mock/mock-data';
import { TODOS_LOS_PERMISOS } from '../../core/auth/matriz-permisos';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TipoImpuesto, estadoDe, fechaCorta, hoyIso } from './impuestos.api';
import { ImpuestosPage } from './impuestos.page';

/** QA · Tipos de impuesto (PI-104, RF-126). Datos ficticios. */
describe('ImpuestosPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'catalogo/impuestos', component: ImpuestosPage }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(email: string) {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl('/catalogo/impuestos');
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  function boton(el: HTMLElement, texto: string, dentro: Element = el): HTMLButtonElement {
    const b = [...dentro.querySelectorAll('button')].find((x) => x.textContent?.trim().includes(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  function fila(el: HTMLElement, codigo: string): HTMLTableRowElement {
    return [...el.querySelectorAll('tbody tr')].find((r) => r.querySelector('td')?.textContent?.trim() === codigo) as HTMLTableRowElement;
  }

  /**
   * Lucía queda solo como empleada de almacén: ve artículos pero no gestiona impuestos. (El simulado no
   * distingue el «Solo CONT» del jefe de departamento, así que se le quita la jefatura.)
   */
  function soloAlmacen() {
    const backend = TestBed.inject(MockBackend);
    const fila = backend.ident.userRows([MOCK_USERS[2]])[0];
    const jefe = fila.roles.find((r) => r.rol === 'JEFE_DEPTO')!;
    expect(backend.ident.handle('DELETE', `/ident/usuarios/3/roles/${jefe.id}`, null, MOCK_USERS[0], [...TODOS_LOS_PERMISOS])?.status).toBe(204);
  }

  const tipo = (o: Partial<TipoImpuesto>): TipoImpuesto => ({ id: '1', codigo: 'X', nombre: 'X', porcentaje: 1, vigente_desde: '2026-01-01', vigente: false, ...o });

  it('distingue vigente, cerrado y futuro', () => {
    expect(estadoDe(tipo({ vigente: true }), '2026-12-17')).toBe('vigente');
    expect(estadoDe(tipo({ vigente_desde: '2027-01-01' }), '2026-12-17')).toBe('futuro');
    expect(estadoDe(tipo({ vigente_hasta: '2026-06-30' }), '2026-12-17')).toBe('cerrado');
    expect(fechaCorta('2027-01-05')).toBe('05/01/2027');
  });

  it('la opción del menú solo la ve quien gestiona los impuestos', async () => {
    const auth = TestBed.inject(AuthService);
    await firstValueFrom(auth.login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
    expect(permittedModules(auth.user()).some((m) => m.id === 'impuestos')).toBe(true);
    await firstValueFrom(auth.logout());
    soloAlmacen();
    await firstValueFrom(auth.login({ email: 'lucia.moreno@amason.es', password: MOCK_PASSWORD }));
    expect(permittedModules(auth.user()).some((m) => m.id === 'impuestos')).toBe(false);
  });

  it('sin permiso de gestión la tabla es de solo lectura', async () => {
    soloAlmacen();
    const el = await abrir('lucia.moreno@amason.es');
    expect(el.querySelectorAll('tbody tr').length).toBe(4);
    expect(el.querySelector('tbody button')).toBeNull();
    expect(el.textContent).not.toContain('Nuevo tipo');
    expect(el.textContent).toContain('Solo Administración y Contabilidad');
  });

  it('PI-104: da de alta un tipo y avisa si el código ya existe (T-CAT-H04)', async () => {
    const el = await abrir('ernesto.cazzo@amason.es');
    boton(el, 'Nuevo tipo').click();
    await estable();
    const inputs = el.querySelectorAll<HTMLInputElement>('form.alta input');
    const poner = (i: number, v: string) => {
      inputs[i].value = v;
      inputs[i].dispatchEvent(new Event('input'));
    };
    poner(0, 'iva21');
    poner(1, 'Otro IVA');
    poner(2, '21');
    await estable();
    boton(el, 'Guardar', el.querySelector('form.alta')!).click();
    await estable();
    expect(el.querySelector('form.alta .err')?.textContent).toContain('Ya existe');

    poner(0, 'iva5');
    poner(2, '5,5');
    await estable();
    boton(el, 'Guardar', el.querySelector('form.alta')!).click();
    await estable();
    expect(el.querySelector('form.alta')).toBeNull();
    expect(fila(el, 'IVA5')?.textContent).toContain('5,5 %');
  });

  it('PI-104: modifica el nombre y cierra la vigencia (T-CAT-H04)', async () => {
    const backend = TestBed.inject(MockBackend);
    const espia = vi.spyOn(backend.impuestos, 'handle');
    const el = await abrir('ernesto.cazzo@amason.es');

    boton(el, 'Modificar', fila(el, 'IVA10')).click();
    await estable();
    const nombre = el.querySelector<HTMLInputElement>('tr.editando input[type="text"]')!;
    nombre.value = 'IVA reducido (hostelería)';
    nombre.dispatchEvent(new Event('input'));
    await estable();
    boton(el, 'Guardar', el.querySelector('tr.editando')!).click();
    await estable();
    const patch = espia.mock.calls.find((c) => c[0] === 'PATCH');
    expect(patch?.[3]).toEqual({ nombre: 'IVA reducido (hostelería)' });

    boton(el, 'Cerrar hoy', fila(el, 'IVA4')).click();
    await estable();
    const [a, m, d] = hoyIso().split('-');
    expect(fila(el, 'IVA4').textContent).toContain(`${d}/${m}/${a}`);
    expect(() => boton(el, 'Cerrar hoy', fila(el, 'IVA4'))).toThrow();
  });

  it('PI-104: conserva un tipo en uso al cerrar su vigencia (T-CAT-H04)', async () => {
    const backend = TestBed.inject(MockBackend);
    // Los artículos simulados usan IVA_GENERAL. Se da de alta ese tipo en el mismo backend.
    const codigo = 'IVA_GENERAL';
    const tipo = backend.impuestos.handle(
      'POST',
      '/catalogo/impuestos',
      new URLSearchParams(),
      { codigo, nombre: 'IVA general ficticio', porcentaje: 21, vigente_desde: '2020-01-01' },
      ['catalogo.impuestos_gestionar'],
    );
    expect(tipo?.status).toBe(201);
    const catalogo = backend.pedidos.handle(
      'GET', '/catalogo/articulos', new URLSearchParams(), null, ['catalogo.articulos_ver'], '2',
    );
    expect(catalogo?.body).toMatchObject({
      datos: expect.arrayContaining([expect.objectContaining({ impuesto: codigo })]),
    });

    const peticiones = vi.spyOn(backend.impuestos, 'handle');
    const el = await abrir(MOCK_USERS[1].email);
    const acciones = () => [...fila(el, codigo).querySelectorAll('button')]
      .map((b) => b.textContent).join(' ');
    expect(acciones()).not.toMatch(/borrar|eliminar/i);
    boton(el, 'Cerrar hoy', fila(el, codigo)).click();
    await estable();
    expect(fila(el, codigo).textContent).toContain('IVA general ficticio');
    expect(fila(el, codigo).textContent).toContain(fechaCorta(hoyIso()));
    expect(acciones()).not.toMatch(/borrar|eliminar/i);
    expect(peticiones.mock.calls.some(([metodo]) => metodo === 'DELETE')).toBe(false);
  });

  it('el simulado rechaza un PATCH vacío y un porcentaje con tres decimales', () => {
    const imp = TestBed.inject(MockBackend).impuestos;
    const g = ['catalogo.impuestos_gestionar'];
    expect(imp.handle('PATCH', '/catalogo/impuestos/1', new URLSearchParams(), {}, g)?.status).toBe(422);
    expect(imp.handle('POST', '/catalogo/impuestos', new URLSearchParams(), { codigo: 'A', nombre: 'A', porcentaje: 1.234, vigente_desde: '2027-01-01' }, g)?.status).toBe(422);
    expect(imp.handle('POST', '/catalogo/impuestos', new URLSearchParams(), { codigo: 'A', nombre: 'A', porcentaje: 1, vigente_desde: '2027-01-01' }, ['catalogo.articulos_ver'])?.status).toBe(403);
  });
});
