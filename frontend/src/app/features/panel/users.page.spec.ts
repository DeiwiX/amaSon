import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { HttpClient } from '@angular/common/http';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { IdentApi } from '../../core/auth/app-modules';
import { RrhhApi } from '../rrhh/rrhh.api';
import { UsersPage } from './users.page';

/** QA · Usuarios y roles: listado, filtro y tabla de roles según permisos (RF-11, RF-14, RNF-01). */
describe('UsersPage (QA)', () => {
  async function entrar(email: string) {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
  }

  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [UsersPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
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

  /** Espera a que respondan las peticiones encadenadas y vuelve a pintar. */
  async function asentar(fixture: { detectChanges(): void; whenStable(): Promise<unknown> }) {
    for (let i = 0; i < 4; i++) {
      await fixture.whenStable();
      fixture.detectChanges();
    }
  }

  function elegir(el: HTMLElement, selector: string, value: string) {
    const s = el.querySelector<HTMLSelectElement | HTMLInputElement>(selector)!;
    s.value = value;
    s.dispatchEvent(new Event(s instanceof HTMLSelectElement ? 'change' : 'input'));
  }

  function boton(el: HTMLElement, label: string): HTMLButtonElement {
    const b = el.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
    if (!b) throw new Error(`No hay botón «${label}»`);
    return b;
  }

  function filaDe(el: HTMLElement, email: string) {
    return [...el.querySelectorAll('tbody tr')].find((tr) => tr.textContent?.includes(email))!;
  }

  it('el superadministrador asigna un rol con fecha de fin y lo retira (RF-14, P-19)', async () => {
    const { fixture, el } = await montar();
    boton(el, 'Roles de Sergio Pardo Lozano').click();
    await asentar(fixture);
    expect(el.querySelector('#ur-h')?.textContent).toContain('Sergio Pardo Lozano');
    elegir(el, '#ur-rol', 'ALMACEN');
    elegir(el, '#ur-dep', 'ALM');
    elegir(el, '#ur-hasta', '2099-01-31');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-user-roles button[type="submit"]')!.click();
    await asentar(fixture);
    expect(filaDe(el, 'sergio.pardo@amason.es').textContent).toContain('Empleado de almacén · Almacén · hasta 2099-01-31');
    expect(el.querySelector('[role="status"]')?.textContent).toContain('al instante');

    boton(el, 'Retirar Empleado de almacén · Almacén').click();
    await asentar(fixture);
    expect(filaDe(el, 'sergio.pardo@amason.es').textContent).not.toContain('Empleado de almacén');
  });

  it('la administración da y retira privilegios de documentos y FTP a una cuenta desde el panel (hoja, bloque 3)', async () => {
    const { fixture, el } = await montar();
    boton(el, 'Roles de Sergio Pardo Lozano').click();
    await asentar(fixture);
    const panel = el.querySelector<HTMLElement>('app-user-roles app-privilegios-docs')!;
    expect(panel.textContent).toContain('Documentos y FTP');
    expect(panel.querySelector('ul.grants')).toBeNull();
    const [carpeta, nivel] = [...panel.querySelectorAll<HTMLSelectElement>('form select')];
    const ventas = [...carpeta.options].find((o) => o.textContent === 'VENT / Ventas / Clientes')!;
    carpeta.value = ventas.value;
    carpeta.dispatchEvent(new Event('change'));
    nivel.value = 'escribir';
    nivel.dispatchEvent(new Event('change'));
    fixture.detectChanges();
    panel.querySelector<HTMLButtonElement>('form button[type="submit"]')!.click();
    await asentar(fixture);
    const filas = panel.querySelectorAll('ul.grants li');
    expect(filas.length).toBe(1);
    expect(filas[0].textContent).toContain('VENT / Ventas / Clientes');
    boton(panel, 'Retirar el privilegio en VENT / Ventas / Clientes').click();
    await asentar(fixture);
    expect(panel.querySelector('ul.grants')).toBeNull();
  });

  it('un jefe no puede asignar el rol de administrador: se ve la explicación del servidor (P-12)', async () => {
    await entrar('lucia.moreno@amason.es');
    const { fixture, el } = await montar();
    boton(el, 'Roles de Tomás León Vega').click();
    await asentar(fixture);
    // Tomás está de baja: no se le asignan roles.
    expect(el.querySelector('app-user-roles')?.textContent).toContain('de baja');
    boton(el, 'Roles de Sergio Pardo Lozano').click();
    await asentar(fixture);
    elegir(el, '#ur-rol', 'ADMIN');
    elegir(el, '#ur-dep', 'ALM');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-user-roles button[type="submit"]')!.click();
    await asentar(fixture);
    expect(el.querySelector('app-user-roles [role="alert"]')?.textContent).toContain('ident.permisos_gestionar');
  });

  it('el administrador concede y retira un permiso a un rol, con efecto al instante (RF-14, P-21)', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const { fixture, el } = await montar();
    boton(el, 'Permisos de Empleado de ventas').click();
    await asentar(fixture);
    expect(el.querySelector('#rp-h')?.textContent).toContain('Empleado de ventas');
    const concedidos = () => el.querySelector('app-role-permissions')!.querySelectorAll('ul.grants')!;
    const tiene = (p: string) => [...concedidos()].some((ul) => ul.textContent?.includes(p));
    expect(tiene('flota.vehiculos_ver')).toBe(false);
    elegir(el, '#rp-permiso', 'flota.vehiculos_ver');
    elegir(el, '#rp-ambito', 'todos');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-role-permissions form.grant button[type="submit"]')!.click();
    await asentar(fixture);
    expect(tiene('flota.vehiculos_ver')).toBe(true);

    boton(el, 'Retirar flota.vehiculos_ver').click();
    await asentar(fixture);
    expect(tiene('flota.vehiculos_ver')).toBe(false);
  });

  it('solo el superadministrador concede el permiso de gestionar permisos (P-04, P-07)', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const { fixture, el } = await montar();
    boton(el, 'Permisos de Empleado de ventas').click();
    await asentar(fixture);
    elegir(el, '#rp-permiso', 'ident.permisos_gestionar');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-role-permissions form.grant button[type="submit"]')!.click();
    await asentar(fixture);
    expect(el.querySelector('app-role-permissions [role="alert"]')?.textContent).toContain('(ident.permisos_gestionar)');
  });

  it('al retirarse un permiso propio, el menú lo refleja sin cerrar sesión (P-21)', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const auth = TestBed.inject(AuthService);
    expect(auth.hasPermission('ident.auditoria_ver')).toBe(true);
    const { fixture, el } = await montar();
    boton(el, 'Permisos de Administrador').click();
    await asentar(fixture);
    boton(el, 'Retirar ident.auditoria_ver').click();
    await asentar(fixture);
    expect(auth.hasPermission('ident.auditoria_ver')).toBe(false);
  });

  it('crea un rol nuevo, sin permisos, y lo abre para concederle los suyos (P-20)', async () => {
    const { fixture, el } = await montar();
    el.querySelector<HTMLButtonElement>('button[aria-expanded]')!.click();
    fixture.detectChanges();
    elegir(el, '#nr-codigo', 'auditor');
    elegir(el, '#nr-nombre', 'Auditor interno');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('form.new-role button[type="submit"]')!.click();
    await asentar(fixture);
    expect(el.querySelector('ol.roles')?.textContent).toContain('Auditor interno');
    expect(el.querySelector('#rp-h')?.textContent).toContain('AUDITOR');
    expect(el.querySelector('app-role-permissions')?.textContent).toContain('no tiene ningún permiso');
  });

  it('sin permisos de gestión no hay botones para cambiar nada', async () => {
    // Como un administrativo: ve las cuentas, pero ni asigna roles ni consulta o gestiona permisos.
    TestBed.inject(MockBackend).ident.permissionsOf = () => ['ident.usuarios_ver'];
    await entrar('ernesto.cazzo@amason.es');
    const { el } = await montar();
    expect(el.querySelector('#roles-h')).toBeNull();
    expect(el.querySelector('button[aria-label^="Roles de"]')).toBeNull();
  });

  // ---------- Cuentas: alta, datos, contraseña, baja y eliminación (RF-04, PI-68, PI-69, P-08, P-12) ----------

  /** Datos de la ficha de empleado del alta: DNI, teléfono y domicilio (el resto sale de la cuenta). */
  const FICHA = { dni: '12345678Z', tel: '600111222', l1: 'Calle Demo 1', cp: '41001', loc: 'Sevilla', prov: 'Sevilla' };

  async function altaDe(
    el: HTMLElement,
    fixture: { detectChanges(): void; whenStable(): Promise<unknown> },
    datos: { nombre: string; correo: string; rol: string; dep?: string; ficha?: typeof FICHA },
  ) {
    [...el.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.includes('Nueva cuenta'))!.click();
    await asentar(fixture);
    elegir(el, '#nu-nombre', datos.nombre);
    elegir(el, '#nu-correo', datos.correo);
    elegir(el, '#nu-rol', datos.rol);
    if (datos.dep !== undefined) elegir(el, '#nu-dep', datos.dep);
    fixture.detectChanges();
    const conFicha = el.querySelector<HTMLInputElement>('#nu-con-ficha');
    if (conFicha && !datos.ficha) {
      conFicha.checked = false;
      conFicha.dispatchEvent(new Event('change'));
    }
    fixture.detectChanges();
    if (datos.ficha) {
      const f = datos.ficha;
      for (const [id, v] of [['#nu-dni', f.dni], ['#nu-tel', f.tel], ['#nu-l1', f.l1], ['#nu-cp', f.cp], ['#nu-loc', f.loc], ['#nu-prov', f.prov]]) elegir(el, id, v);
      fixture.detectChanges();
    }
    el.querySelector<HTMLButtonElement>('app-new-user button[type="submit"]')!.click();
    await asentar(fixture);
  }

  it('el administrador da de alta a un empleado, que entra con la contraseña inicial y debe cambiarla', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const { fixture, el } = await montar();
    await altaDe(el, fixture, { nombre: 'Pablo Nuevo Ruiz', correo: 'pablo.nuevo@amason.es', rol: 'VENTAS', dep: 'VENT' });
    const clave = el.querySelector('#nu-clave-hecha')?.textContent?.trim() ?? '';
    expect(clave.length).toBeGreaterThanOrEqual(10);
    expect(filaDe(el, 'pablo.nuevo@amason.es').textContent).toContain('Empleado de ventas · Ventas');

    const auth = TestBed.inject(AuthService);
    await firstValueFrom(auth.logout());
    const user = await firstValueFrom(auth.login({ email: 'pablo.nuevo@amason.es', password: clave }));
    expect(user.mustChangePassword).toBe(true);
  });

  it('el administrador crea el buzón de correo al dar de alta, o después desde la cuenta (hoja, bloque 5)', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const { fixture, el } = await montar();
    await altaDe(el, fixture, { nombre: 'Rosa Buzón Ruiz', correo: 'rosa.buzon@amason.es', rol: 'VENTAS', dep: 'VENT' });
    expect(el.querySelector('#nu-buzon-hecho')?.textContent?.trim()).toBe('rosa.buzon@amason.es');

    // Sin marcar la casilla, la cuenta se crea sin buzón y se crea después desde «Cuenta».
    [...el.querySelectorAll<HTMLButtonElement>('app-new-user button')].find((b) => b.textContent?.includes('Dar de alta otra'))!.click();
    await asentar(fixture);
    elegir(el, '#nu-nombre', 'Tomás Sin Buzón');
    elegir(el, '#nu-correo', 'tomas.sinbuzon@amason.es');
    elegir(el, '#nu-rol', 'VENTAS');
    elegir(el, '#nu-dep', 'VENT');
    for (const id of ['#nu-con-ficha', '#nu-con-buzon']) {
      const casilla = el.querySelector<HTMLInputElement>(id)!;
      casilla.checked = false;
      casilla.dispatchEvent(new Event('change'));
    }
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-new-user button[type="submit"]')!.click();
    await asentar(fixture);
    expect(el.querySelector('#nu-clave-hecha')).not.toBeNull();
    expect(el.querySelector('#nu-buzon-hecho')).toBeNull();
    boton(el, 'Cuenta de Tomás Sin Buzón').click();
    await asentar(fixture);
    el.querySelector<HTMLButtonElement>('#ua-crear-buzon')!.click();
    await asentar(fixture);
    expect(el.querySelector('#ua-buzon')?.textContent).toContain('tomas.sinbuzon@amason.es');

    // Una cuenta que ya lo tiene: se enseña su dirección, no un error.
    boton(el, 'Cuenta de Sergio Pardo Lozano').click();
    await asentar(fixture);
    el.querySelector<HTMLButtonElement>('#ua-crear-buzon')!.click();
    await asentar(fixture);
    expect(el.querySelector('#ua-buzon')?.textContent).toContain('sergio.pardo@amason.es');
    expect(el.querySelector('app-user-account [role="alert"]')).toBeNull();
  });

  it('un jefe da altas sin buzón: solo lo crea administración (hoja, bloque 5)', async () => {
    await entrar('lucia.moreno@amason.es');
    const { fixture, el } = await montar();
    [...el.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.includes('Nueva cuenta'))!.click();
    await asentar(fixture);
    expect(el.querySelector('#nu-con-buzon')).toBeNull();
    const http = TestBed.inject(HttpClient);
    const err = await firstValueFrom(http.post('/api/v1/correo/buzones/personales', { usuario_id: '4' })).then(() => null, (e) => e);
    expect(err?.status).toBe(403);
  });

  it('un jefe solo da altas en su departamento y con roles de empleado (P-12)', async () => {
    await entrar('lucia.moreno@amason.es');
    const { fixture, el } = await montar();
    [...el.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.includes('Nueva cuenta'))!.click();
    await asentar(fixture);
    // Lucía es jefa de Almacén: solo le salen sus departamentos.
    const deps = [...el.querySelectorAll<HTMLOptionElement>('#nu-dep option')].map((o) => o.value).filter(Boolean);
    expect(deps).toEqual(['ALM']);
    elegir(el, '#nu-nombre', 'Otro Jefe');
    elegir(el, '#nu-correo', 'otro.jefe@amason.es');
    elegir(el, '#nu-rol', 'JEFE_DEPTO');
    elegir(el, '#nu-dep', 'ALM');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-new-user button[type="submit"]')!.click();
    await asentar(fixture);
    expect(el.querySelector('app-new-user [role="alert"]')?.textContent).toContain('ident.permisos_gestionar');
  });

  it('cambia los datos de una cuenta, restablece su contraseña, la da de baja y la reactiva', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const { fixture, el } = await montar();
    boton(el, 'Cuenta de Sergio Pardo Lozano').click();
    await asentar(fixture);
    elegir(el, '#ua-nombre', 'Sergio Pardo León');
    fixture.detectChanges();
    el.querySelector<HTMLButtonElement>('app-user-account form button[type="submit"]')!.click();
    await asentar(fixture);
    expect(filaDe(el, 'sergio.pardo@amason.es').textContent).toContain('Sergio Pardo León');

    [...el.querySelectorAll<HTMLButtonElement>('app-user-account button')].find((b) => b.textContent?.includes('Restablecer'))!.click();
    await asentar(fixture);
    const clave = el.querySelector('#ua-clave')?.textContent?.trim() ?? '';
    expect(clave.length).toBe(14);

    [...el.querySelectorAll<HTMLButtonElement>('app-user-account button')].find((b) => b.textContent?.includes('Dar de baja'))!.click();
    await asentar(fixture);
    expect(filaDe(el, 'sergio.pardo@amason.es').textContent).toContain('baja');
    const auth = TestBed.inject(AuthService);
    [...el.querySelectorAll<HTMLButtonElement>('app-user-account button')].find((b) => b.textContent?.includes('Reactivar'))!.click();
    await asentar(fixture);
    expect(filaDe(el, 'sergio.pardo@amason.es').textContent).toContain('activo');
    await firstValueFrom(auth.logout());
    const sergio = await firstValueFrom(auth.login({ email: 'sergio.pardo@amason.es', password: clave }));
    expect(sergio.mustChangePassword).toBe(true);
  });

  it('elimina definitivamente solo cuentas de baja y tras confirmarlo (P-08)', async () => {
    const { fixture, el } = await montar();
    await altaDe(el, fixture, { nombre: 'Temporal Prueba', correo: 'temporal@amason.es', rol: 'ALMACEN', dep: 'ALM' });
    boton(el, 'Cuenta de Temporal Prueba').click();
    await asentar(fixture);
    const btn = (t: string) => [...el.querySelectorAll<HTMLButtonElement>('app-user-account button')].find((b) => b.textContent?.includes(t));
    expect(btn('Eliminar')).toBeUndefined();
    btn('Dar de baja')!.click();
    await asentar(fixture);
    btn('Eliminar definitivamente')!.click();
    fixture.detectChanges();
    expect(filaDe(el, 'temporal@amason.es')).toBeDefined();
    btn('Sí, eliminar')!.click();
    await asentar(fixture);
    expect(filaDe(el, 'temporal@amason.es')).toBeUndefined();
    expect(el.querySelector('[role="status"]')?.textContent).toContain('eliminado definitivamente');
  });

  it('da de alta a un empleado con su ficha de RR. HH. enlazada, rellena con los datos de la cuenta (RF-04)', async () => {
    const { fixture, el } = await montar();
    expect(el.querySelector('#nu-dni')).toBeNull();
    await altaDe(el, fixture, { nombre: 'Paula Nueva Ruiz', correo: 'paula.nueva@amason.es', rol: 'LOGISTICA', dep: 'LOG', ficha: FICHA });
    expect(el.querySelector('app-new-user [role="alert"]')).toBeNull();
    const codigo = el.querySelector('#nu-ficha-hecha')?.textContent?.trim() ?? '';
    expect(codigo).toMatch(/^EMP-\d{6}$/);
    const cuenta = filaDe(el, 'paula.nueva@amason.es');
    expect(cuenta).toBeDefined();

    const rrhh = TestBed.inject(RrhhApi);
    const id = (await firstValueFrom(TestBed.inject(IdentApi).users())).datos.find((u) => u.email === 'paula.nueva@amason.es')!.id;
    const fichas = await firstValueFrom(rrhh.empleados({ usuario_id: id }));
    expect(fichas.total).toBe(1);
    expect(fichas.datos[0]).toEqual(expect.objectContaining({ codigo, nombre: 'Paula', apellidos: 'Nueva Ruiz', email_corporativo: 'paula.nueva@amason.es', departamento: 'LOG' }));

    // Con su cuenta, «Mi ficha» ya le sale.
    const auth = TestBed.inject(AuthService);
    const clave = el.querySelector('#nu-clave-hecha')?.textContent?.trim() ?? '';
    await firstValueFrom(auth.logout());
    await firstValueFrom(auth.login({ email: 'paula.nueva@amason.es', password: clave }));
    await firstValueFrom(auth.changePassword(clave, 'otra-clave-de-paula'));
    const mia = await firstValueFrom(rrhh.miFicha());
    expect(mia.empleado.codigo).toBe(codigo);
  });

  it('si la ficha falla, la cuenta se conserva y se reintenta solo la ficha', async () => {
    const { fixture, el } = await montar();
    await altaDe(el, fixture, { nombre: 'Rosa Reintento Gil', correo: 'rosa.reintento@amason.es', rol: 'VENTAS', dep: 'VENT', ficha: { ...FICHA, dni: '12345678A' } });
    expect(el.querySelector('app-new-user [role="alert"]')?.textContent).toContain('La cuenta ya está creada');
    expect(el.querySelector('#nu-dni')?.closest('.field')?.classList).toContain('bad');
    expect(filaDe(el, 'rosa.reintento@amason.es')).toBeDefined();
    elegir(el, '#nu-dni', '12345678Z');
    fixture.detectChanges();
    const enviar = el.querySelector<HTMLButtonElement>('app-new-user button[type="submit"]')!;
    expect(enviar.textContent).toContain('Crear la ficha');
    enviar.click();
    await asentar(fixture);
    expect(el.querySelector('#nu-ficha-hecha')?.textContent).toMatch(/^EMP-/);
    const cuentas = (await firstValueFrom(TestBed.inject(IdentApi).users())).datos.filter((u) => u.email === 'rosa.reintento@amason.es');
    expect(cuentas.length).toBe(1);
  });

  it('la cuenta de un empleado enseña su ficha o el enlace para crearla (RF-04)', async () => {
    const { fixture, el } = await montar();
    boton(el, 'Cuenta de Sergio Pardo Lozano').click();
    await asentar(fixture);
    const abrir = el.querySelector<HTMLAnchorElement>('#ua-ficha')!;
    expect(abrir.getAttribute('href')).toContain('ficha=3');
    expect(el.querySelector('app-user-account')?.textContent).toContain('EMP-000003');

    await altaDe(el, fixture, { nombre: 'Sin Ficha Aun', correo: 'sin.ficha@amason.es', rol: 'VENTAS', dep: 'VENT' });
    const id = (await firstValueFrom(TestBed.inject(IdentApi).users())).datos.find((u) => u.email === 'sin.ficha@amason.es')!.id;
    boton(el, 'Cuenta de Sin Ficha Aun').click();
    await asentar(fixture);
    const crear = el.querySelector<HTMLAnchorElement>('#ua-ficha-crear')!;
    expect(crear.getAttribute('href')).toContain(`cuenta=${id}`);
    expect(crear.getAttribute('href')).toContain('ficha=nuevo');
  });

  it('no deja darse de baja a uno mismo ni enseña ese botón', async () => {
    const { fixture, el } = await montar();
    boton(el, 'Cuenta de Irene Vidal Soto').click();
    await asentar(fixture);
    const textos = [...el.querySelectorAll('app-user-account button')].map((b) => b.textContent ?? '');
    expect(textos.some((t) => t.includes('Dar de baja'))).toBe(false);
    expect(el.querySelector('app-user-account')?.textContent).toContain('tu propia cuenta');
  });
});
