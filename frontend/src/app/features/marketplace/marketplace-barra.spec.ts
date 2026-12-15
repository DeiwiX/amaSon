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
      { provide: AuthService, useValue: { isAuthenticated: signal(conSesion), hasPermission: () => false } },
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

  it('sin sesión no enseña el enlace al panel', () => {
    expect(montar(false).querySelector('a[href="/panel"]')).toBeNull();
  });
});
