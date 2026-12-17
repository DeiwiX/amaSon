import { alFaltarClave, fijarContenidos, imagen, olvidarContenidos, texto } from './contenidos';

/** Textos e imágenes desde la base de datos, con la copia del código de respaldo (RF-139, RN-27). */
describe('contenidos', () => {
  afterEach(() => {
    olvidarContenidos();
    alFaltarClave(null);
  });

  it('sin respuesta del servidor usa el respaldo y rellena las marcas', () => {
    expect(texto('panel.hola', 'Hola, {nombre}', { nombre: 'Laura' })).toBe('Hola, Laura');
    expect(imagen('comun.logotipo')).toBeNull();
  });

  it('con contenidos del servidor, manda el servidor; lo que falta se avisa y sale el respaldo', () => {
    const faltan: string[] = [];
    alFaltarClave((k) => faltan.push(k));
    fijarContenidos({ 'acceso.titulo': 'Entrar en amaSón' }, { 'comun.logotipo': { url: '/api/v1/contenidos/imagenes/comun.logotipo' } });
    expect(texto('acceso.titulo', 'Otro')).toBe('Entrar en amaSón');
    expect(texto('acceso.nueva', 'Respaldo')).toBe('Respaldo');
    expect(faltan).toEqual(['acceso.nueva']);
    expect(imagen('comun.logotipo')?.url).toContain('comun.logotipo');
  });
});
