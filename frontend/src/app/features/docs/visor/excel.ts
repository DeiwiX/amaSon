import { evaluar } from './formulas';
import { EntradasZip, escribirZip, leerZip } from './zip';

/**
 * Excel (.xlsx) dentro de la aplicación (PI-92): cada hoja se ve como una tabla y se edita celda a
 * celda, como en Excel. Al guardar solo se tocan las celdas cambiadas: los estilos, el formato de
 * número, las demás hojas, los gráficos y las fórmulas que no se tocan se quedan como estaban, y
 * Excel recalcula al abrirlo. Una celda que empieza por «=» se guarda como fórmula. Decisión del
 * Product Owner del 16 dic 2026: editor sencillo dentro de la app.
 */

const S = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main';
const R = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const PR = 'http://schemas.openxmlformats.org/package/2006/relationships';

/** Lo que se pinta como máximo; el resto de la hoja se conserva aunque no se vea. */
export const MAX_FILAS = 1000;
export const MAX_COLUMNAS = 52;

export interface CeldaExcel {
  /** Lo que se ve (y se edita) en la celda. */
  texto: string;
  /** Fórmula sin el «=», si la tiene. */
  formula?: string;
  esFecha?: boolean;
}

export interface HojaExcel {
  nombre: string;
  ruta: string;
  xml: XMLDocument;
  celdas: Map<string, CeldaExcel>;
  filas: number;
  columnas: number;
  /** Hay más filas o columnas de las que se pintan. */
  recortada: boolean;
  /** Celda → texto nuevo. */
  cambios: Map<string, string>;
}

export interface LibroExcel {
  entradas: EntradasZip;
  hojas: HojaExcel[];
  /** Índices de estilo (atributo s) que son fechas. */
  estilosFecha: Set<number>;
}

const dec = new TextDecoder();
const xmlDe = (e: EntradasZip, ruta: string): XMLDocument | null => {
  const b = e.get(ruta);
  return b ? new DOMParser().parseFromString(dec.decode(b), 'application/xml') : null;
};

export async function leerExcel(datos: Uint8Array): Promise<LibroExcel> {
  const entradas = await leerZip(datos);
  const libro = xmlDe(entradas, 'xl/workbook.xml');
  if (!libro) throw new Error('No parece una hoja de Excel (.xlsx)');
  const rels = xmlDe(entradas, 'xl/_rels/workbook.xml.rels');
  const destinos = new Map<string, string>();
  for (const r of rels ? [...rels.getElementsByTagNameNS(PR, 'Relationship')] : []) {
    const t = r.getAttribute('Target') ?? '';
    destinos.set(r.getAttribute('Id') ?? '', t.startsWith('/') ? t.slice(1) : `xl/${t}`);
  }
  const compartidos = leerCompartidos(xmlDe(entradas, 'xl/sharedStrings.xml'));
  const estilosFecha = leerEstilosFecha(xmlDe(entradas, 'xl/styles.xml'));
  const hojas: HojaExcel[] = [];
  for (const h of [...libro.getElementsByTagNameNS(S, 'sheet')]) {
    const ruta = destinos.get(h.getAttributeNS(R, 'id') ?? '') ?? '';
    const xml = xmlDe(entradas, ruta);
    if (!xml) continue; // hojas de gráfico o de macros: no se enseñan
    hojas.push(leerHoja(h.getAttribute('name') ?? `Hoja${hojas.length + 1}`, ruta, xml, compartidos, estilosFecha));
  }
  if (!hojas.length) throw new Error('La hoja de Excel no tiene hojas con celdas');
  return { entradas, hojas, estilosFecha };
}

function leerCompartidos(xml: XMLDocument | null): string[] {
  if (!xml) return [];
  return [...xml.getElementsByTagNameNS(S, 'si')].map((si) =>
    [...si.getElementsByTagNameNS(S, 't')].filter((t) => (t.parentElement?.localName ?? '') !== 'rPh').map((t) => t.textContent ?? '').join(''),
  );
}

const FORMATOS_FECHA = new Set([14, 15, 16, 17, 18, 19, 20, 21, 22, 45, 46, 47]);

function leerEstilosFecha(xml: XMLDocument | null): Set<number> {
  const fechas = new Set<number>();
  if (!xml) return fechas;
  const propios = new Map<number, string>();
  for (const f of [...xml.getElementsByTagNameNS(S, 'numFmt')]) propios.set(Number(f.getAttribute('numFmtId')), f.getAttribute('formatCode') ?? '');
  const xfs = xml.getElementsByTagNameNS(S, 'cellXfs')[0];
  [...(xfs?.getElementsByTagNameNS(S, 'xf') ?? [])].forEach((xf, i) => {
    const id = Number(xf.getAttribute('numFmtId') ?? 0);
    const codigo = (propios.get(id) ?? '').replace(/"[^"]*"|\[[^\]]*\]|\\./g, '');
    if (FORMATOS_FECHA.has(id) || /[dmyhs]/i.test(codigo)) fechas.add(i);
  });
  return fechas;
}

function leerHoja(nombre: string, ruta: string, xml: XMLDocument, compartidos: string[], estilosFecha: Set<number>): HojaExcel {
  const celdas = new Map<string, CeldaExcel>();
  let filas = 0;
  let columnas = 0;
  for (const c of [...xml.getElementsByTagNameNS(S, 'c')]) {
    const ref = c.getAttribute('r');
    if (!ref) continue;
    const { fila, columna } = partirRef(ref);
    const t = c.getAttribute('t') ?? 'n';
    const v = c.getElementsByTagNameNS(S, 'v')[0]?.textContent ?? '';
    const f = c.getElementsByTagNameNS(S, 'f')[0]?.textContent ?? undefined;
    const esFecha = t === 'n' && estilosFecha.has(Number(c.getAttribute('s') ?? -1));
    let texto: string;
    if (t === 's') texto = compartidos[Number(v)] ?? '';
    else if (t === 'inlineStr') texto = [...c.getElementsByTagNameNS(S, 't')].map((x) => x.textContent ?? '').join('');
    else if (t === 'b') texto = v === '1' ? 'VERDADERO' : 'FALSO';
    else if (t === 'str' || t === 'e') texto = v;
    else if (v === '') texto = '';
    else texto = esFecha ? deSerie(Number(v)) : numeroATexto(v);
    if (!texto && !f) continue;
    celdas.set(ref, { texto, formula: f, esFecha });
    filas = Math.max(filas, fila);
    columnas = Math.max(columnas, columna);
  }
  return {
    nombre,
    ruta,
    xml,
    celdas,
    filas: Math.min(Math.max(filas, 1), MAX_FILAS),
    columnas: Math.min(Math.max(columnas, 1), MAX_COLUMNAS),
    recortada: filas > MAX_FILAS || columnas > MAX_COLUMNAS,
    cambios: new Map(),
  };
}

// ---------------------------------------------------------------- Referencias

/** 1 → A, 27 → AA. */
export function letraColumna(n: number): string {
  let s = '';
  while (n > 0) {
    const r = (n - 1) % 26;
    s = String.fromCharCode(65 + r) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
}

export function partirRef(ref: string): { fila: number; columna: number } {
  const m = ref.match(/^([A-Z]+)(\d+)$/)!;
  let columna = 0;
  for (const ch of m[1]) columna = columna * 26 + ch.charCodeAt(0) - 64;
  return { fila: Number(m[2]), columna };
}

export const ref = (fila: number, columna: number) => `${letraColumna(columna)}${fila}`;

// ---------------------------------------------------------------- Números y fechas

/** «1234.5» → «1234,5» (coma decimal, como en Excel en español). */
export function numeroATexto(v: string): string {
  const n = Number(v);
  if (!Number.isFinite(n)) return v;
  return String(Math.round(n * 1e10) / 1e10).replace('.', ',');
}

const EPOCA = Date.UTC(1899, 11, 30);

/** Número de serie de Excel → «dd/mm/aaaa» (y la hora si la tiene). */
export function deSerie(serie: number): string {
  const d = new Date(EPOCA + Math.round(serie * 86400) * 1000);
  const dos = (n: number) => String(n).padStart(2, '0');
  const fecha = `${dos(d.getUTCDate())}/${dos(d.getUTCMonth() + 1)}/${d.getUTCFullYear()}`;
  return serie % 1 ? `${fecha} ${dos(d.getUTCHours())}:${dos(d.getUTCMinutes())}` : fecha;
}

/** «dd/mm/aaaa [hh:mm]» → número de serie de Excel, o null si no es una fecha. */
export function aSerie(texto: string): number | null {
  const m = texto.trim().match(/^(\d{1,2})\/(\d{1,2})\/(\d{4})(?:\s+(\d{1,2}):(\d{2}))?$/);
  if (!m) return null;
  const t = Date.UTC(Number(m[3]), Number(m[2]) - 1, Number(m[1]), Number(m[4] ?? 0), Number(m[5] ?? 0));
  const d = new Date(t);
  if (d.getUTCDate() !== Number(m[1]) || d.getUTCMonth() !== Number(m[2]) - 1) return null;
  return Math.round(((t - EPOCA) / 86400000) * 1e6) / 1e6;
}

/** «1.234,5», «1234.5» o «-3» → número; null si no lo es. */
export function aNumero(texto: string): number | null {
  const t = texto.trim();
  if (/^-?\d{1,3}(\.\d{3})+(,\d+)?$/.test(t)) return Number(t.replace(/\./g, '').replace(',', '.'));
  if (/^-?\d+([.,]\d+)?$/.test(t)) return Number(t.replace(',', '.'));
  return null;
}

// ---------------------------------------------------------------- Valores

/**
 * Valores de una hoja con los cambios aplicados y las fórmulas sencillas recalculadas (formulas.ts).
 * Si una fórmula no se puede calcular aquí, vale lo último que guardó Excel.
 */
export function calculadora(h: HojaExcel): (r: string) => number | string | null {
  const memo = new Map<string, number | string | null>();
  const enCurso = new Set<string>();
  const valor = (r: string): number | string | null => {
    if (memo.has(r)) return memo.get(r)!;
    if (enCurso.has(r)) throw new Error('referencia circular');
    enCurso.add(r);
    const celda = h.celdas.get(r);
    const cambio = h.cambios.get(r);
    const contenido = cambio ?? (celda?.formula ? `=${celda.formula}` : (celda?.texto ?? ''));
    let v: number | string | null;
    if (contenido.startsWith('=') && contenido.length > 1) {
      let calculado: number | null = null;
      try {
        calculado = evaluar(contenido.slice(1), valor);
      } catch {
        calculado = null;
      }
      v = calculado ?? (cambio === undefined && celda?.texto ? (aNumero(celda.texto) ?? celda.texto) : null);
    } else if (!contenido.trim()) v = null;
    else v = aNumero(contenido) ?? (celda?.esFecha ? aSerie(contenido) : null) ?? contenido;
    enCurso.delete(r);
    memo.set(r, v);
    return v;
  };
  return valor;
}

// ---------------------------------------------------------------- Guardar

/** Aplica los cambios de todas las hojas y devuelve el .xlsx nuevo. */
export async function guardarExcel(libro: LibroExcel): Promise<Uint8Array> {
  const entradas = new Map(libro.entradas);
  const enc = new TextEncoder();
  let alguno = false;
  for (const h of libro.hojas) {
    if (!h.cambios.size) continue;
    alguno = true;
    const valor = calculadora(h);
    for (const [r, texto] of h.cambios) {
      let v: number | string | null = null;
      try {
        v = valor(r);
      } catch {
        v = null;
      }
      escribirCelda(h.xml, r, texto, libro.estilosFecha, typeof v === 'number' ? v : null);
    }
    actualizarResultados(h, calculadora(h));
    actualizarDimension(h.xml);
    entradas.set(h.ruta, enc.encode(new XMLSerializer().serializeToString(h.xml)));
    for (const [r, texto] of h.cambios) {
      if (texto.trim()) h.celdas.set(r, { texto: texto.startsWith('=') ? '' : texto, formula: texto.startsWith('=') ? texto.slice(1) : undefined, esFecha: h.celdas.get(r)?.esFecha });
      else h.celdas.delete(r);
    }
    h.cambios.clear();
  }
  if (alguno) forzarRecalculo(entradas);
  return escribirZip(entradas);
}

function escribirCelda(xml: XMLDocument, r: string, texto: string, estilosFecha: Set<number>, resultado: number | null): void {
  const c = buscarOCrearCelda(xml, r);
  for (const h of [...c.children]) if (['f', 'v', 'is'].includes(h.localName)) c.removeChild(h);
  c.removeAttribute('t');
  const t = texto.trim();
  if (!t) return;
  const hijo = (nombre: string, valor: string) => {
    const e = xml.createElementNS(S, nombre);
    e.textContent = valor;
    c.appendChild(e);
    return e;
  };
  if (t.startsWith('=') && t.length > 1) {
    hijo('f', t.slice(1));
    // El resultado que se ha podido calcular aquí; Excel lo vuelve a calcular al abrir.
    if (resultado !== null) hijo('v', String(resultado));
    return;
  }
  if (/^(VERDADERO|FALSO|TRUE|FALSE)$/i.test(t)) {
    c.setAttribute('t', 'b');
    hijo('v', /^(VERDADERO|TRUE)$/i.test(t) ? '1' : '0');
    return;
  }
  const esFecha = estilosFecha.has(Number(c.getAttribute('s') ?? -1));
  const serie = esFecha ? aSerie(t) : null;
  if (serie !== null) {
    hijo('v', String(serie));
    return;
  }
  const n = aNumero(t);
  if (n !== null) {
    hijo('v', String(n));
    return;
  }
  c.setAttribute('t', 'inlineStr');
  const is = xml.createElementNS(S, 'is');
  const te = xml.createElementNS(S, 't');
  te.setAttributeNS('http://www.w3.org/XML/1998/namespace', 'xml:space', 'preserve');
  te.textContent = texto;
  is.appendChild(te);
  c.appendChild(is);
}

/** Busca la celda en su fila (creando las dos si no existen) respetando el orden de Excel. */
function buscarOCrearCelda(xml: XMLDocument, r: string): Element {
  const { fila, columna } = partirRef(r);
  const datos = xml.getElementsByTagNameNS(S, 'sheetData')[0];
  let filaXml: Element | null = null;
  for (const f of [...datos.children]) {
    const n = Number(f.getAttribute('r'));
    if (n === fila) {
      filaXml = f;
      break;
    }
    if (n > fila) {
      filaXml = xml.createElementNS(S, 'row');
      filaXml.setAttribute('r', String(fila));
      datos.insertBefore(filaXml, f);
      break;
    }
  }
  if (!filaXml) {
    filaXml = xml.createElementNS(S, 'row');
    filaXml.setAttribute('r', String(fila));
    datos.appendChild(filaXml);
  }
  filaXml.removeAttribute('spans');
  for (const c of [...filaXml.children]) {
    const cr = c.getAttribute('r');
    if (cr === r) return c;
    if (cr && partirRef(cr).columna > columna) {
      const nueva = xml.createElementNS(S, 'c');
      nueva.setAttribute('r', r);
      filaXml.insertBefore(nueva, c);
      return nueva;
    }
  }
  const nueva = xml.createElementNS(S, 'c');
  nueva.setAttribute('r', r);
  filaXml.appendChild(nueva);
  return nueva;
}

/**
 * Pone al día el resultado guardado de las demás fórmulas que se saben calcular, para que quien abra
 * el fichero sin recalcular (LibreOffice, visores) no vea totales viejos. Las fórmulas compartidas
 * de Excel y las que no se entienden se quedan como estaban; Excel las recalcula al abrir.
 */
function actualizarResultados(h: HojaExcel, valor: (r: string) => number | string | null): void {
  for (const f of [...h.xml.getElementsByTagNameNS(S, 'f')]) {
    const c = f.parentElement;
    const r = c?.getAttribute('r');
    if (!c || !r || !f.textContent || h.cambios.has(r)) continue;
    let v: number | string | null = null;
    try {
      v = valor(r);
    } catch {
      continue;
    }
    if (typeof v !== 'number') continue;
    c.removeAttribute('t');
    let ve = [...c.children].find((x) => x.localName === 'v');
    if (!ve) {
      ve = h.xml.createElementNS(S, 'v');
      c.appendChild(ve);
    }
    ve.textContent = String(v);
  }
}

function actualizarDimension(xml: XMLDocument): void {
  const dim = xml.getElementsByTagNameNS(S, 'dimension')[0];
  if (!dim) return;
  let filas = 1;
  let columnas = 1;
  for (const c of [...xml.getElementsByTagNameNS(S, 'c')]) {
    const p = partirRef(c.getAttribute('r') ?? 'A1');
    filas = Math.max(filas, p.fila);
    columnas = Math.max(columnas, p.columna);
  }
  dim.setAttribute('ref', `A1:${ref(filas, columnas)}`);
}

/**
 * Excel guarda en calcChain.xml el orden en que calcula las fórmulas; si cambian, ese fichero
 * queda mal y Excel ofrece «reparar» el libro. Se quita y se le pide que recalcule al abrir.
 */
function forzarRecalculo(entradas: EntradasZip): void {
  const enc = new TextEncoder();
  const ser = (x: XMLDocument) => enc.encode(new XMLSerializer().serializeToString(x));
  if (entradas.delete('xl/calcChain.xml')) {
    const rels = xmlDe(entradas, 'xl/_rels/workbook.xml.rels');
    if (rels) {
      for (const r of [...rels.getElementsByTagNameNS(PR, 'Relationship')]) if ((r.getAttribute('Target') ?? '').endsWith('calcChain.xml')) r.parentNode?.removeChild(r);
      entradas.set('xl/_rels/workbook.xml.rels', ser(rels));
    }
    const tipos = xmlDe(entradas, '[Content_Types].xml');
    if (tipos) {
      for (const o of [...tipos.getElementsByTagName('Override')]) if ((o.getAttribute('PartName') ?? '').endsWith('calcChain.xml')) o.parentNode?.removeChild(o);
      entradas.set('[Content_Types].xml', ser(tipos));
    }
  }
  const libro = xmlDe(entradas, 'xl/workbook.xml');
  if (!libro) return;
  let calc = libro.getElementsByTagNameNS(S, 'calcPr')[0];
  if (!calc) {
    calc = libro.createElementNS(S, 'calcPr');
    const raiz = libro.documentElement;
    // calcPr va detrás de definedNames/sheets y antes de lo demás que pueda haber.
    const despues = [...raiz.children].find((e) => ['oleSize', 'customWorkbookViews', 'pivotCaches', 'smartTagPr', 'smartTagTypes', 'webPublishing', 'fileRecoveryPr', 'webPublishObjects', 'extLst'].includes(e.localName));
    raiz.insertBefore(calc, despues ?? null);
  }
  calc.setAttribute('fullCalcOnLoad', '1');
  entradas.set('xl/workbook.xml', ser(libro));
}

/** Un .xlsx mínimo con una hoja (datos simulados de la demo). Las celdas numéricas van como número. */
export function xlsxMinimo(hoja: string, filas: (string | number)[][]): Record<string, string> {
  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const datos = filas
    .map((f, i) => `<row r="${i + 1}">${f.map((v, j) => {
      const r = ref(i + 1, j + 1);
      if (typeof v === 'number') return `<c r="${r}"><v>${v}</v></c>`;
      if (v.startsWith('=')) return `<c r="${r}"><f>${esc(v.slice(1))}</f></c>`;
      return `<c r="${r}" t="inlineStr"><is><t>${esc(v)}</t></is></c>`;
    }).join('')}</row>`)
    .join('');
  return {
    '[Content_Types].xml':
      '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>',
    '_rels/.rels':
      '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',
    'xl/workbook.xml': `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="${S}" xmlns:r="${R}"><sheets><sheet name="${esc(hoja)}" sheetId="1" r:id="rId1"/></sheets></workbook>`,
    'xl/_rels/workbook.xml.rels': `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="${PR}"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>`,
    'xl/worksheets/sheet1.xml': `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="${S}"><sheetData>${datos}</sheetData></worksheet>`,
  };
}
