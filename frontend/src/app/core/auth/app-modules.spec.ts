import { User } from './auth.models';
import { APP_MODULES, permittedModules, visibleModules } from './app-modules';

/** Usuario mínimo con los permisos dados; el resto de campos no los mira permittedModules. */
const usuario = (permissions: string[]) => ({ permissions }) as unknown as User;
const ids = (permissions: string[]) => permittedModules(usuario(permissions)).map((m) => m.id);

describe('permittedModules', () => {
  it('no repite «Envíos»: solo queda la bandeja de órdenes, con ese nombre', () => {
    const mods = permittedModules(usuario(['envios.envios_ver', 'envios.mis_envios_ver', 'envios.ordenes_ver']));
    expect(mods.filter((m) => m.backendModule === 'envios').map((m) => [m.id, m.title])).toEqual([['ordenes-envio', 'Envíos']]);
  });

  it('el cliente ve «Mis documentos»', () => {
    expect(ids(['docs.mi_zona_usar'])).toContain('mis-documentos');
  });

  it('quien ve «Documentos» no ve además «Mis documentos»', () => {
    const v = ids(['docs.documentos_ver', 'docs.mi_zona_usar']);
    expect(v).toContain('documentos');
    expect(v).not.toContain('mis-documentos');
  });
});

describe('visibleModules', () => {
  const todos = usuario([...new Set(APP_MODULES.flatMap((m) => [m.permission, ...(m.alsoWith ?? [])]))]);

  it('toda opción del menú y del panel abre su propia pantalla, nunca «Mi panel» (18 dic)', () => {
    expect(APP_MODULES.filter((m) => !m.route).map((m) => m.id)).toEqual([]);
  });

  it('con el reparto del servidor real no ofrece «Escanear bultos», que solo funciona con el simulado', () => {
    expect(visibleModules(todos, null, []).map((m) => m.id)).not.toContain('escaneo');
    expect(visibleModules(todos, ['reparto'], []).map((m) => m.id)).not.toContain('escaneo');
    expect(visibleModules(todos, ['reparto'], ['reparto']).map((m) => m.id)).toContain('escaneo');
  });
});
