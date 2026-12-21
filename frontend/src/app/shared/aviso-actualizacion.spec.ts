import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { Actualizacion } from '../core/api/actualizacion';
import { ServidorConectado } from '../core/api/servidor-conectado';
import { AvisoActualizacion } from './aviso-actualizacion';

/** QA · núcleo del frontend (T-FE-N04, ADR-0019): aviso de actualización del escritorio conectado. */
describe('AvisoActualizacion (T-FE-N04)', () => {
  function montar() {
    // El aviso solo pinta el estado de la actualización: sin servidor encontrado, no se busca nada.
    TestBed.configureTestingModule({
      imports: [AvisoActualizacion],
      providers: [
        {
          provide: ServidorConectado,
          useValue: { direccion: signal<string | null>(null), estado: signal('buscando') },
        },
      ],
    });
    const act = TestBed.inject(Actualizacion);
    const fixture = TestBed.createComponent(AvisoActualizacion);
    fixture.detectChanges();
    const el = fixture.nativeElement as HTMLElement;
    return { act, fixture, el };
  }

  it('ADR-0019: sin versión nueva no tapa la aplicación (T-FE-N04)', () => {
    const { el } = montar();
    expect(el.querySelector('.fondo')).toBeNull();
  });

  it('ADR-0019: mientras se instala, avisa con la versión nueva y que la app se volverá a abrir (T-FE-N04)', () => {
    const { act, fixture, el } = montar();
    act.estado.set({ tipo: 'instalando', version: '0.1.420' });
    fixture.detectChanges();
    const aviso = el.querySelector('[role="status"]');
    expect(aviso?.textContent).toContain('0.1.420');
    expect(aviso?.textContent).toContain('se volverá a abrir sola');
    expect(aviso?.getAttribute('aria-live')).toBe('polite');
  });

  it('ADR-0019: si la instalación falla, explica el motivo y deja seguir con la versión instalada (T-FE-N04)', () => {
    const { act, fixture, el } = montar();
    act.estado.set({ tipo: 'error', mensaje: 'La firma de la actualización no es válida.' });
    fixture.detectChanges();
    const dialogo = el.querySelector('[role="alertdialog"]');
    expect(dialogo?.getAttribute('aria-label')).toBe('No se ha podido actualizar');
    expect(dialogo?.textContent).toContain('La firma de la actualización no es válida.');
    const seguir = dialogo!.querySelector<HTMLButtonElement>('button')!;
    expect(seguir.textContent).toContain('Seguir con esta versión');
    seguir.click();
    fixture.detectChanges();
    expect(act.estado().tipo).toBe('nada');
    expect(el.querySelector('.fondo')).toBeNull();
  });
});
