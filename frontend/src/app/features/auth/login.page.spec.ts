import { HttpErrorResponse } from '@angular/common/http';
import { Subject, throwError } from 'rxjs';
import { AuthService } from '../../core/auth/auth.service';
import { User } from '../../core/auth/auth.models';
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
    // Los datos simulados son compartidos y el simulado los cambia: se deja a Nerea como recién dada de alta.
    MOCK_USERS.find((u) => u.email === 'nerea.castro@amason.es')!.mustChangePassword = true;
    TestBed.configureTestingModule({
      imports: [LoginPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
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
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', 'no-es-la-buena');
    await enviar();
    expect(alerta()).toBe('Correo o contraseña incorrectos');
    expect(el.querySelector<HTMLButtonElement>('button[type="submit"]')!.disabled).toBe(false);
    expect(navegar).not.toHaveBeenCalled();
  });

  it.each([
    ['un correo que no existe', 'nadie@amason.es', 'una-clave-cualquiera'],
    ['una cuenta dada de baja, con su contraseña', 'tomas.leon@amason.es', MOCK_PASSWORD],
  ])('ADR-0009: con %s da el mismo mensaje, sin revelar si la cuenta existe (T-FE-P01)', async (_caso, correo, clave) => {
    const { escribir, enviar, alerta } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl');
    escribir('email', correo);
    escribir('password', clave);
    await enviar();
    expect(alerta()).toBe('Correo o contraseña incorrectos');
    expect(navegar).not.toHaveBeenCalled();
  });

  it('ADR-0009: con demasiados intentos (429) muestra cuánto esperar y deja reintentar después (T-FE-P01)', async () => {
    const detalle = 'Demasiadas peticiones desde esta dirección. Vuelve a intentarlo dentro de 42 s.';
    const backend = TestBed.inject(MockBackend);
    const real = backend.handle.bind(backend);
    // Respuesta del servidor real al pasarse del límite de intentos (crates/api/src/limite.rs).
    const handle = vi.spyOn(backend, 'handle').mockImplementation((req, ruta) =>
      ruta === '/ident/sesion' && req.method === 'POST'
        ? { status: 429, body: { title: 'Demasiadas peticiones', status: 429, detail: detalle, codigo: 'demasiadas_peticiones' } }
        : real(req, ruta),
    );
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const { el, escribir, enviar, alerta } = montar();
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(alerta()).toBe(detalle);
    expect(navegar).not.toHaveBeenCalled();
    const boton = el.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    expect(boton.disabled).toBe(false);

    // Pasado el bloqueo, el mismo formulario entra sin recargar.
    handle.mockRestore();
    await enviar();
    expect(alerta()).toBeUndefined();
    expect(navegar).toHaveBeenCalledTimes(1);
  });

  it('R1: mientras espera al servidor el botón dice «Entrando…» y no se puede pulsar (T-FE-P01)', async () => {
    const respuesta = new Subject<User>();
    vi.spyOn(TestBed.inject(AuthService), 'login').mockReturnValue(respuesta);
    vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    const { fixture, el, escribir } = montar();
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', MOCK_PASSWORD);
    el.querySelector('form')!.dispatchEvent(new Event('submit'));
    fixture.detectChanges();
    const boton = el.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    expect(boton.disabled).toBe(true);
    expect(boton.textContent?.trim()).toBe('Entrando…');
    expect(boton.querySelector('.spinner')).not.toBeNull();
    respuesta.error(new HttpErrorResponse({ status: 0 }));
    fixture.detectChanges();
    expect(boton.disabled).toBe(false);
    expect(boton.textContent?.trim()).toBe('Entrar');
  });

  it('si la sesión caducó lo dice al volver al acceso (T-FE-P01)', () => {
    const { fixture, el } = montar();
    expect(el.querySelector('[role="status"]')).toBeNull();
    fixture.componentRef.setInput('sessionExpired', '1');
    fixture.detectChanges();
    expect(el.querySelector('[role="status"]')?.textContent?.trim()).toBe('Tu sesión ha caducado. Vuelve a iniciar sesión.');
  });

  it('un correo de solo espacios cuenta como vacío y no llama al servidor (T-FE-P01)', async () => {
    const login = vi.spyOn(TestBed.inject(AuthService), 'login');
    const { escribir, enviar, alerta } = montar();
    escribir('email', '   ');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(alerta()).toBe('Escribe tu correo y tu contraseña.');
    expect(login).not.toHaveBeenCalled();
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
    const login = vi.spyOn(TestBed.inject(AuthService), 'login');
    const { escribir, enviar } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', '  Ernesto.Cazzo@amason.es  ');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    // Llega recortado al servidor (lo recorta ya el propio campo de correo del navegador, y la pantalla
    // por si acaso). El simulado también recorta, así que no basta con comprobar que entra.
    expect(login).toHaveBeenCalledWith(expect.objectContaining({ email: 'Ernesto.Cazzo@amason.es' }));
    expect(navegar).toHaveBeenCalled();
  });

  it('no recorta la contraseña y avisa si falla con espacios en los extremos', async () => {
    const { escribir, enviar, alerta } = montar();
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', `${MOCK_PASSWORD} `);
    const login = vi.spyOn(TestBed.inject(AuthService), 'login');
    await enviar();
    expect(login).toHaveBeenCalledWith(expect.objectContaining({ password: `${MOCK_PASSWORD} ` }));
    expect(navegar).not.toHaveBeenCalled();
    expect(alerta()).toContain('espacios al principio o al final');
  });

  it('vuelve a la página que se pedía (returnUrl)', async () => {
    const { fixture, escribir, enviar } = montar();
    fixture.componentRef.setInput('returnUrl', '/correo');
    const navegar = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    escribir('email', 'ernesto.cazzo@amason.es');
    escribir('password', MOCK_PASSWORD);
    await enviar();
    expect(navegar).toHaveBeenCalledWith('/correo');
  });

  it('R9: «Mostrar contraseña» la enseña y lo dice, y el formulario se usa con teclado (T-FE-P01)', () => {
    const { fixture, el } = montar();
    const clave = el.querySelector<HTMLInputElement>('#password')!;
    const ojo = el.querySelector<HTMLButtonElement>('.pass button')!;
    expect(clave.type).toBe('password');
    expect(ojo.getAttribute('aria-label')).toBe('Mostrar contraseña');
    ojo.click();
    fixture.detectChanges();
    expect(clave.type).toBe('text');
    expect(ojo.getAttribute('aria-label')).toBe('Ocultar contraseña');
    for (const c of el.querySelectorAll<HTMLInputElement | HTMLButtonElement>('form input, form button')) {
      expect(c.tabIndex, c.outerHTML.slice(0, 60)).toBe(0);
      expect(c.disabled, c.outerHTML.slice(0, 60)).toBe(false);
    }
    // Enter en un campo envía: el botón de envío está dentro del formulario.
    expect(el.querySelector('form button[type="submit"]')).not.toBeNull();
    expect(el.querySelector<HTMLInputElement>('#email')!.autocomplete).toBe('username');
    expect(clave.autocomplete).toBe('current-password');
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
