import { User } from './auth.models';
import { permittedModules } from './app-modules';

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
