import { Route } from '@angular/router';
import { routes } from '../../app.routes';
import { User } from '../../core/auth/auth.models';
import { permittedModules } from '../../core/auth/app-modules';

/**
 * QA · Envíos directos, rutas del portal (T-ENV-H06; RF-14, RF-70, RF-145, RNF-05)
 * [PROPUESTA · RL2] [PROVISIONAL · PI-112]. Cada ruta pide el permiso de lo que hace, el mismo
 * que exige el servidor: consultar (`envios.mis_envios_ver`) no es contratar
 * (`envios.mis_envios_contratar`). La interfaz solo oculta; protege el servidor.
 */
describe('Envíos directos · permisos de las rutas (QA)', () => {
  const permiso = (path: string) => (routes.find((r: Route) => r.path === path)?.data?.['permission'] ?? null) as string | null;

  // T-ENV-H06
  it('RF-145: enviar un paquete pide el permiso de contratar (T-ENV-H06)', () => {
    expect(permiso('mis-envios/nuevo')).toBe('envios.mis_envios_contratar');
  });

  // T-ENV-H06 · QA-37
  it.skip('QA-37: la lista y la ficha de mis envíos piden el permiso de consultar, como el servidor (T-ENV-H06)', () => {
    expect(permiso('mis-envios')).toBe('envios.mis_envios_ver');
    expect(permiso('mis-envios/:id')).toBe('envios.mis_envios_ver');
  });

  // T-ENV-H06 · QA-37
  it.skip('QA-37: quien solo puede consultar sus envíos ve «Mis envíos» en el menú (T-ENV-H06)', () => {
    const soloConsulta = { permissions: ['envios.mis_envios_ver'] } as unknown as User;
    expect(permittedModules(soloConsulta).map((m) => m.id)).toContain('mis-envios');
  });
});
