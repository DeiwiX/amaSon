import { HttpClient } from '@angular/common/http';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { Observable, firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { AuditoriaApi } from './auditoria.api';
import { AuditoriaPage, hastaEfectivo } from './auditoria.page';

/** QA · Auditoría por empleado: filtros combinados, solo administración y apunte de cada consulta (RF-106, PI-94, P-05, P-11). */
describe('AuditoriaPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'auditoria', component: AuditoriaPage }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function entrar(email: string) {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
  }

  async function abrir(url: string, email = 'ernesto.cazzo@amason.es') {
    await entrar(email);
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl(url, AuditoriaPage);
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    for (let i = 0; i < 3; i++) {
      harness.detectChanges();
      await harness.fixture.whenStable();
      await new Promise((r) => setTimeout(r, 0));
    }
    harness.detectChanges();
  }

  function elegir(el: HTMLElement, id: string, valor: string) {
    const s = el.querySelector<HTMLSelectElement | HTMLInputElement>(`#${id}`)!;
    s.value = valor;
    s.dispatchEvent(new Event('change'));
  }

  const autores = (el: HTMLElement) => [...el.querySelectorAll('tbody tr:not(.detail) td:nth-child(2)')].map((td) => td.textContent ?? '');

  it('administración ve la actividad de todos y filtra por un empleado', async () => {
    const el = await abrir('/auditoria');
    const todos = autores(el);
    expect(todos.some((a) => a.includes('Lucía Moreno'))).toBe(true);
    expect(todos.some((a) => a.includes('Sergio Pardo'))).toBe(true);

    elegir(el, 'a-usuario', '3');
    await estable();
    const deLucia = autores(el);
    expect(deLucia.length).toBeGreaterThan(0);
    expect(deLucia.every((a) => a.includes('Lucía Moreno'))).toBe(true);
    expect(el.querySelector('h1')?.textContent).toContain('Lucía Moreno');
  });

  it('exporta a CSV y PDF con los filtros, y la descarga queda apuntada (hoja del cliente, 21 dic)', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const api = TestBed.inject(AuditoriaApi);
    const csv = await firstValueFrom(api.exportar({ resultado: 'denegado' }, 'csv'));
    // Con BOM para que Excel lo abra en UTF-8 (Blob.text() lo quita al leer).
    expect([...new Uint8Array(await csv.arrayBuffer()).slice(0, 3)]).toEqual([0xef, 0xbb, 0xbf]);
    const texto = await csv.text();
    expect(texto).toContain('id;momento_utc;usuario_id;usuario;modulo;accion');
    expect(texto.split('\r\n').slice(1).filter(Boolean).every((l) => l.split(';')[9] === 'denegado')).toBe(true);
    const pdf = await firstValueFrom(api.exportar({}, 'pdf'));
    expect(pdf.type).toBe('application/pdf');
    expect((await pdf.text()).startsWith('%PDF-')).toBe(true);
    const descargas = await firstValueFrom(api.consultar({ accion: 'descarga', modulo: 'ident' }));
    expect(descargas.datos.length).toBeGreaterThanOrEqual(2);
  });

  it('filtra por tipo de acción y por resultado', async () => {
    const el = await abrir('/auditoria');
    elegir(el, 'a-accion', 'inicio_sesion');
    await estable();
    const acciones = [...el.querySelectorAll('tbody tr td:nth-child(3) strong')].map((s) => s.textContent);
    expect(acciones.length).toBeGreaterThan(0);
    expect(acciones.every((a) => a === 'Inicio de sesión')).toBe(true);

    elegir(el, 'a-accion', '');
    elegir(el, 'a-resultado', 'denegado');
    await estable();
    const resultados = [...el.querySelectorAll('tbody .st')].map((s) => s.textContent);
    expect(resultados.length).toBeGreaterThan(0);
    expect(resultados.every((r) => r === 'Denegado')).toBe(true);
  });

  it('abre ya filtrada con ?usuario= y el botón del autor filtra por esa persona', async () => {
    const el = await abrir('/auditoria?usuario=4');
    expect(autores(el).every((a) => a.includes('Sergio Pardo'))).toBe(true);

    elegir(el, 'a-usuario', '');
    await estable();
    const boton = [...el.querySelectorAll<HTMLButtonElement>('button.link')].find((b) => b.textContent?.includes('Nerea Castro'))!;
    boton.click();
    await estable();
    expect(autores(el).every((a) => a.includes('Nerea Castro'))).toBe(true);
  });

  it('el detalle enseña los valores de antes y después', async () => {
    const el = await abrir('/auditoria?usuario=3');
    elegir(el, 'a-accion', 'alta');
    elegir(el, 'a-modulo', 'almacen');
    await estable();
    el.querySelector<HTMLButtonElement>('button[aria-label^="Detalle"]')!.click();
    await estable();
    const detalle = el.querySelector('tr.detail')?.textContent ?? '';
    expect(detalle).toContain('ART-0042');
    expect(detalle).toContain('almacen_movimiento');
  });

  it('solo administración ve y exporta la auditoría; un jefe recibe 403 (P-11 cambiada, 21 dic)', async () => {
    await entrar('lucia.moreno@amason.es');
    const api = TestBed.inject(AuditoriaApi);
    const peticiones: Observable<unknown>[] = [api.consultar({ tam: 200 }), api.consultar({ departamento: 'ALM' }), api.exportar({}, 'csv')];
    for (const peticion of peticiones) {
      const err = await firstValueFrom(peticion).then(() => null, (e) => e);
      expect(err?.status).toBe(403);
    }
  });

  it('filtra por tipo combinado con resultado: sesiones, correo, FTP y «Fallido»', async () => {
    const el = await abrir('/auditoria');
    const acciones = () => [...el.querySelectorAll('tbody tr:not(.detail) td:nth-child(3) strong')].map((s) => s.textContent ?? '');
    const modulos = () => [...el.querySelectorAll('tbody tr:not(.detail) td:nth-child(3) .sub')].map((s) => s.textContent ?? '');

    elegir(el, 'a-tipo', 'sesion');
    await estable();
    expect(acciones().length).toBeGreaterThan(0);
    expect(acciones().every((a) => ['Inicio de sesión', 'Inicio de sesión fallido', 'Cierre de sesión'].includes(a))).toBe(true);
    expect(acciones()).toContain('Cierre de sesión');

    elegir(el, 'a-tipo', 'correo');
    await estable();
    expect(acciones()).toContain('Correo enviado');
    expect(acciones()).toContain('Correo recibido');

    elegir(el, 'a-tipo', 'ftp');
    await estable();
    expect(acciones().length).toBeGreaterThanOrEqual(3);
    expect(modulos().every((m) => m === 'SFTP' || m === 'Identidad y acceso')).toBe(true);

    elegir(el, 'a-resultado', 'fallido');
    await estable();
    const resultados = [...el.querySelectorAll('tbody .st')].map((s) => s.textContent);
    expect(resultados).toEqual(['Denegado']);
    expect(el.textContent).toContain('Fichero por SFTP');

    const filtrado = await firstValueFrom(TestBed.inject(AuditoriaApi).exportar({ tipo: 'ftp', resultado: 'fallido' }, 'csv'));
    const lineas = (await filtrado.text()).split('\r\n').slice(1).filter(Boolean);
    expect(lineas.length).toBe(1);
    expect(lineas[0]).toContain('sftp');

    const err = await firstValueFrom(TestBed.inject(AuditoriaApi).consultar({ tipo: 'otra' })).then(() => null, (e) => e);
    expect(err?.status).toBe(422);
  });

  it('cada consulta y cada cambio quedan apuntados; sin permiso, se deniega', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const api = TestBed.inject(AuditoriaApi);
    await firstValueFrom(api.consultar({ usuario: '3' }));
    await firstValueFrom(TestBed.inject(HttpClient).post('/api/v1/ident/roles', { codigo: 'AUDITOR', nombre: 'Auditor interno' }));
    const mias = await firstValueFrom(api.consultar({ usuario: '2', tam: 200 }));
    expect(mias.datos.some((a) => a.entidad === 'nucleo_auditoria' && a.accion === 'consulta' && a.despues?.['usuario'] === '3')).toBe(true);
    expect(mias.datos.some((a) => a.accion === 'inicio_sesion')).toBe(true);
    expect(mias.datos.some((a) => a.modulo === 'ident' && a.accion === 'alta' && a.entidad === 'ident_roles')).toBe(true);

    await firstValueFrom(TestBed.inject(AuthService).logout());
    await entrar('sergio.pardo@amason.es');
    const err = await firstValueFrom(api.consultar({})).then(() => null, (e) => e);
    expect(err?.status).toBe(403);
  });

  it('apunta las lecturas denegadas, las fichas abiertas y el cierre de sesión (PI-94)', async () => {
    const http = TestBed.inject(HttpClient);
    const auth = TestBed.inject(AuthService);
    await entrar('sergio.pardo@amason.es');
    const err = await firstValueFrom(http.get('/api/v1/terceros/clientes')).then(() => null, (e) => e);
    expect(err?.status).toBe(403);
    await firstValueFrom(auth.logout());

    await entrar('ernesto.cazzo@amason.es');
    await firstValueFrom(http.get('/api/v1/terceros/clientes/1'));
    const api = TestBed.inject(AuditoriaApi);
    const sergio = await firstValueFrom(api.consultar({ usuario: '4', tam: 200 }));
    expect(sergio.datos.some((a) => a.accion === 'consulta' && a.resultado === 'denegado' && a.entidad === '/terceros/clientes')).toBe(true);
    expect(sergio.datos.some((a) => a.accion === 'cierre_sesion')).toBe(true);
    const ernesto = await firstValueFrom(api.consultar({ usuario: '2', tam: 200 }));
    expect(ernesto.datos.some((a) => a.accion === 'consulta' && a.entidad === 'terceros_cliente' && a.entidadId === '1')).toBe(true);

    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl('/auditoria?usuario=4', AuditoriaPage);
    await estable();
    const texto = (harness.routeNativeElement as HTMLElement).textContent ?? '';
    expect(texto).toContain('Cierre de sesión');
    expect(texto).toContain('Consulta de /terceros/clientes');
  });

  it('fija «hasta» al empezar la búsqueda para que las páginas no se muevan', () => {
    const corte = '2026-12-14T21:30:00.000Z';
    expect(hastaEfectivo('', corte)).toBe(corte);
    expect(hastaEfectivo('2026-12-10', corte)).toBe('2026-12-10');
    expect(hastaEfectivo('2026-12-14', corte)).toBe(corte);
    expect(hastaEfectivo('2027-01-01', corte)).toBe(corte);
  });
});
