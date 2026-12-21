import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { PackagePage } from './package.page';
import { PackageService } from './package.service';

describe('PackagePage', () => {
  function montar(conSesion: boolean, permiso?: string): HTMLElement {
    TestBed.configureTestingModule({
      imports: [PackagePage],
      providers: [
        provideRouter([]),
        {
          provide: AuthService,
          useValue: {
            isAuthenticated: () => conSesion,
            hasPermission: (clave: string) => clave === permiso,
            isModuleActive: () => true,
          },
        },
        { provide: PackageService, useValue: { packageId: () => null } },
      ],
    });

    const fixture = TestBed.createComponent(PackagePage);
    fixture.detectChanges();
    return fixture.nativeElement as HTMLElement;
  }

  it('con sesión ofrece «Mi panel» y oculta el enlace de inicio de sesión', () => {
    const pagina = montar(true);
    const panel = pagina.querySelector('main > a.volver[href="/panel"]:first-child');
    expect(panel?.textContent?.trim()).toBe('Mi panel');
    expect(pagina.querySelector('a[href="/login"]')).toBeNull();
    expect(pagina.querySelector('a[href="/pedidos"]')).toBeNull();
  });

  it.each(['pedidos.mis_pedidos_ver', 'marketplace.comprar'])(
    'con sesión y el permiso %s ofrece «Mis pedidos»',
    (permiso) => {
      const pagina = montar(true, permiso);
      expect(pagina.querySelector('a.login-link[href="/pedidos"]')?.textContent?.trim()).toBe('Mis pedidos');
    },
  );

  it('sin sesión ofrece iniciar sesión y oculta «Mi panel» y «Mis pedidos»', () => {
    const pagina = montar(false);
    expect(pagina.querySelector('a.login-link[href="/login"]')).not.toBeNull();
    expect(pagina.querySelector('a[href="/panel"]')).toBeNull();
    expect(pagina.querySelector('a[href="/pedidos"]')).toBeNull();
  });
});
