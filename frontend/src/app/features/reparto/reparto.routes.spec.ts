import { Route } from '@angular/router';
import { routes } from '../../app.routes';
import { User } from '../../core/auth/auth.models';
import { permittedModules } from '../../core/auth/app-modules';

/**
 * QA · Reparto, rutas y menú (T-REP-G; RF-14, RF-40, RF-48, RNF-05, PI-34, ADR-0023).
 * Cada pantalla pide el permiso de lo que hace, el mismo que exige el servidor: ver la ruta
 * (`reparto.mis_rutas_ver`) no es registrar entregas (`reparto.mis_entregas_registrar`).
 * La interfaz solo oculta; protege el servidor.
 */
describe('Reparto · permisos de las rutas (QA)', () => {
  const ruta = (path: string) => routes.find((r: Route) => r.path === path);
  const permiso = (path: string) => (ruta(path)?.data?.['permission'] ?? null) as string | null;
  const menu = (permissions: string[]) => permittedModules({ permissions } as unknown as User).map((m) => m.id);

  // T-REP-G01
  it('RF-49: escanear bultos pide el permiso de registrar entregas (T-REP-G01)', () => {
    expect(permiso('reparto/escanear')).toBe('reparto.mis_entregas_registrar');
    expect(menu(['reparto.mis_entregas_registrar'])).toContain('escaneo');
    expect(menu(['reparto.mis_rutas_ver'])).not.toContain('escaneo');
  });

  // T-REP-G02 · QA-40
  it.skip('QA-40: «Mi reparto» pide el permiso de ver sus rutas, como /reparto/mis-rutas (T-REP-G02)', () => {
    expect(permiso('reparto')).toBe('reparto.mis_rutas_ver');
  });

  // T-REP-G03 · QA-41
  it.skip('QA-41: existe la pantalla «Tráfico» para encender el simulador y sale en el menú (T-REP-G03, PI-34)', () => {
    expect(routes.some((r: Route) => /trafico/.test(r.path ?? ''))).toBe(true);
    expect(menu(['reparto.rutas_ver'])).toContain('trafico');
  });
});
