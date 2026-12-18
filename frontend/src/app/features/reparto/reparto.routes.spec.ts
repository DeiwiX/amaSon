import { Route } from '@angular/router';
import { routes } from '../../app.routes';
import { User } from '../../core/auth/auth.models';
import { permittedModules } from '../../core/auth/app-modules';

/**
 * QA · Reparto, rutas y menú (T-REP-H; RF-14, RF-16, RF-21, RF-49, RNF-05, §8.1 P-15, PI-34, ADR-0023).
 * Cada pantalla pide el permiso de lo que hace, el mismo que exige el servidor: ver la ruta
 * (`reparto.mis_rutas_ver`) no es registrar entregas (`reparto.mis_entregas_registrar`).
 * La interfaz solo oculta; protege el servidor.
 */
describe('Reparto · permisos de las rutas (QA)', () => {
  const ruta = (path: string) => routes.find((r: Route) => r.path === path);
  const permiso = (path: string) => (ruta(path)?.data?.['permission'] ?? null) as string | null;
  const menu = (permissions: string[]) => permittedModules({ permissions } as unknown as User).map((m) => m.id);

  // T-REP-H02 · RF-21, RF-49
  it('RF-49: escanear bultos pide el permiso de registrar entregas (T-REP-H02)', () => {
    expect(permiso('reparto/escanear')).toBe('reparto.mis_entregas_registrar');
    expect(menu(['reparto.mis_entregas_registrar'])).toContain('escaneo');
    expect(menu(['reparto.mis_rutas_ver'])).not.toContain('escaneo');
  });

  // T-REP-H07 · QA-40 · RF-49, §8.1 P-15 (matriz: reparto.mis_rutas_ver y reparto.mis_entregas_registrar)
  it.skip('QA-40: «Mi reparto» pide el permiso de ver sus rutas, como /reparto/mis-rutas (T-REP-H07)', () => {
    expect(permiso('reparto')).toBe('reparto.mis_rutas_ver');
  });

  // T-REP-H05 · QA-41 · PI-34, ADR-0023
  it.skip('QA-41: existe la pantalla «Tráfico» para encender el simulador y sale en el menú (T-REP-H05, PI-34)', () => {
    expect(routes.some((r: Route) => /trafico/.test(r.path ?? ''))).toBe(true);
    expect(menu(['reparto.rutas_ver'])).toContain('trafico');
  });
});
