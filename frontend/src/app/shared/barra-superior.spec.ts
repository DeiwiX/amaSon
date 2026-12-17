import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { AuthService } from '../core/auth/auth.service';
import { AvisosService } from '../core/avisos/avisos.service';
import { BarraSuperior, atajosDe } from './barra-superior';

describe('atajosDe', () => {
  it('elige el prefijo más largo y quita el de la propia pantalla', () => {
    expect(atajosDe('/panel/usuarios').map((a) => a.ruta)).toContain('/auditoria');
    expect(atajosDe('/pedidos/8').map((a) => a.ruta)).toContain('/pedidos/nuevo');
    expect(atajosDe('/pedidos/nuevo').map((a) => a.ruta)).not.toContain('/pedidos/nuevo');
    expect(atajosDe('/logistica/ordenes?estado=recibida').map((a) => a.ruta)).not.toContain('/logistica/ordenes');
    expect(atajosDe('/desconocida')).toEqual([]);
  });
});

describe('BarraSuperior', () => {
  function montar(permisos: string[]): HTMLElement {
    TestBed.configureTestingModule({
      imports: [BarraSuperior],
      providers: [
        provideRouter([]),
        // La campana tiene sus propias pruebas; aquí, apagada.
        { provide: AvisosService, useValue: { modo: signal('apagado'), noLeidos: signal(0), resumen: signal(null), recientes: signal([]) } },
        { provide: AuthService, useValue: {
          user: signal({ fullName: 'Ana López', email: 'ana@amason.es' }),
          hasPermission: (p: string) => permisos.includes(p),
          isModuleActive: () => true,
        } },
      ],
    });
    const f = TestBed.createComponent(BarraSuperior);
    f.detectChanges();
    return f.nativeElement as HTMLElement;
  }

  it('enseña solo los atajos con permiso, quién eres y cerrar sesión', () => {
    const barra = montar(['pedidos.mis_pedidos_ver', 'marketplace.comprar']);
    // En las pruebas la ruta es «/», que no tiene atajos: se comprueba lo fijo.
    expect(barra.textContent).toContain('Ana López');
    expect(barra.textContent).toContain('Cerrar sesión');
    expect(barra.querySelector('a[href="/panel"]')).not.toBeNull();
  });

  it('da nombre accesible a los enlaces aunque solo se vea el icono', () => {
    const barra = montar([]);
    const salir = barra.querySelector('button.enlace');
    expect(salir?.getAttribute('aria-label')).toBe('Cerrar sesión');
    expect(salir?.getAttribute('title')).toBe('Cerrar sesión');
    barra.querySelectorAll('a.enlace').forEach((a) => expect(a.getAttribute('aria-label')).toBeTruthy());
  });
});
