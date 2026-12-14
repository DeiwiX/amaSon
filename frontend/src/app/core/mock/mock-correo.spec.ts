import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { MailApi } from '../../features/mail/data/mail.api';
import { provideApi } from '../api/provide-api';
import { AuthService } from '../auth/auth.service';
import { MockBackend } from './mock-backend';
import { MOCK_PASSWORD } from './mock-data';
import { MOCK_SETUP } from './mock-setup';

/** Correo simulado: cada cuenta tiene su buzón y lo enviado llega al de los destinatarios. */
describe('Correo simulado entre cuentas', () => {
  let auth: AuthService;
  let mail: MailApi;

  const entrar = (email: string) => firstValueFrom(auth.login({ email, password: MOCK_PASSWORD }));
  const salir = () => firstValueFrom(auth.logout());
  const recibidos = async () => (await firstValueFrom(mail.list({ folder: 'inbox' }))).items;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [provideRouter([]), provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP })],
    });
    const backend = TestBed.inject(MockBackend);
    backend.latencyMs = 0;
    backend.reset();
    auth = TestBed.inject(AuthService);
    mail = TestBed.inject(MailApi);
  });

  it('lo que Ernesto envía a Lucía aparece sin leer en la bandeja de Lucía', async () => {
    await entrar('ernesto.cazzo@amason.es');
    await firstValueFrom(mail.send({ to: ['lucia.moreno@amason.es'], subject: 'Prueba de entrega', bodyText: 'Hola, Lucía.' }));
    await salir();

    await entrar('lucia.moreno@amason.es');
    const [m] = await recibidos();
    expect(m.subject).toBe('Prueba de entrega');
    expect(m.from.email).toBe('ernesto.cazzo@amason.es');
    expect(m.isRead).toBe(false);
    expect((await firstValueFrom(mail.unreadCount())).total).toBe(1);
  });

  it('cada cuenta ve solo su buzón y la copia oculta no se enseña al destinatario', async () => {
    await entrar('lucia.moreno@amason.es');
    expect(await recibidos()).toEqual([]);
    await firstValueFrom(mail.send({ to: ['sergio.pardo@amason.es'], bcc: ['ernesto.cazzo@amason.es'], subject: 'Con copia oculta', bodyText: '.' }));
    await salir();

    await entrar('sergio.pardo@amason.es');
    const [m] = await recibidos();
    expect((await firstValueFrom(mail.get(m.id))).bcc).toEqual([]);
    await salir();

    await entrar('ernesto.cazzo@amason.es');
    const suyos = await recibidos();
    expect(suyos.some((x) => x.subject === 'Con copia oculta')).toBe(true);
    expect(suyos.length).toBe(7);
  });

  it('leer o borrar en un buzón no cambia la copia de los demás', async () => {
    await entrar('ernesto.cazzo@amason.es');
    const enviado = await firstValueFrom(mail.send({ to: ['lucia.moreno@amason.es'], subject: 'Independiente', bodyText: '.' }));
    await firstValueFrom(mail.moveTo(enviado.id, 'trash'));
    await salir();

    await entrar('lucia.moreno@amason.es');
    const [m] = await recibidos();
    expect(m.subject).toBe('Independiente');
    expect(m.folderId).toBe('inbox');
  });
});
