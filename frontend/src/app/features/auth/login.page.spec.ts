import { HttpErrorResponse } from '@angular/common/http';
import { throwError } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { provideApi } from '../../core/api/provide-api';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD, MOCK_USERS } from '../../core/mock/mock-data';
import { LoginPage } from './login.page';

/** QA · Inicio de sesión: validación, error, destino y accesibilidad básica (RF-94, RNF-01). */
describe('LoginPage (QA)', () => {
  beforeEach(() => {
    TestBed.configureTestingModule({
      imports: [LoginPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    // Los datos simulados son compartidos y otras pruebas los cambian (T-FE-N06 los ensucia todos):
    // primero se dejan como al principio y luego se deja a Nerea como recién dada de alta.
    TestBed.inject(MockBackend).reset();
    MOCK_USERS.find((u) => u.email === 'nerea.castro@amason.es')!.mustChangePassword = true;
  });

  function montar() {
    const fixture = TestBed.createComponent(LoginPage);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    const escribir = (id: string, valor: string) => {
      const input = el.querySelector<HTMLInputElement>(`#${id}`)!;
      input.value = valor;
      input.dispatchEvent(new Event('input'));
    };
    const enviar = async () => {
      el.querySelector('form')!.dispatchEvent(new Event('submit'));
      await fixture.whenStable();
      fixture.detectChanges();
    };
    const alerta = () => el.querySelector('[role="alert"]')?.textContent?.trim();
    return { fixture, el, escribir, enviar, alerta };
  }

  it('sin correo o contraseña avisa y no llama al servidor', async () => {
    const { enviar, alerta } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    await enviar();
    expect(alerta()).toBe('Escribe tu correo y tu contraseña.');
    expect(navegar).not.toHaveBeenCalled();
  });

  it('con la contraseña mal muestra el error y vuelve a habilitar el botón', async () => {
    const { el, escribir, enviar, alerta } = montar();
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', 'no-es-la-buena');
    await enviar();
    expect(alerta()).toBeTruthy();
    expect(el.querySelector<HTMLButtonElement>('button[type="submit"]')!.disabled).toBe(false);
  });

  it('si la cuenta ya está abierta en otro equipo muestra el mensaje del servidor', async () => {
    const detalle = 'Esta cuenta ya está abierta en otro equipo y solo puede usarla una persona a la vez.';
    vi.spyOn(TestBed.inject(AuthService), 'login').mockReturnValue(
      throwError(() => new HttpErrorResponse({ status: 409, error: { status: 409, codigo: 'sesion_en_uso', title: 'Conflict', detail: detalle } })),
    );
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    const { escribir, enviar, alerta } = montar();
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(alerta()).toBe(detalle);
    expect(navegar).not.toHaveBeenCalled();
  });

  it('«Mantener la sesión iniciada» sale sin marcar y se manda al entrar', async () => {
    const login = vi.spyOn(TestBed.inject(AuthService), 'login');
    vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const { el, escribir, enviar } = montar();
    const casilla = el.querySelector<HTMLInputElement>('#mantener')!;
    expect(casilla.checked).toBe(false);
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', MOCK_PASSWORD);
    casilla.checked = true;
    casilla.dispatchEvent(new Event('change'));
    await enviar();
    expect(login).toHaveBeenCalledWith(expect.objectContaining({ keep: true }));
  });

  it('con la contraseña inicial manda a cambiarla', async () => {
    const { escribir, enviar } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', 'nerea.castro@amason.es');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(navegar).toHaveBeenCalledWith('/cambiar-contrasena');
  });

  it('recorta los espacios del correo', async () => {
    const { escribir, enviar } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', '  Ernesto.Cazzo@amason.es  ');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(navegar).toHaveBeenCalled();
  });

  it('no recorta la contraseña y avisa si falla con espacios en los extremos', async () => {
    const { escribir, enviar, alerta } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', `${MOCK_PASSWORD} `);
    await enviar();
    expect(navegar).not.toHaveBeenCalled();
    expect(alerta()).toContain('espacios al principio o al final');
  });

  it('vuelve a la página que se pedía (returnUrl) (T-FE-N01)', async () => {
    const { fixture, escribir, enviar } = montar();
    fixture.componentRef.setInput('returnUrl', '/correo');
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(navegar).toHaveBeenCalledWith('/correo');
  });

  it('cada campo tiene su etiqueta y cada botón un nombre accesible', () => {
    const { el } = montar();
    for (const input of el.querySelectorAll('input')) {
      expect(el.querySelector(`label[for="${input.id}"]`) ?? input.getAttribute('aria-label'), `#${input.id}`).toBeTruthy();
    }
    for (const b of el.querySelectorAll('button')) {
      expect((b.textContent?.trim() || b.getAttribute('aria-label')) ?? '', b.outerHTML).not.toBe('');
    }
  });
});
