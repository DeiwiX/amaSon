import { aNumero, aSerie, calculadora, deSerie, guardarExcel, leerExcel, xlsxMinimo } from './excel';
import { evaluar } from './formulas';
import { escribirCsv, escribirTexto, leerCsv, leerTexto, separadorCsv } from './texto';
import { claseDe } from './clase';
import { docxMinimo, guardarWord, leerWord } from './word';
import { escribirZip, leerZip, zipSinComprimir } from './zip';

/** QA · Ver y editar documentos dentro de la app (PI-92): ZIP, Word, Excel, CSV y texto. */
describe('Visor de documentos', () => {
  const dec = new TextDecoder();

  it('lee y escribe ZIP, comprimidos o no', async () => {
    const enc = new TextEncoder();
    const largo = 'amaSón '.repeat(200);
    const zip = await escribirZip(new Map([['a.txt', enc.encode(largo)], ['b/c.xml', enc.encode('<x/>')]]));
    const leido = await leerZip(zip);
    expect(dec.decode(leido.get('a.txt'))).toBe(largo);
    expect(dec.decode(leido.get('b/c.xml'))).toBe('<x/>');
    const plano = await leerZip(zipSinComprimir({ 'ñ.txt': 'hola' }));
    expect(dec.decode(plano.get('ñ.txt'))).toBe('hola');
  });

  it('decide cómo se enseña cada fichero', () => {
    expect(claseDe('application/octet-stream', 'Contrato.docx')).toBe('word');
    expect(claseDe('', 'Inventario.xlsx')).toBe('excel');
    expect(claseDe('text/csv', 'x.csv')).toBe('csv');
    expect(claseDe('application/pdf', 'x')).toBe('pdf');
    expect(claseDe('image/png', 'foto.png')).toBe('imagen');
    expect(claseDe('text/plain', 'notas.txt')).toBe('texto');
    expect(claseDe('application/msword', 'viejo.doc')).toBe('otro');
  });

  it('edita un Word solo en los párrafos cambiados y conserva su estilo', async () => {
    const datos = zipSinComprimir(docxMinimo([{ texto: 'Título', estilo: 'Heading1' }, { texto: 'Uno' }, { texto: 'Dos' }]));
    const doc = await leerWord(datos);
    expect(doc.parrafos.map((p) => p.texto)).toEqual(['Título', 'Uno', 'Dos']);
    expect(doc.parrafos[0].titulo).toBe(1);
    doc.parrafos[1].texto = 'Uno cambiado\tcon tabulador';
    const quitado = doc.parrafos.splice(2, 1)[0].nodo!;
    doc.parrafos.push({ texto: 'Nuevo', original: '', estilo: '', titulo: 0, enTabla: false, conObjetos: false, nodo: null, tras: doc.parrafos[1].nodo });
    const nuevo = await leerWord(await guardarWord(doc, [quitado]));
    expect(nuevo.parrafos.map((p) => p.texto)).toEqual(['Título', 'Uno cambiado\tcon tabulador', 'Nuevo']);
    expect(nuevo.parrafos[0].estilo).toBe('Heading1');
  });

  it('edita un Excel celda a celda, con números, fechas, fórmulas y texto', async () => {
    const datos = zipSinComprimir(xlsxMinimo('Inventario', [['SKU', 'Unidades'], ['ART-1', 5], ['', '=SUM(B2:B2)']]));
    const libro = await leerExcel(datos);
    const h = libro.hojas[0];
    expect(h.nombre).toBe('Inventario');
    expect(h.celdas.get('B2')?.texto).toBe('5');
    expect(h.celdas.get('B3')?.formula).toBe('SUM(B2:B2)');
    h.cambios.set('B2', '7,5');
    h.cambios.set('A4', 'Añadido');
    h.cambios.set('C1', '=B2*2');
    const otra = await leerExcel(await guardarExcel(libro));
    const h2 = otra.hojas[0];
    expect(h2.celdas.get('B2')?.texto).toBe('7,5');
    expect(h2.celdas.get('A4')?.texto).toBe('Añadido');
    expect(h2.celdas.get('C1')?.formula).toBe('B2*2');
    expect(h2.filas).toBe(4);
    expect(h2.columnas).toBe(3);
  });

  it('recalcula fórmulas sencillas al editar y deja las demás como las guardó Excel', async () => {
    expect(evaluar('SUMA(A1:A3)*2+1', (r) => ({ A1: 1, A2: 'x', A3: 3 })[r] ?? null)).toBe(9);
    expect(evaluar('PROMEDIO(1;3)', () => null)).toBe(2);
    expect(evaluar('IF(A1>1;1;0)', () => 1)).toBeNull();
    const libro = await leerExcel(zipSinComprimir(xlsxMinimo('H', [[2, 3, '=A1*B1'], ['', '', '=SUM(C1:C1)']])));
    const h = libro.hojas[0];
    h.cambios.set('A1', '10');
    const valor = calculadora(h);
    expect(valor('C1')).toBe(30);
    expect(valor('C2')).toBe(30);
    const guardado = await leerExcel(await guardarExcel(libro));
    expect(guardado.hojas[0].celdas.get('C1')).toEqual(expect.objectContaining({ formula: 'A1*B1' }));
  });

  it('entiende números y fechas como en Excel en español', () => {
    expect(aNumero('1.234,5')).toBe(1234.5);
    expect(aNumero('-3')).toBe(-3);
    expect(aNumero('12 cajas')).toBeNull();
    expect(aSerie('01/01/2027')).toBe(46388);
    expect(deSerie(46388)).toBe('01/01/2027');
    expect(aSerie('31/02/2027')).toBeNull();
  });

  it('lee y escribe CSV con punto y coma, comillas y tildes', () => {
    const texto = 'Pasillo;Zona\r\nA;"Embalaje; cajas"\r\nB;"Dice ""hola"""\r\n';
    expect(separadorCsv(texto)).toBe(';');
    const filas = leerCsv(texto, ';');
    expect(filas).toEqual([['Pasillo', 'Zona'], ['A', 'Embalaje; cajas'], ['B', 'Dice "hola"']]);
    expect(escribirCsv(filas, ';')).toBe(texto);
  });

  it('lee texto en UTF-8 o Windows-1252 y conserva el BOM', () => {
    const conBom = escribirTexto('Almacén', true);
    expect(leerTexto(conBom)).toEqual({ texto: 'Almacén', bom: true });
    expect(leerTexto(new Uint8Array([0x41, 0x6c, 0x6d, 0x61, 0x63, 0xe9, 0x6e]))).toEqual({ texto: 'Almacén', bom: true });
    expect(leerTexto(new TextEncoder().encode('sin bom'))).toEqual({ texto: 'sin bom', bom: false });
  });
});
