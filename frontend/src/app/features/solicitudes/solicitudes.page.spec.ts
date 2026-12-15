import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { MailApi } from '../mail/data/mail.api';
import { SolicitudesPage } from './solicitudes.page';

/** QA · Solicitudes de colaboración: cola, responder, aceptar (y escribirle después) y rechazar (RF-98, RF-95, RN-16). */
describe('SolicitudesPage (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([{ path: 'solicitudes', component: SolicitudesPage }]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(email = 'irene.vidal@amason.es') {
    await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl('/solicitudes', SolicitudesPage);
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    harness.detectChanges();
    await harness.fixture.whenStable();
    await new Promise((r) => setTimeout(r, 0));
    harness.detectChanges();
  }

  function escribir(el: HTMLElement, id: string, valor: string) {
    const input = el.querySelector<HTMLInputElement | HTMLTextAreaElement>(`#${id}`)!;
    input.value = valor;
    input.dispatchEvent(new Event('input'));
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  async function abrirSolicitud(el: HTMLElement, nombre: string) {
    (el.querySelector(`button[aria-label="Abrir la solicitud de ${nombre}"]`) as HTMLButtonElement).click();
    await estable();
  }

  it('lista primero las pendientes y deja ver todas', async () => {
    const el = await abrir();
    expect(el.querySelector('h1')?.textContent).toContain('Solicitudes');
    expect(el.querySelectorAll('tbody tr').length).toBe(2);
    expect(el.querySelector('tbody')?.textContent).toContain('Queremos vender nuestros productos con vosotros');
    const estado = el.querySelector<HTMLSelectElement>('#s-estado')!;
    estado.value = '';
    estado.dispatchEvent(new Event('change'));
    await estable();
    expect(el.querySelectorAll('tbody tr').length).toBe(3);
  });

  it('responde, acepta como proveedor y después se le puede escribir desde el correo', async () => {
    const el = await abrir();
    await abrirSolicitud(el, 'Distribuciones Ejemplo, S. L.');
    expect(el.querySelector('.hilo')?.textContent).toContain('Somos una distribuidora');

    // Antes de aceptarla, el correo no le llega (RN-19).
    const mail = TestBed.inject(MailApi);
    const correo = { to: ['contacto@distribuciones.example'], subject: 'Bienvenidos', bodyText: 'Hola.' };
    await expect(firstValueFrom(mail.send(correo))).rejects.toBeTruthy();

    escribir(el, 'sf-respuesta', 'Gracias. ¿Nos pasáis vuestro CIF?');
    el.querySelector('form[aria-label="Responder al solicitante"]')!.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('app-solicitud-ficha [role="status"]')?.textContent).toContain('Respuesta enviada');
    expect(el.querySelector('.hilo')?.textContent).toContain('¿Nos pasáis vuestro CIF?');

    boton(el, 'Aceptar').click();
    await estable();
    (el.querySelector('input[name="sf-tipo"][value="proveedor"]') as HTMLInputElement).dispatchEvent(new Event('change'));
    for (const [id, v] of [
      ['sf-doc', 'A58818501'], ['sf-tel', '955 123 456'], ['sf-l1', 'Polígono Ejemplo, nave 2'], ['sf-cp', '41016'], ['sf-loc', 'Sevilla'], ['sf-prov', 'Sevilla'],
    ]) escribir(el, id, v);
    el.querySelector('form[aria-label="Aceptar la solicitud"]')!.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('app-solicitud-ficha [role="status"]')?.textContent).toContain('proveedor con el código PRV-000004');
    expect(el.querySelector('a[href^="/correo?para="]')?.getAttribute('href')).toContain('contacto@distribuciones.example');

    // Ya es colaborador validado: el correo sale (RF-95).
    await expect(firstValueFrom(mail.send(correo))).resolves.toBeTruthy();
  });

  it('rechazar exige motivo y deja la solicitud resuelta', async () => {
    const el = await abrir();
    await abrirSolicitud(el, 'Distribuciones Ejemplo, S. L.');
    boton(el, 'Rechazar').click();
    await estable();
    const form = el.querySelector('form[aria-label="Rechazar la solicitud"]')!;
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('app-solicitud-ficha [role="alert"]')?.textContent).toContain('Motivo');
    escribir(el, 'sf-motivo', 'No trabajamos ese sector.');
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('.ficha')?.textContent).toContain('Rechazada');
    expect(el.querySelector('form[aria-label="Responder al solicitante"]')).toBeNull();
  });

  it('quien solo puede verlas no tiene los botones de resolver', async () => {
    const el = await abrir();
    const auth = TestBed.inject(AuthService);
    const original = auth.hasPermission.bind(auth);
    vi.spyOn(auth, 'hasPermission').mockImplementation((p: string) => p !== 'terceros.solicitudes_resolver' && original(p));
    await abrirSolicitud(el, 'Distribuciones Ejemplo, S. L.');
    expect(el.querySelector('form[aria-label="Responder al solicitante"]')).toBeNull();
  });
});
