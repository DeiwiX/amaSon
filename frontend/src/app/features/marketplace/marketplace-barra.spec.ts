import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { AuthService } from '../../core/auth/auth.service';
import { MarketplaceBarra } from './marketplace-barra';

function montar(conSesion: boolean): HTMLElement {
  TestBed.configureTestingModule({
    imports: [MarketplaceBarra],
    providers: [
      provideRouter([]),
      { provide: AuthService, useValue: {
        isAuthenticated: signal(conSesion), hasPermission: () => false,
        user: signal(conSesion ? { fullName: 'Laura Prueba Gómez', email: 'cliente@ejemplo.test' } : null),
      } },
    ],
  });
  const f = TestBed.createComponent(MarketplaceBarra);
  f.detectChanges();
  return f.nativeElement as HTMLElement;
}

describe('MarketplaceBarra', () => {
  it('con sesión ofrece volver al panel', () => {
    const enlace = montar(true).querySelector('a[href="/panel"]');
    expect(enlace?.textContent).toContain('Mi panel');
  });

  it('con sesión enseña quién eres y permite cerrar la sesión', () => {
    const barra = montar(true);
    expect(barra.textContent).toContain('Laura Prueba Gómez');
    expect(barra.textContent).toContain('Cerrar sesión');
  });

  it('sin sesión no enseña el enlace al panel', () => {
    const barra = montar(false);
    expect(barra.querySelector('a[href="/panel"]')).toBeNull();
    expect(barra.textContent).not.toContain('Cerrar sesión');
  });
});
