import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { ApplicationRef } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MailPage } from './mail.page';

/**
 * Espera a que la aplicación termine lo que tiene en marcha (peticiones al simulado incluidas). Antes
 * se esperaban 20 ms fijos: con el equipo cargado o el simulado lento, la respuesta podía no haber
 * llegado todavía y la prueba fallaba de vez en cuando.
 */
const settle = () => TestBed.inject(ApplicationRef).whenStable();

describe('MailPage (con backend simulado)', () => {
  beforeEach(async () => {
    TestBed.configureTestingModule({
      imports: [MailPage],
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    const backend = TestBed.inject(MockBackend);
    backend.latencyMs = 0;
    backend.reset();
    await firstValueFrom(
      TestBed.inject(AuthService).login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }),
    );
  });

  async function render() {
    const fixture = TestBed.createComponent(MailPage);
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();
    return { fixture, el: fixture.nativeElement as HTMLElement };
  }

  it('muestra las carpetas y la bandeja de entrada', async () => {
    const { el } = await render();
    expect(el.querySelectorAll('.folder').length).toBe(6);
    expect(el.querySelectorAll('app-message-list .row').length).toBe(6);
    expect(el.querySelectorAll('app-message-list .row.unread').length).toBe(3);
  });

  it('abre un correo, lo marca como leído y actualiza el contador', async () => {
    const { fixture, el } = await render();
    (el.querySelector('app-message-list .row .main') as HTMLButtonElement).click();
    await settle();
    fixture.detectChanges();
    await settle();
    fixture.detectChanges();

    expect(el.querySelector('app-message-view h2')?.textContent).toContain('PED-2041');
    expect(el.querySelector('app-side-nav .badge')?.textContent?.trim()).toBe('2');
  });

  it('mueve un correo a la papelera desde el panel de lectura', async () => {
    const { fixture, el } = await render();
    (el.querySelector('app-message-list .row .main') as HTMLButtonElement).click();
    await settle();
    fixture.detectChanges();
    const trash = [...el.querySelectorAll('app-message-view .tool')].find((b) => b.textContent?.includes('Eliminar')) as HTMLButtonElement;
    trash.click();
    await settle();
    fixture.detectChanges();

    expect(el.querySelectorAll('app-message-list .row').length).toBe(5);
    expect(el.querySelector('.toast')?.textContent).toContain('papelera');
  });
});
