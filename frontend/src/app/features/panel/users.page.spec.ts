import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { UsersPage } from './users.page';

/** QA · Usuarios y roles: listado, filtro y tabla de roles según permisos (RF-11, RF-14, RNF-01). */
describe('UsersPage (QA)', () => {
  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [UsersPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'irene.vidal@amason.es', password: MOCK_PASSWORD }));
  });

  async function montar() {
    const fixture = TestBed.createComponent(UsersPage);
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
    return { fixture, el: fixture.nativeElement as HTMLElement };
  }

  it('lista las cuentas y los roles al superadministrador', async () => {
    const { el } = await montar();
    expect(el.querySelectorAll('tbody tr').length).toBeGreaterThan(1);
    expect(el.querySelector('#roles-h')).not.toBeNull();
    expect(el.querySelectorAll('ol.roles li').length).toBeGreaterThan(0);
    expect(el.querySelector('[role="alert"]')).toBeNull();
  });

  it('filtra por nombre, correo o rol sin volver a pedir al servidor', async () => {
    const { fixture, el } = await montar();
    const todas = el.querySelectorAll('tbody tr').length;
    const filtro = el.querySelector<HTMLInputElement>('#ufilter')!;
    filtro.value = 'sergio.pardo';
    filtro.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    const filas = el.querySelectorAll('tbody tr');
    expect(filas.length).toBe(1);
    expect(filas.length).toBeLessThan(todas);
    expect(filas[0].textContent).toContain('sergio.pardo@amason.es');
    filtro.value = 'nadie-se-llama-asi';
    filtro.dispatchEvent(new Event('input'));
    fixture.detectChanges();
    expect(el.querySelectorAll('tbody tr').length).toBe(0);
  });

  it('el filtro tiene etiqueta accesible', async () => {
    const { el } = await montar();
    expect(el.querySelector('label[for="ufilter"]')).not.toBeNull();
  });
});
