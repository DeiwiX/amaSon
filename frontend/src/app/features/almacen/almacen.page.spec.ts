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
    expect(pestanas).toEqual(['Existencias', 'Movimientos', 'Alertas', 'Almacenes']);
    expect(el.querySelector('.cuenta')?.textContent?.trim()).toBe('2');
    expect(el.querySelectorAll('tbody tr').length).toBe(6);
    expect(el.querySelectorAll('.st.bajo').length).toBe(2);
    // Con un solo almacén no sale la columna ni el filtro de almacén.
    expect([...el.querySelectorAll('th')].some((th) => th.textContent?.trim() === 'Almacén')).toBe(false);
    expect(filaDe(el, 'ART-000106').textContent).toContain('10');
  });

  it('RF-31: combina filtros de existencias y marca el bajo mínimo (T-ALM-H01)', async () => {
    const el = await abrir('/almacen?buscar=escritorio');
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    expect(filaDe(el, 'ART-000103').querySelector('.st.ok-st')).toBeTruthy();
    el.querySelector<HTMLInputElement>('.check input')!.click();
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(0);
    boton(el, 'Quitar filtros').click();
    await estable();
    el.querySelector<HTMLInputElement>('.check input')!.click();
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    expect(el.querySelectorAll('tbody .st.bajo').length).toBe(2);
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

  it('RF-31: valida y registra el movimiento (T-ALM-H02)', async () => {
    const el = await abrir();
    filaDe(el, 'ART-000103').click();
    await estable();
    await registrar(el, 'inventario', '95');
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('no se ha apuntado nada');
    await registrar(el, 'salida', '96');
    expect(el.querySelector('.ficha .error')?.textContent).toContain('hay 95');
    await registrar(el, 'salida', '1,5');
    expect(el.querySelector('#alm-f-cantidad')?.closest('.field')?.classList).toContain('invalid');
    await registrar(el, 'salida', '2');
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('Ahora hay 93 unidades');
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

  it('RF-117: lista las alertas y permite atender una (T-ALM-H03)', async () => {
    const el = await abrir('/almacen?pestana=alertas');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    const atender = boton(el, 'Marcar como atendida');
    const articulo = atender.closest('tr')?.querySelector('.mono')?.textContent?.trim() ?? '';
    expect(articulo).toMatch(/^ART-/);
    atender.click();
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    expect(el.querySelector('.cuenta')?.textContent?.trim()).toBe('1');
    const estado = el.querySelector<HTMLSelectElement>('.filters select')!;
    estado.value = 'atendida';
    estado.dispatchEvent(new Event('change'));
    await estable();
    expect(filaDe(el, articulo).querySelector('.st.ok-st')).toBeTruthy();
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

  it('registra el movimiento en una ubicación del almacén (PI-18)', async () => {
    const el = await abrir();
    filaDe(el, 'ART-000102').click();
    await estable();
    const opciones = [...el.querySelectorAll<HTMLOptionElement>('#alm-f-ubicacion option')].map((o) => o.textContent?.trim());
    expect(opciones).toContain('A-01-02 · Artículos');
    escribir(el, 'alm-f-ubicacion', '2', 'change');
    await registrar(el, 'entrada', '5');
    expect(el.querySelector('.ficha .ok')?.textContent).toContain('Ahora hay 123 unidades');
  });

  it('da de alta un almacén y le añade una ubicación (RF-30)', async () => {
    const el = await abrir('/almacen?pestana=almacenes');
    expect(el.querySelectorAll('app-almacenes-gestion tbody tr').length).toBe(1);
    boton(el, 'Nuevo almacén').click();
    await estable();
    escribir(el, 'alm-a-codigo', 'alm-02');
    escribir(el, 'alm-a-nombre', 'Nave de Sevilla');
    escribir(el, 'alm-a-linea1', 'Calle Falsa 2');
    escribir(el, 'alm-a-cp', '41001');
    escribir(el, 'alm-a-localidad', 'Sevilla');
    escribir(el, 'alm-a-provincia', 'Sevilla');
    boton(el, 'Dar de alta').click();
    await estable();
    expect(el.querySelector('app-almacenes-gestion .ok')?.textContent).toContain('ALM-02 dado de alta');
    const fila = filaDe(el, 'ALM-02');
    (fila.querySelector('button') as HTMLButtonElement).click();
    await estable();
    escribir(el, 'alm-u-codigo', 'a-01-01');
    await estable();
    boton(el, 'Añadir').click();
    await estable();
    expect(el.querySelector('app-almacenes-gestion .ok')?.textContent).toContain('A-01-01 añadida');
    expect(el.querySelector('table.ubicaciones')?.textContent).toContain('A-01-01');
  });

  it('explica por qué no se da de baja un almacén con existencias', async () => {
    const el = await abrir('/almacen?pestana=almacenes');
    (filaDe(el, 'ALM-01').querySelector('button') as HTMLButtonElement).click();
    await estable();
    expect(el.querySelector('.dir')?.textContent).toContain('Málaga');
    escribir(el, 'alm-a-motivo', 'Cierre');
    await estable();
    boton(el, 'Dar de baja').click();
    await estable();
    expect(el.querySelector('app-almacenes-gestion .error')?.textContent).toContain('sácalas o muévelas');
    boton(el, 'Borrar').click();
    await estable();
    expect(el.querySelector('app-almacenes-gestion .error')?.textContent).toContain('cambia su uso');
  });

  it('pinta la variación con su signo', () => {
    expect(conSigno(variacionDe({ cantidad: -3 }))).toBe('−3');
    expect(conSigno(variacionDe({ cantidad: 8 }))).toBe('+8');
  });
});
