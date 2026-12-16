import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { DocsPage, conVersion } from './docs.page';

/** QA · Gestión documental: carpetas, ficha con versiones y papelera según permisos (RF-02, RF-102, RF-108). */
describe('DocsPage (QA)', () => {
  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [DocsPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function montar(email: string) {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    const fixture = TestBed.createComponent(DocsPage);
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
    return { fixture, el: fixture.nativeElement as HTMLElement };
  }

  async function estable(fixture: { detectChanges(): void; whenStable(): Promise<unknown> }) {
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
  }

  it('el jefe de almacén ve las carpetas de todos y solo crea carpetas raíz en el suyo', async () => {
    const { fixture, el } = await montar('lucia.moreno@amason.es');
    expect(el.querySelectorAll('.folder').length).toBe(6);
    // Solo puede mandar a la papelera la carpeta de su departamento.
    expect(el.querySelectorAll('.folder .icon-btn').length).toBe(1);
    const nueva = [...el.querySelectorAll<HTMLButtonElement>('nav.crumbs button')].find((b) => b.textContent?.includes('Nueva carpeta'))!;
    nueva.click();
    await estable(fixture);
    const opciones = [...el.querySelectorAll<HTMLOptionElement>('form select option')].map((o) => o.value);
    expect(opciones).toEqual(['ALM']);
  });

  it('abre una carpeta, enseña sus documentos y la ficha con las versiones', async () => {
    const { fixture, el } = await montar('lucia.moreno@amason.es');
    const almacen = [...el.querySelectorAll<HTMLButtonElement>('.folder .open')].find((b) => b.textContent?.includes('Almacén'))!;
    almacen.click();
    await estable(fixture);
    const inventarios = [...el.querySelectorAll<HTMLButtonElement>('.folder .open')].find((b) => b.textContent?.includes('Inventarios'))!;
    inventarios.click();
    await estable(fixture);
    expect(el.querySelector('nav.crumbs')?.textContent).toContain('Inventarios');
    const filas = el.querySelectorAll('tbody tr');
    expect(filas.length).toBe(1);
    (filas[0] as HTMLElement).click();
    await estable(fixture);
    expect(el.querySelector('.drawer h2')?.textContent).toContain('Inventario diciembre 2026.xlsx');
    expect(el.querySelectorAll('.versions li').length).toBe(3);
    expect(el.querySelector('.upload-version')).not.toBeNull();
  });

  it('la papelera deja recuperar y, a quien puede, eliminar para siempre', async () => {
    const { fixture, el } = await montar('lucia.moreno@amason.es');
    const papelera = [...el.querySelectorAll<HTMLButtonElement>('header button')].find((b) => b.textContent?.includes('Papelera'))!;
    papelera.click();
    await estable(fixture);
    expect(el.querySelector('h1')?.textContent).toContain('Papelera');
    expect(el.querySelector('tbody')?.textContent).toContain('Inventario noviembre');
    const recuperar = [...el.querySelectorAll<HTMLButtonElement>('tbody button')].find((b) => b.textContent?.includes('Recuperar'))!;
    expect(el.querySelector('tbody .icon-btn.danger')).not.toBeNull();
    recuperar.click();
    await estable(fixture);
    expect(el.querySelector('[role="status"]')?.textContent).toContain('recuperado');
    expect(el.textContent).toContain('La papelera está vacía');
  });

  async function hasta(fixture: { detectChanges(): void; whenStable(): Promise<unknown> }, cond: () => boolean) {
    for (let i = 0; i < 50 && !cond(); i++) {
      await new Promise((r) => setTimeout(r, 10));
      await estable(fixture);
    }
    expect(cond()).toBe(true);
  }

  async function abrirInventarios(fixture: Parameters<typeof estable>[0], el: HTMLElement) {
    for (const nombre of ['Almacén', 'Inventarios']) {
      [...el.querySelectorAll<HTMLButtonElement>('.folder .open')].find((b) => b.textContent?.includes(nombre))!.click();
      await estable(fixture);
    }
  }

  it('enseña un Excel dentro de la app y guarda lo editado como versión nueva (PI-92)', async () => {
    const { fixture, el } = await montar('lucia.moreno@amason.es');
    await abrirInventarios(fixture, el);
    el.querySelector<HTMLButtonElement>('tbody button[title="Ver"]')!.click();
    await hasta(fixture, () => !!el.querySelector('app-docs-visor table.grid'));
    const celdas = [...el.querySelectorAll<HTMLElement>('app-docs-visor td')];
    expect(celdas.some((c) => c.textContent?.includes('Caja de cartón 40x30'))).toBe(true);
    [...el.querySelectorAll<HTMLButtonElement>('app-docs-visor header button')].find((b) => b.textContent?.includes('Editar'))!.click();
    await estable(fixture);
    // D2: unidades de la primera fila
    const d2 = el.querySelectorAll<HTMLElement>('app-docs-visor tbody tr')[1].querySelectorAll('td')[3];
    d2.click();
    await estable(fixture);
    const barra = el.querySelector<HTMLInputElement>('app-docs-visor input.formula')!;
    barra.value = '999';
    barra.dispatchEvent(new Event('input'));
    await estable(fixture);
    expect(el.querySelector('app-docs-visor td.cambio')?.textContent).toContain('999');
    [...el.querySelectorAll<HTMLButtonElement>('app-docs-visor header button')].find((b) => b.textContent?.includes('Guardar'))!.click();
    await hasta(fixture, () => !!el.querySelector('app-docs-visor .v-ok'));
    expect(el.querySelector('app-docs-visor .v-ok')?.textContent).toContain('versión 4');
    expect(el.querySelector('tbody')?.textContent).toContain('v4');
  });

  it('quien solo consulta otro departamento ve el documento pero no lo edita', async () => {
    const { fixture, el } = await montar('lucia.moreno@amason.es');
    [...el.querySelectorAll<HTMLButtonElement>('.folder .open')].find((b) => b.textContent?.includes('Ventas'))!.click();
    await estable(fixture);
    el.querySelector<HTMLButtonElement>('tbody button[title="Ver"]')!.click();
    await hasta(fixture, () => !!el.querySelector('app-docs-visor table.grid'));
    const botones = [...el.querySelectorAll<HTMLButtonElement>('app-docs-visor header button')].map((b) => b.textContent ?? '');
    expect(botones.some((t) => t.includes('Editar'))).toBe(false);
  });

  it('sube los ficheros soltados en la carpeta, y como versión nueva si ya hay uno con ese nombre', async () => {
    const { fixture, el } = await montar('lucia.moreno@amason.es');
    await abrirInventarios(fixture, el);
    const main = el.querySelector('main')!;
    const ficheros = [new File(['nuevo'], 'Recuento pasillo D.csv', { type: 'text/csv' }), new File(['otra'], 'inventario diciembre 2026.xlsx')];
    const evento = (tipo: string) => {
      const e = new Event(tipo, { bubbles: true, cancelable: true }) as DragEvent;
      Object.defineProperty(e, 'dataTransfer', { value: { types: ['Files'], items: [], files: ficheros, dropEffect: 'none' } });
      return e;
    };
    main.dispatchEvent(evento('dragenter'));
    await estable(fixture);
    expect(el.querySelector('.drop-over')?.textContent).toContain('Inventarios');
    main.dispatchEvent(evento('drop'));
    await hasta(fixture, () => !!el.querySelector('[role="status"]')?.textContent?.includes('subido'));
    expect(el.querySelector('[role="status"]')?.textContent).toContain('1 documento subido y 1 versión nueva');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    expect(el.querySelector('tbody')?.textContent).toContain('v4');
  });

  it('pone la versión en el nombre al descargar una anterior', () => {
    expect(conVersion('Contrato.docx', 2)).toBe('Contrato (v2).docx');
    expect(conVersion('LEEME', 3)).toBe('LEEME (v3)');
  });
});
