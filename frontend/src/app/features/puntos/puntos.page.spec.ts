import { TestBed } from '@angular/core/testing';
import { HttpClient } from '@angular/common/http';
import { provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import { firstValueFrom } from 'rxjs';
import { provideApi } from '../../core/api/provide-api';
import { AuthService } from '../../core/auth/auth.service';
import { MockBackend } from '../../core/mock/mock-backend';
import { MOCK_PASSWORD } from '../../core/mock/mock-data';
import { MOCK_SETUP } from '../../core/mock/mock-setup';
import { PuntosDisponiblesPage } from './disponibles.page';
import { MiPuntoPage } from './mi-punto.page';
import { PuntoFicha, PuntosApi, Turno, cambiosDePunto, formularioDe } from './puntos.api';
import { PuntosPage } from './puntos.page';
import { diaDeHoy, errorHorario, turnosDelDia } from './puntos.textos';

/** QA · Puntos de recogida, Mi punto y puntos disponibles (RF-58, RF-63, RN-13, P-14, PI-43 a PI-47). Datos ficticios. */
describe('Puntos de recogida (QA)', () => {
  let harness: RouterTestingHarness;

  beforeEach(async () => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([
          { path: 'puntos', component: PuntosPage },
          { path: 'mi-punto', component: MiPuntoPage },
          { path: 'puntos-disponibles', component: PuntosDisponiblesPage },
        ]),
        provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
      ],
    });
    TestBed.inject(MockBackend).latencyMs = 0;
    TestBed.inject(MockBackend).reset();
    await firstValueFrom(TestBed.inject(AuthService).loadModules());
  });

  async function abrir(url: string, email: string | null) {
    if (email) await firstValueFrom(TestBed.inject(AuthService).login({ email, password: MOCK_PASSWORD }));
    harness = await RouterTestingHarness.create();
    await harness.navigateByUrl(url);
    await estable();
    return harness.routeNativeElement as HTMLElement;
  }

  async function estable() {
    for (let i = 0; i < 3; i++) {
      harness.detectChanges();
      await harness.fixture.whenStable();
      await new Promise((r) => setTimeout(r, 0));
    }
    harness.detectChanges();
  }

  function boton(el: HTMLElement, texto: string): HTMLButtonElement {
    const b = [...el.querySelectorAll('button')].find((x) => x.textContent?.trim().startsWith(texto));
    if (!b) throw new Error(`No hay botón «${texto}»`);
    return b as HTMLButtonElement;
  }

  async function ficha(el: HTMLElement, nombre: string) {
    const fila = [...el.querySelectorAll('tbody tr')].find((r) => r.textContent?.includes(nombre))!;
    (fila.querySelector('button') as HTMLButtonElement).click();
    await estable();
  }

  it('lista los puntos de alta y distingue los que no se ofrecen a clientes (RF-58)', async () => {
    const el = await abrir('/puntos', 'ernesto.cazzo@amason.es');
    const filas = [...el.querySelectorAll('tbody tr')];
    expect(filas.length).toBe(3);
    expect(filas.find((r) => r.textContent?.includes('Librería Centro'))!.textContent).toContain('Desactivado');
    expect(el.textContent).not.toContain('Ferretería Churriana');
  });

  it('desactiva y vuelve a ofrecer un punto; los clientes dejan de verlo', async () => {
    const el = await abrir('/puntos', 'ernesto.cazzo@amason.es');
    await ficha(el, 'Kiosco El Palo');
    boton(el, 'Dejar de ofrecer').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('ya no se ofrece');
    const api = TestBed.inject(PuntosApi);
    const disp = await firstValueFrom(api.disponibles({}));
    expect(disp.datos.map((p) => p.nombre_comercio)).toEqual(['Estanco Teatinos (ficticio)']);
    boton(el, 'Volver a ofrecer').click();
    await estable();
    expect((await firstValueFrom(api.disponibles({}))).total).toBe(2);
  });

  it('modifica condiciones y horario enviando solo lo cambiado', async () => {
    const el = await abrir('/puntos', 'ernesto.cazzo@amason.es');
    await ficha(el, 'Kiosco El Palo');
    boton(el, 'Modificar').click();
    await estable();
    const capacidad = [...el.querySelectorAll('label')].find((l) => l.textContent?.startsWith('Capacidad'))!.querySelector('input')!;
    capacidad.value = '30';
    capacidad.dispatchEvent(new Event('input'));
    boton(el, 'Vaciar el horario').click();
    await estable();
    boton(el, 'Guardar').click();
    await estable();
    const f = await firstValueFrom(TestBed.inject(PuntosApi).ficha('2'));
    expect(f.capacidad_maxima).toBe(30);
    expect(f.horarios).toEqual([]);
    expect(f.telefono).toBe('952000222');
    expect(el.textContent).toContain('30 paquetes');
    expect(el.querySelector('.ficha.semana')?.textContent).toContain('Cerrado');
  });

  it('da de baja, reactiva y elimina con confirmación en la propia ficha (P-08)', async () => {
    const el = await abrir('/puntos', 'ernesto.cazzo@amason.es');
    await ficha(el, 'Librería Centro');
    boton(el, 'Dar de baja').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('dado de baja');
    expect(boton(el, 'Reactivar')).toBeTruthy();
    boton(el, 'Eliminar').click();
    await estable();
    expect(boton(el, 'Sí, eliminar para siempre')).toBeTruthy();
    boton(el, 'Sí, eliminar para siempre').click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain('eliminado');
    await expect(firstValueFrom(TestBed.inject(PuntosApi).ficha('3'))).rejects.toBeTruthy();
  });

  it('vincula una cuenta de comercio y solo ofrece cuentas de tipo comercio (P-14)', async () => {
    const el = await abrir('/puntos', 'ernesto.cazzo@amason.es');
    await ficha(el, 'Kiosco El Palo');
    expect(el.textContent).toContain('Sin cuenta');
    boton(el, 'Vincular una cuenta').click();
    await estable();
    const cuentas = [...el.querySelectorAll('.cuentas li')];
    expect(cuentas.length).toBe(1);
    expect(cuentas[0].textContent).toContain('comercio@ejemplo.test');
    (cuentas[0].querySelector('button') as HTMLButtonElement).click();
    await estable();
    // La cuenta ya es del estanco: el servidor no deja vincularla a otro punto.
    expect(el.querySelector('.error')?.textContent).toContain('otro punto');
  });

  it('acepta una solicitud como punto de recogida y la marca aceptada (RN-13)', async () => {
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'ernesto.cazzo@amason.es', password: MOCK_PASSWORD }));
    const http = TestBed.inject(HttpClient);
    const creado = await firstValueFrom(http.post<{ id: string; codigo: string }>('/api/v1/puntos/puntos', {
      solicitud_id: '2', documento_fiscal: '12345678Z', capacidad_maxima: 20,
      direccion: { linea1: 'Calle Ficticia, 1', codigo_postal: '41001', localidad: 'Sevilla', provincia: 'Sevilla' },
      horarios: [{ dia_semana: 1, apertura: '10:00', cierre: '13:00' }],
    }));
    expect(creado.codigo).toMatch(/^PUN-\d{6}$/);
    const f = await firstValueFrom(TestBed.inject(PuntosApi).ficha(creado.id));
    expect(f.email).toBe('papeleria@prueba.example');
    expect(f.dias_custodia).toBe(3);
    const otra = firstValueFrom(http.post('/api/v1/puntos/puntos', { solicitud_id: '2', documento_fiscal: '12345678Z', capacidad_maxima: 1, direccion: {} }));
    await expect(otra).rejects.toBeTruthy();
  });

  it('«Mi punto» enseña al comercio su horario y condiciones, sin editar', async () => {
    const el = await abrir('/mi-punto', 'comercio@ejemplo.test');
    expect(el.textContent).toContain('Estanco Teatinos (ficticio)');
    expect(el.textContent).toContain('Los clientes pueden elegir tu punto');
    expect(el.textContent).toContain('3 días');
    expect(el.querySelectorAll('.ficha.semana div').length).toBe(7);
    // Contadores de la hoja del cliente (21 dic): servicios, entregados y recogidos.
    expect(el.textContent).toContain('Actividad del punto');
    expect(el.querySelectorAll('.ficha.contadores .cifra').length).toBe(3);
    expect([...el.querySelectorAll('button')].some((b) => b.textContent?.includes('Modificar'))).toBe(false);
    // Al entrar, todos van a «Mi panel» (18 dic); «Mi punto» sigue en el menú.
    expect(TestBed.inject(AuthService).homeUrl()).toBe('/panel');
  });

  it('«Mi punto» lista los paquetes y registra llegada y entrega con DNI y firma (RF-64, PI-45, PI-48, P-14)', async () => {
    const el = await abrir('/mi-punto', 'comercio@ejemplo.test');
    const filas = () => [...el.querySelectorAll('.paquetes-punto tbody tr')].map((r) => r.textContent ?? '');
    // Primero los que esperan (uno con el plazo vencido), después el que viene y el recogido.
    expect(filas().length).toBe(4);
    expect(filas()[0]).toContain('En tu punto');
    expect(filas().some((f) => f.includes('Plazo vencido'))).toBe(true);
    expect(filas()[2]).toContain('En reparto hacia tu punto');
    expect(filas()[3]).toContain('Recogido');
    // P-14: ni teléfono ni dirección del destinatario.
    expect(el.querySelector('.paquetes-punto')?.textContent).not.toMatch(/\d{3} \d{3} \d{3}|Calle/);

    // Llega el que venía en reparto.
    const llegada = [...el.querySelectorAll('.paquetes-punto tbody tr')].find((r) => r.textContent?.includes('En reparto hacia'))!;
    const codigo = llegada.querySelector('.mono')!.textContent!.trim();
    (llegada.querySelector('button') as HTMLButtonElement).click();
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain(`Paquete ${codigo} en tu punto`);
    expect(filas().filter((f) => f.includes('En tu punto')).length).toBe(3);

    // Entrega: sin firma no se puede; con DNI mal, el servidor lo rechaza; bien, queda recogido.
    const fila = () => [...el.querySelectorAll('.paquetes-punto tbody tr')].find((r) => r.textContent?.includes(codigo))!;
    boton(fila() as HTMLElement, 'Entregar').click();
    await estable();
    const form = el.querySelector<HTMLFormElement>('form.entrega')!;
    const escribir = (name: string, v: string) => {
      const i = form.querySelector<HTMLInputElement>(`input[name="${name}"]`)!;
      i.value = v;
      i.dispatchEvent(new Event('input'));
    };
    escribir('nombre', 'Marta Ficticia Ruiz');
    escribir('documento', '12345678A');
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('.paquetes-punto .error')?.textContent).toContain('Faltan');
    // La firma la emite el recuadro: se simula su salida.
    (harness.fixture.debugElement.query((d) => d.name === 'app-signature-pad').componentInstance as { signed: { emit(v: string): void } })
      .signed.emit('data:image/png;base64,iVBORw0KGgo=');
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('.paquetes-punto .error')?.textContent).toContain('documento');
    escribir('documento', '12345678-z');
    form.dispatchEvent(new Event('submit'));
    await estable();
    expect(el.querySelector('.notice')?.textContent).toContain(`Paquete ${codigo} entregado a Marta Ficticia Ruiz`);
    expect(fila().textContent).toContain('Recogido');
  });

  it('«Mi punto» avisa si la cuenta no está vinculada', async () => {
    const backend = TestBed.inject(MockBackend);
    const el0 = await abrir('/puntos', 'ernesto.cazzo@amason.es');
    await ficha(el0, 'Estanco Teatinos');
    boton(el0, 'Desvincular').click();
    await estable();
    await firstValueFrom(TestBed.inject(AuthService).logout());
    backend.latencyMs = 0;
    await firstValueFrom(TestBed.inject(AuthService).login({ email: 'comercio@ejemplo.test', password: MOCK_PASSWORD }));
    await harness.navigateByUrl('/mi-punto');
    await estable();
    const el = harness.routeNativeElement as HTMLElement;
    expect(el.textContent).toContain('todavía no está vinculada');
  });

  it('los puntos disponibles son públicos y se buscan por código postal o localidad (RF-63)', async () => {
    const el = await abrir('/puntos-disponibles', null);
    expect(el.querySelectorAll('.punto').length).toBe(2);
    const input = el.querySelector<HTMLInputElement>('app-selector-punto input')!;
    input.value = '29017';
    input.dispatchEvent(new Event('input'));
    el.querySelector<HTMLFormElement>('app-selector-punto form')!.dispatchEvent(new Event('submit'));
    await estable();
    const puntos = [...el.querySelectorAll('.punto')];
    expect(puntos.length).toBe(1);
    expect(puntos[0].textContent).toContain('Kiosco El Palo');
    expect(puntos[0].querySelector('a')?.getAttribute('href')).toContain('openstreetmap.org');
    expect(el.textContent).not.toContain('kiosco@elpalo.example');
  });
});

describe('Puntos: funciones', () => {
  const t = (dia_semana: number, apertura: string, cierre: string): Turno => ({ dia_semana, apertura, cierre });

  it('comprueba el horario como el servidor', () => {
    expect(errorHorario([t(1, '09:00', '14:00'), t(1, '14:00', '18:00')])).toBeNull();
    expect(errorHorario([t(1, '09:00', '14:00'), t(1, '13:00', '18:00')])).toContain('solapan');
    expect(errorHorario([t(2, '14:00', '09:00')])).toContain('posterior');
    expect(errorHorario([t(3, '9:00', '14:00')])).toContain('HH:MM');
    expect(errorHorario([1, 2, 3, 4, 5].map((h) => t(5, `0${h}:00`, `0${h}:30`)))).toContain('4 turnos');
  });

  it('pinta los turnos de un día y sabe qué día es hoy', () => {
    expect(turnosDelDia([t(1, '17:00', '20:00'), t(1, '09:00', '13:00')], 1)).toBe('09:00–13:00, 17:00–20:00');
    expect(turnosDelDia([], 7)).toBe('Cerrado');
    expect(diaDeHoy(new Date(2026, 11, 20))).toBe(7);
    expect(diaDeHoy(new Date(2026, 11, 21))).toBe(1);
  });

  it('solo manda en el PATCH lo que cambia', () => {
    const f: PuntoFicha = {
      id: '1', codigo: 'PUN-000001', nombre_comercio: 'Uno', documento_fiscal: 'B00000011', persona_contacto: 'Ana', email: 'a@b.example',
      telefono: '952000000', direccion: { linea1: 'Calle 1', linea2: null, codigo_postal: '29010', localidad: 'Málaga', provincia: 'Málaga', pais: 'ES' },
      solicitud_id: '9', usuario_id: null, capacidad_maxima: 40, dias_custodia: 3, comision: { centimos: 50, moneda: 'EUR' }, activo: true,
      estado: 'alta', fecha_alta: '2026-12-14', horarios: [t(1, '09:00', '14:00')],
    };
    const d = formularioDe(f);
    expect(d.comision).toBe('0,50');
    expect(cambiosDePunto(f, d, [t(1, '09:00', '14:00')])).toEqual({});
    expect(cambiosDePunto(f, { ...d, telefono: '', comision: '0,75' }, f.horarios)).toEqual({ telefono: '', comision: { centimos: 75, moneda: 'EUR' } });
    expect(cambiosDePunto(f, { ...d, localidad: 'Churriana' }, f.horarios)['direccion']).toEqual(expect.objectContaining({ localidad: 'Churriana' }));
  });
});
