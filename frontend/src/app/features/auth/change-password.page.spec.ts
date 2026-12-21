import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD, MOCK_USERS } from '../../core/mock/mock-data';
import { ChangePasswordPage } from './change-password.page';

/** QA · Cambio de contraseña: la política de ADR-0009 se comprueba antes de llamar al servidor. */
describe('ChangePasswordPage (QA)', () => {
  const correo = 'nerea.castro@amason.es';

  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [ChangePasswordPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    // Los datos simulados son compartidos y otras pruebas los cambian (T-FE-N06 los ensucia todos):
    // primero se dejan como al principio y luego se deja a Nerea como recién dada de alta.
    TestBed.inject(MockBackend).reset();
    MOCK_USERS.find((u) => u.email === 'nerea.castro@amason.es')!.mustChangePassword = true;
    await firstValueFrom(TestBed.inject(AuthService).login({ email: correo, password: MOCK_PASSWORD }));
  });

  function montar() {
    const fixture = TestBed.createComponent(ChangePasswordPage);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    const rellenar = async (actual: string, nueva: string, repetida = nueva) => {
      for (const [id, v] of [['current', actual], ['next', nueva], ['repeat', repetida]]) {
        const input = el.querySelector<HTMLInputElement>(`#${id}`)!;
        input.value = v;
        input.dispatchEvent(new Event('input'));
      }
      el.querySelector('form')!.dispatchEvent(new Event('submit'));
      await fixture.whenStable();
      fixture.detectChanges();
      return el.querySelector('[role="alert"]')?.textContent?.trim();
    };
    return { el, rellenar };
  }

  it('avisa de que es el primer acceso', () => {
    const { el } = montar();
    expect(el.querySelector('[role="status"]')?.textContent).toContain('primer acceso');
  });

  it.each([
    ['vacía', '', 'Escribe tu contraseña actual y la nueva.'],
    ['de 9 caracteres', '123456789', 'La nueva contraseña debe tener entre 10 y 128 caracteres.'],
    ['de 129 caracteres', 'x'.repeat(129), 'La nueva contraseña debe tener entre 10 y 128 caracteres.'],
    ['igual al correo', correo.toUpperCase(), 'La nueva contraseña no puede ser tu correo.'],
    ['con un espacio al final', 'una-clave-larga ', 'La nueva contraseña no puede empezar ni acabar en espacio.'],
    ['con un espacio al principio', ' una-clave-larga', 'La nueva contraseña no puede empezar ni acabar en espacio.'],
  ])('rechaza una contraseña nueva %s sin llamar al servidor', async (_caso, nueva, mensaje) => {
    const cambiar = vi.spyOn(TestBed.inject(AuthService), 'changePassword');
    const { rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, nueva)).toBe(mensaje);
    expect(cambiar).not.toHaveBeenCalled();
  });

  it('rechaza que las dos nuevas no coincidan', async () => {
    const { rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, 'una-clave-larga-1', 'una-clave-larga-2')).toBe('Las dos contraseñas nuevas no coinciden.');
  });

  it('muestra el error del servidor si la actual no es correcta', async () => {
    const { rellenar } = montar();
    expect(await rellenar('no-es-la-actual', 'una-clave-larga-1')).toBeTruthy();
  });

  it('con datos válidos cambia la contraseña y entra en la aplicación', async () => {
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const { rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, 'ñandú-con-128-ok')).toBeUndefined();
    expect(navegar).toHaveBeenCalled();
    expect(TestBed.inject(AuthService).user()?.mustChangePassword).toBe(false);
  });

  it('cada campo tiene su etiqueta', () => {
    const { el } = montar();
    for (const input of el.querySelectorAll('input')) {
      expect(el.querySelector(`label[for="${input.id}"]`), `#${input.id}`).toBeTruthy();
    }
  });
});
