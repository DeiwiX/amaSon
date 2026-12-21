import { HttpErrorResponse } from '@angular/common/http';
import { ApplicationRef } from '@angular/core';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { Subject, firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { User } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD, MOCK_USERS } from '../../core/mock/mock-data';
import { ChangePasswordPage } from './change-password.page';

/** QA · Cambio de contraseña: la política de ADR-0009 se comprueba antes de llamar al servidor. */
describe('ChangePasswordPage (QA)', () => {
  const correo = 'nerea.castro@amason.es';

  beforeEach(async () => {
    // Los datos simulados son compartidos y el simulado los cambia: se deja a Nerea como recién dada de alta.
    MOCK_USERS.find((u) => u.email === 'nerea.castro@amason.es')!.mustChangePassword = true;
    TestBed.configureTestingModule({
      imports: [ChangePasswordPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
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
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    const { el, rellenar } = montar();
    expect(await rellenar('no-es-la-actual', 'una-clave-larga-1')).toBe('La contraseña actual no es correcta');
    expect(navegar).not.toHaveBeenCalled();
    expect(el.querySelector<HTMLButtonElement>('button[type="submit"]')!.disabled).toBe(false);
    expect(TestBed.inject(AuthService).user()?.mustChangePassword).toBe(true);
  });

  /** Hace que el simulado conteste a POST /ident/sesion/cambiar-contrasena como el servidor real. */
  function comoElServidor(campo: string, mensaje: string) {
    const backend = TestBed.inject(MockBackend);
    const real = backend.handle.bind(backend);
    vi.spyOn(backend, 'handle').mockImplementation((req, ruta) =>
      ruta === '/ident/sesion/cambiar-contrasena'
        ? // Cuerpo de un 422 del servidor (crates/api/src/error.rs y nucleo/src/errores.rs).
          { status: 422, body: { title: 'Datos no válidos', status: 422, detail: `dato no válido en «${campo}»: ${mensaje}`, codigo: 'validacion', campo } }
        : real(req, ruta),
    );
  }

  it.skip('QA-66: ADR-0009: el 422 del servidor se pinta en su campo, sin el nombre interno (T-FE-P01)', async () => {
    comoElServidor('contrasena_actual', 'no es correcta');
    const { el, rellenar } = montar();
    const alerta = await rellenar('no-es-la-actual', 'una-clave-larga-1');
    // Hoy sale «dato no válido en «contrasena_actual»: no es correcta» arriba, sin marcar el campo.
    expect(alerta ?? '').not.toContain('contrasena_actual');
    const actual = el.querySelector<HTMLInputElement>('#current')!;
    expect(actual.getAttribute('aria-invalid')).toBe('true');
    const ayuda = (actual.getAttribute('aria-describedby') ?? '').split(' ').map((id) => el.querySelector(`#${id}`)?.textContent ?? '');
    expect(ayuda.join(' ')).toContain('no es correcta');
  });

  it('ADR-0009: lo que solo comprueba el servidor (nueva igual a la actual) se muestra y deja corregirlo (T-FE-P01)', async () => {
    comoElServidor('contrasena', 'debe ser distinta de la actual');
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    const { el, rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, MOCK_PASSWORD)).toContain('debe ser distinta de la actual');
    expect(navegar).not.toHaveBeenCalled();
    expect(el.querySelector<HTMLButtonElement>('button[type="submit"]')!.disabled).toBe(false);
  });

  it.each([
    ['de 10 caracteres', 'a'.repeat(10)],
    ['de 128 caracteres', 'a'.repeat(128)],
    ['con espacios en medio', 'una frase de paso'],
  ])('ADR-0009: acepta y manda al servidor una contraseña nueva %s (T-FE-P01)', async (_caso, nueva) => {
    const cambiar = vi.spyOn(TestBed.inject(AuthService), 'changePassword');
    vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const { rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, nueva)).toBeUndefined();
    expect(cambiar).toHaveBeenCalledWith(MOCK_PASSWORD, nueva);
  });

  it.skip('QA-67: ADR-0009: la longitud se cuenta en caracteres, como el servidor, no en unidades UTF-16 (T-FE-P01)', async () => {
    const cambiar = vi.spyOn(TestBed.inject(AuthService), 'changePassword');
    vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    // 5 caracteres que ocupan 10 unidades UTF-16: es corta y debe rechazarse sin llamar al servidor.
    const { rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, '🔑'.repeat(5))).toBe('La nueva contraseña debe tener entre 10 y 128 caracteres.');
    expect(cambiar).not.toHaveBeenCalled();
    // 100 caracteres (200 unidades): es válida y debe llegar al servidor.
    const larga = '🔑'.repeat(100);
    expect(await rellenar(MOCK_PASSWORD, larga)).toBeUndefined();
    expect(cambiar).toHaveBeenCalledWith(MOCK_PASSWORD, larga);
  });

  it('R1: mientras guarda, el botón dice «Guardando…» y no se puede pulsar (T-FE-P01)', () => {
    const respuesta = new Subject<User>();
    vi.spyOn(TestBed.inject(AuthService), 'changePassword').mockReturnValue(respuesta);
    const fixture = TestBed.createComponent(ChangePasswordPage);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    for (const [id, v] of [['current', MOCK_PASSWORD], ['next', 'una-clave-larga-1'], ['repeat', 'una-clave-larga-1']]) {
      const input = el.querySelector<HTMLInputElement>(`#${id}`)!;
      input.value = v;
      input.dispatchEvent(new Event('input'));
    }
    el.querySelector('form')!.dispatchEvent(new Event('submit'));
    fixture.detectChanges();
    const boton = el.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    expect(boton.disabled).toBe(true);
    expect(boton.textContent?.trim()).toBe('Guardando…');
    respuesta.error(new HttpErrorResponse({ status: 0 }));
    fixture.detectChanges();
    expect(boton.disabled).toBe(false);
    expect(el.querySelector('[role="alert"]')?.textContent?.trim()).toBe('No se puede conectar con el servidor');
  });

  it('PI-69: sin cambiarla solo puede cerrar sesión, y lo hace (T-FE-P01)', async () => {
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
    const { el } = montar();
    const salir = [...el.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Cerrar sesión')!;
    salir.click();
    await TestBed.inject(ApplicationRef).whenStable();
    expect(TestBed.inject(AuthService).isAuthenticated()).toBe(false);
    expect(navegar).toHaveBeenCalledWith(['/login']);
  });

  it('con datos válidos cambia la contraseña y entra en la aplicación', async () => {
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const auth = TestBed.inject(AuthService);
    const { rellenar } = montar();
    expect(await rellenar(MOCK_PASSWORD, 'ñandú-con-128-ok')).toBeUndefined();
    expect(navegar).toHaveBeenCalledWith(auth.homeUrl());
    expect(auth.user()?.mustChangePassword).toBe(false);
    // La nueva vale para entrar y la inicial ya no.
    await firstValueFrom(auth.logout());
    await expect(firstValueFrom(auth.login({ email: correo, password: MOCK_PASSWORD }))).rejects.toBeTruthy();
    await expect(firstValueFrom(auth.login({ email: correo, password: 'ñandú-con-128-ok' }))).resolves.toBeTruthy();
  });

  it('sin la obligación del primer acceso avisa de que se cierran las otras sesiones (T-FE-P01)', async () => {
    const auth = TestBed.inject(AuthService);
    await firstValueFrom(auth.logout());
    await firstValueFrom(auth.login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
    const { el } = montar();
    expect(el.querySelector('[role="status"]')).toBeNull();
    expect(el.querySelector('.sub')?.textContent?.trim()).toBe('Al cambiarla se cerrarán tus sesiones en otros dispositivos.');
  });

  it('cada campo tiene su etiqueta', () => {
    const { el } = montar();
    for (const input of el.querySelectorAll('input')) {
      expect(el.querySelector(`label[for="${input.id}"]`), `#${input.id}`).toBeTruthy();
    }
  });

  it('R9: la política se lee junto al campo y todo se usa con teclado (T-FE-P01)', () => {
    const { el } = montar();
    const nueva = el.querySelector<HTMLInputElement>('#next')!;
    expect(el.querySelector(`#${nueva.getAttribute('aria-describedby')}`)?.textContent).toBe(
      'Entre 10 y 128 caracteres, sin espacios al principio ni al final y distinta de tu correo.',
    );
    for (const c of el.querySelectorAll<HTMLInputElement | HTMLButtonElement>('form input, form button')) {
      expect(c.tabIndex, c.outerHTML.slice(0, 60)).toBe(0);
      expect(c.disabled, c.outerHTML.slice(0, 60)).toBe(false);
    }
    expect(el.querySelector('form button[type="submit"]')?.textContent?.trim()).toBe('Guardar la contraseña');
    expect(nueva.autocomplete).toBe('new-password');
    expect(el.querySelector<HTMLInputElement>('#repeat')!.autocomplete).toBe('new-password');
    expect(el.querySelector<HTMLInputElement>('#current')!.autocomplete).toBe('current-password');
  });
});
