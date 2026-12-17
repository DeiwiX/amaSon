import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { permissionGuard, authGuard } from '../../core/auth/auth.guard';
import { AuthService } from '../../core/auth/auth.service';
import { APP_MODULES, permittedModules } from '../../core/auth/app-modules';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { normalizarValor } from '../../core/mock/mock-parametros';
import { Parametro } from './configuracion.api';
import { mensajeSinCampo } from '../../core/api/api-error';
import { ConfiguracionPage, agrupar, valorParaEnviar } from './configuracion.page';

/** QA · Configuración: parámetros del sistema, solo el superadministrador (§8.1 regla 7, P-07). */
describe('ConfiguracionPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'configuracion', component: ConfiguracionPage, canActivate: [authGuard, permissionGuard], data: { permission: 'ident.parametros_gestionar' } },
          { path: '**', children: [] },
        ]),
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
    await harness.navigateByUrl('/configuracion');
    await estable();
    return harness.routeNativeElement as HTMLElement | null;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  function fila(el: HTMLElement, clave: string): HTMLTableRowElement {
    const tr = [...el.querySelectorAll('tbody tr')].find((r) => r.querySelector(`[aria-label="${clave}"]`));
    if (!tr) throw new Error(`No hay fila para ${clave}`);
    return tr as HTMLTableRowElement;
  }

  const p = (clave: string, tipo: Parametro['tipo'] = 'entero'): Parametro => ({ clave, valor: '1', tipo });

  it('agrupa por prefijo con su título y ordena por clave', () => {
    const g = agrupar([p('docs.b'), p('stock.minimo_defecto'), p('docs.a'), p('raro.x')]);
    expect(g.map((x) => x.titulo)).toEqual(['Almacén', 'Documentos', 'raro']);
    expect(g[1].parametros.map((x) => x.clave)).toEqual(['docs.a', 'docs.b']);
  });

  it('los decimales se envían con punto aunque se escriban con coma', () => {
    expect(valorParaEnviar(p('correo.umbral_spam', 'decimal'), ' 4,5 ')).toBe('4.5');
    expect(valorParaEnviar(p('docs.papelera_dias'), ' 9 ')).toBe('9');
  });

  it('quita el prefijo técnico del mensaje del servidor', () => {
    expect(mensajeSinCampo('dato no válido en «valor»: debe ser un número entero')).toBe('Debe ser un número entero.');
    expect(mensajeSinCampo('Otra cosa')).toBe('Otra cosa');
  });

  it('el simulado valida como el servidor', () => {
    expect(normalizarValor('entero', ' 0365 ')).toEqual({ ok: '365' });
    expect('error' in normalizarValor('entero', '3.5')).toBe(true);
    expect('error' in normalizarValor('decimal', '4,0')).toBe(true);
    expect(normalizarValor('booleano', 'true')).toEqual({ ok: 'true' });
    expect('error' in normalizarValor('texto', '  ')).toBe(true);
  });

  it('solo el superadministrador tiene la opción en el menú', async () => {
    const auth = TestBed.inject(AuthService);
    expect(APP_MODULES.find((m) => m.id === 'configuracion')?.route).toBe('/configuracion');
    await firstValueFrom(auth.login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
    expect(permittedModules(auth.user()).some((m) => m.id === 'configuracion')).toBe(false);
  });

  it('el administrador no entra (P-07) y el servidor simulado responde 403', async () => {
    const el = await abrir('ernesto.cazzo@amason.es');
    expect(el?.querySelector('h1')?.textContent ?? '').not.toContain('Configuración');
    expect(TestBed.inject(MockBackend).parametros.handle('GET', '/ident/parametros', null, ['ident.usuarios_ver'])?.status).toBe(403);
  });

  it('el superadministrador cambia un parámetro y ve el valor que devuelve el servidor', async () => {
    const el = (await abrir('irene.vidal@amason.es'))!;
    expect(el.querySelector('h1')?.textContent).toContain('Configuración');
    expect([...el.querySelectorAll('h2')].map((h) => h.textContent?.trim())).toContain('Documentos');

    const tr = fila(el, 'docs.papelera_dias');
    const guardar = () => [...tr.querySelectorAll('button')].find((b) => b.textContent?.includes('Guardar'))!;
    expect(guardar().disabled).toBe(true);
    const input = tr.querySelector('input')!;
    input.value = '010';
    input.dispatchEvent(new Event('input'));
    await estable();
    expect(guardar().disabled).toBe(false);
    guardar().click();
    await estable();
    expect((fila(el, 'docs.papelera_dias').querySelector('input') as HTMLInputElement).value).toBe('10');
    expect(el.querySelector('.ok')?.textContent).toContain('docs.papelera_dias');
  });

  it('un 422 se queda en la fila sin perder lo escrito', async () => {
    const el = (await abrir('irene.vidal@amason.es'))!;
    const tr = fila(el, 'correo.umbral_spam');
    const input = tr.querySelector('input')!;
    input.value = 'mucho';
    input.dispatchEvent(new Event('input'));
    await estable();
    [...tr.querySelectorAll('button')].find((b) => b.textContent?.includes('Guardar'))!.click();
    await estable();
    const despues = fila(el, 'correo.umbral_spam');
    expect(despues.querySelector('.err')?.textContent).toContain('punto decimal');
    expect((despues.querySelector('input') as HTMLInputElement).value).toBe('mucho');
  });

  it('moneda e idioma se ven pero no se cambian mientras PI-113 siga pendiente', async () => {
    const el = (await abrir('irene.vidal@amason.es'))!;
    for (const clave of ['moneda.defecto', 'contenidos.idioma_defecto']) {
      const tr = fila(el, clave);
      expect((tr.querySelector('input') as HTMLInputElement).disabled).toBe(true);
      expect(tr.querySelector('button')).toBeNull();
      expect(tr.textContent).toContain('PI-113');
    }
  });
});
