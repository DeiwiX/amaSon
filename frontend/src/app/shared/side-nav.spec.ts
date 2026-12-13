import { MOCK_SETUP } from '../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../core/api/provide-api';
import { AuthService } from '../core/auth/auth.service';
import { MockBackend } from '../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../core/mock/mock-data';
import { SideNav } from './side-nav';

/** A más rol, más opciones: el menú sale de los permisos del usuario. */
describe('SideNav por rol', () => {
  beforeEach(() => {
    TestBed.configureTestingModule({
      imports: [SideNav],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
  });

  async function menuFor(email: string) {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD, accountType: 'employee' }));
    const fixture = TestBed.createComponent(SideNav);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    return {
      items: [...el.querySelectorAll('a.item')].map((a) => a.textContent?.trim()),
      level: el.querySelector('.lvl')?.textContent?.trim(),
    };
  }

  it('el administrador ve gestión y administración', async () => {
    const { items, level } = await menuFor('ernesto.cazzo@amason.es');
    expect(level).toBe('90');
    expect(items).toContain('Usuarios y roles');
    expect(items).toContain('Facturación');
    expect(items.length).toBeGreaterThan(10);
  });

  it('el repartidor solo ve sus opciones', async () => {
    const { items, level } = await menuFor('sergio.pardo@amason.es');
    expect(level).toBe('20');
    expect(items).toEqual(['Mi panel', 'Correo', 'Envíos', 'Paquetes', 'Rutas']);
  });
});
