import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../../core/api/provide-api';
import { AuthService } from '../../../core/auth/auth.service';
import { MockBackend } from '../../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../../core/mock/mock-data';
import { MOCK_SETUP } from '../../../core/mock/mock-setup';
import { MisProductosPage } from './mis-productos.page';
import { aCentimos } from './productos.api';
import { ProductosRevisionPage } from './productos-revision.page';

/** QA · El cliente propone productos y administración los publica o los rechaza (RF-146). */
describe('Productos de clientes (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'mis-productos', component: MisProductosPage },
          { path: 'marketplace/productos', component: ProductosRevisionPage },
        ]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(email: string, url: string) {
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

  function escribir(el: HTMLElement, id: string, valor: string) {
    const input = el.querySelector<HTMLInputElement | HTMLTextAreaElement>(`#${id}`)!;
    input.value = valor;
    input.dispatchEvent(new Event('input'));
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  it('entiende los precios escritos a mano', () => {
    expect(aCentimos('12,50')).toBe(1250);
    expect(aCentimos('12.5 €')).toBe(1250);
    expect(aCentimos('7')).toBe(700);
    expect(aCentimos('doce')).toBeNull();
    expect(aCentimos('1,234')).toBeNull();
  });

  it('el cliente rellena la ficha y queda pendiente de revisión', async () => {
    const el = await abrir('cliente@ejemplo.test', '/mis-productos');
    expect(el.querySelector('h1')?.textContent).toContain('Mis productos');
    expect(el.querySelectorAll('tbody tr').length).toBe(1);
    boton(el, 'Proponer un producto').click();
    await estable();
    escribir(el, 'mp-nombre', 'Jarra de barro');
    escribir(el, 'mp-desc', 'Jarra de un litro');
    escribir(el, 'mp-precio', 'doce');
    boton(el, 'Enviar a revisión').click();
    await estable();
    expect(el.querySelector('.error')?.textContent).toContain('12,50');
    escribir(el, 'mp-precio', '9,90');
    boton(el, 'Enviar a revisión').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('Producto enviado');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    expect(el.querySelector('tbody')?.textContent).toContain('Jarra de barro');
    expect(el.querySelector('tbody')?.textContent).toContain('Pendiente de revisión');
  });

  it('administración rechaza con motivo y publica con impuesto', async () => {
    const el = await abrir('ernesto.cazzo@amason.es', '/marketplace/productos');
    expect(el.querySelector('h1')?.textContent).toContain('Productos de clientes');
    (el.querySelector('button[aria-label="Abrir Cuenco de cerámica pintado a mano"]') as HTMLButtonElement).click();
    await estable();
    boton(el, 'Rechazar').click();
    await estable();
    expect(el.querySelector('.error')?.textContent).toContain('motivo');
    escribir(el, 'pr-precio', '18');
    boton(el, 'Publicar').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('Publicado');
    expect(el.querySelector('.notice')?.textContent).toContain('ART-');
    expect(el.querySelectorAll('tbody tr').length).toBe(0);
  });
});
