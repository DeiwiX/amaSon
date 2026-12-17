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
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    const fixture = TestBed.createComponent(SideNav);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    return {
      items: [...el.querySelectorAll('a.item')].map((a) => a.textContent?.trim()),
      role: el.querySelector('.role-txt strong')?.textContent?.trim(),
      text: el.textContent ?? '',
    };
  }

  it('el administrador ve gestión y administración', async () => {
    const { items, role } = await menuFor('ernesto.cazzo@amason.es');
    expect(role).toBe('Administrador · Administración');
    expect(items).toContain('Usuarios y roles');
    expect(items).toContain('Almacén');
    expect(items).toContain('Catálogo');
    // Sin pantalla todavía, no se enseña: no hay opciones que no lleven a ninguna parte.
    expect(items).not.toContain('Envíos');
  });

  it('oculta lo que el servidor no tiene activo aunque el rol tenga permiso', async () => {
    // El simulado declara activos ident, correo, envíos, reparto, rrhh, flota, facturación, almacén y compras; catálogo aún no.
    const { items } = await menuFor('ernesto.cazzo@amason.es');
    expect(items).not.toContain('Impuestos');
    expect(items).toContain('Compras');
    expect(items).toContain('Facturación');
    expect(items).toContain('Flota');
  });

  it('el repartidor solo ve sus opciones (matriz aprobada)', async () => {
    const { items, role } = await menuFor('sergio.pardo@amason.es');
    expect(role).toBe('Repartidor · Logística');
    // «Mi reparto» y «Escanear bultos» salen con el módulo reparto (simulado), «Mi ficha» con rrhh
    // y «Mi vehículo» con flota; la gestión de la flota no es suya. «Rutas» no sale: aún no tiene pantalla.
    expect(items).toEqual(['Mi panel', 'Mi reparto', 'Correo', 'Mi ficha', 'Mi vehículo', 'Escanear bultos']);
  });

  it('no dice cuántas opciones quedan fuera de su permiso (RNF-05)', async () => {
    const { text } = await menuFor('sergio.pardo@amason.es');
    expect(text).not.toContain('sin permiso');
  });

  it('el cliente ve «Mis pedidos» y no la tarjeta de envíos, que se sigue desde sus pedidos (RF-144)', async () => {
    const { items } = await menuFor('cliente@ejemplo.test');
    expect(items).toContain('Mis pedidos');
    expect(items).not.toContain('Pedidos');
    expect(items).not.toContain('Envíos');
  });

  it('el superadministrador lo ve todo', async () => {
    const { items } = await menuFor('irene.vidal@amason.es');
    expect(items).toContain('Catálogo');
    expect(items).toContain('Auditoría');
    expect(items).not.toContain('Configuración');
  });
});
