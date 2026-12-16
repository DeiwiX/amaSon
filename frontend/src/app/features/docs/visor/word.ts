import { EntradasZip, escribirZip, leerZip } from './zip';

/**
 * Word (.docx) dentro de la aplicación (PI-92): se ve y se edita por párrafos. Al guardar solo se
 * tocan los párrafos cambiados, añadidos o quitados; el resto del documento (estilos, tablas,
 * imágenes, encabezados) se queda tal cual. Un párrafo editado pierde el formato de sus trozos
 * (negrita a medias, colores) y se queda con el de su primer trozo, pero conserva su estilo
 * (título, lista…). Decisión del Product Owner del 16 dic 2026: editor sencillo dentro de la app.
 */

const W = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
const RUTA = 'word/document.xml';
/** Trozos que no son texto y no se quitan al editar (imágenes, objetos, campos). */
const NO_TEXTO = ['drawing', 'pict', 'object', 'fldChar', 'instrText', 'footnoteReference', 'endnoteReference'];

export interface ParrafoWord {
  /** Texto con saltos de línea (\n) y tabuladores (\t). */
  texto: string;
  /** Texto con el que se leyó; si no cambia, el párrafo no se toca. */
  original: string;
  /** Estilo del párrafo (Heading1, Ttulo1, ListParagraph…). */
  estilo: string;
  /** Nivel de título (1-6) si el estilo lo es; 0 si es texto normal. */
  titulo: number;
  /** Está dentro de una tabla. */
  enTabla: boolean;
  /** Tiene imágenes u objetos, que se conservan al editar. */
  conObjetos: boolean;
  /** Nodo del XML; null en los párrafos nuevos. */
  nodo: Element | null;
  /** Párrafo tras el que se añadió (los nuevos). */
  tras?: Element | null;
}

export interface DocumentoWord {
  entradas: EntradasZip;
  xml: XMLDocument;
  parrafos: ParrafoWord[];
}

export async function leerWord(datos: Uint8Array): Promise<DocumentoWord> {
  const entradas = await leerZip(datos);
  const bruto = entradas.get(RUTA);
  if (!bruto) throw new Error('No parece un documento de Word (.docx)');
  const xml = new DOMParser().parseFromString(new TextDecoder().decode(bruto), 'application/xml');
  if (xml.getElementsByTagName('parsererror').length) throw new Error('El documento de Word está dañado');
  const cuerpo = xml.getElementsByTagNameNS(W, 'body')[0];
  if (!cuerpo) throw new Error('El documento de Word no tiene cuerpo');
  const parrafos = [...cuerpo.getElementsByTagNameNS(W, 'p')].map((p) => {
    const texto = textoDe(p);
    const estilo = p.getElementsByTagNameNS(W, 'pStyle')[0]?.getAttributeNS(W, 'val') ?? '';
    return {
      texto,
      original: texto,
      estilo,
      titulo: nivelTitulo(estilo),
      enTabla: !!cerca(p, 'tc'),
      conObjetos: NO_TEXTO.slice(0, 3).some((n) => p.getElementsByTagNameNS(W, n).length > 0),
      nodo: p,
    };
  });
  return { entradas, xml, parrafos };
}

/** Texto de un párrafo, en el orden en que sale. Lo borrado con control de cambios no cuenta. */
export function textoDe(p: Element): string {
  let s = '';
  const recorrer = (n: Element) => {
    for (const h of Array.from(n.children)) {
      if (h.namespaceURI !== W) continue;
      const l = h.localName;
      if (l === 'del' || l === 'pPr' || l === 'rPr') continue;
      if (l === 't') s += h.textContent ?? '';
      else if (l === 'tab') s += '\t';
      else if (l === 'br' || l === 'cr') s += '\n';
      else recorrer(h);
    }
  };
  recorrer(p);
  return s;
}

function nivelTitulo(estilo: string): number {
  if (/^(Title|Titulo|Ttulo)$/i.test(estilo)) return 1;
  const m = estilo.match(/^(?:Heading|Ttulo|Titulo)(\d)$/i);
  return m ? Math.min(6, Number(m[1])) : 0;
}

function cerca(n: Element, nombre: string): Element | null {
  let p = n.parentElement;
  while (p) {
    if (p.namespaceURI === W && p.localName === nombre) return p;
    p = p.parentElement;
  }
  return null;
}

/** ¿Se puede quitar el párrafo? Una celda de tabla necesita al menos uno. */
export function sePuedeQuitar(doc: DocumentoWord, p: ParrafoWord): boolean {
  if (!p.nodo) return true;
  const padre = p.nodo.parentElement;
  if (!padre) return false;
  const hermanos = Array.from(padre.children).filter((h) => h.namespaceURI === W && h.localName === 'p');
  return !(padre.localName === 'tc' && hermanos.length <= 1) && doc.parrafos.length > 1 && !p.conObjetos;
}

/**
 * Guarda los cambios: aplica los textos cambiados, quita los párrafos que ya no están en
 * `parrafos` y añade los nuevos detrás de su párrafo de referencia. Devuelve el .docx nuevo.
 */
export async function guardarWord(doc: DocumentoWord, quitados: Element[]): Promise<Uint8Array> {
  for (const q of quitados) q.parentNode?.removeChild(q);
  // Los nuevos se insertan detrás del anterior que exista, en orden.
  let anterior: Element | null = null;
  for (const p of doc.parrafos) {
    if (!p.nodo) {
      const base = p.tras ?? anterior;
      const nuevo = doc.xml.createElementNS(W, 'w:p');
      const pPr = base?.getElementsByTagNameNS(W, 'pPr')[0];
      if (pPr && pPr.parentElement === base) nuevo.appendChild(pPr.cloneNode(true));
      const run = base ? primerRunConTexto(base) : null;
      nuevo.appendChild(crearRun(doc.xml, p.texto, run));
      if (base?.parentNode) base.parentNode.insertBefore(nuevo, base.nextSibling);
      else doc.xml.getElementsByTagNameNS(W, 'body')[0].insertBefore(nuevo, ultimoSectPr(doc.xml));
      p.nodo = nuevo;
      p.original = p.texto;
    } else if (p.texto !== p.original) {
      ponerTexto(doc.xml, p.nodo, p.texto);
      p.original = p.texto;
    }
    anterior = p.nodo;
  }
  const entradas = new Map(doc.entradas);
  entradas.set(RUTA, new TextEncoder().encode(new XMLSerializer().serializeToString(doc.xml)));
  return escribirZip(entradas);
}

function ultimoSectPr(xml: XMLDocument): Element | null {
  const cuerpo = xml.getElementsByTagNameNS(W, 'body')[0];
  const ultimo = cuerpo.lastElementChild;
  return ultimo && ultimo.localName === 'sectPr' ? ultimo : null;
}

function primerRunConTexto(p: Element): Element | null {
  return [...p.getElementsByTagNameNS(W, 'r')].find((r) => r.getElementsByTagNameNS(W, 't').length > 0) ?? null;
}

/** Cambia el texto de un párrafo conservando su estilo, sus imágenes y el formato de su primer trozo. */
function ponerTexto(xml: XMLDocument, p: Element, texto: string): void {
  const modelo = primerRunConTexto(p);
  const runs = [...p.getElementsByTagNameNS(W, 'r')].filter((r) => !NO_TEXTO.some((n) => r.getElementsByTagNameNS(W, n).length > 0));
  const nuevo = crearRun(xml, texto, modelo);
  if (runs.length) runs[0].parentNode!.insertBefore(nuevo, runs[0]);
  else p.appendChild(nuevo);
  for (const r of runs) r.parentNode?.removeChild(r);
  // Lo borrado con control de cambios ya no tiene sentido tras reescribir el párrafo.
  for (const d of [...p.getElementsByTagNameNS(W, 'del')]) d.parentNode?.removeChild(d);
}

function crearRun(xml: XMLDocument, texto: string, modelo: Element | null): Element {
  const r = xml.createElementNS(W, 'w:r');
  const rPr = modelo?.getElementsByTagNameNS(W, 'rPr')[0];
  if (rPr) r.appendChild(rPr.cloneNode(true));
  texto.split('\n').forEach((linea, i) => {
    if (i > 0) r.appendChild(xml.createElementNS(W, 'w:br'));
    linea.split('\t').forEach((trozo, j) => {
      if (j > 0) r.appendChild(xml.createElementNS(W, 'w:tab'));
      if (!trozo) return;
      const t = xml.createElementNS(W, 'w:t');
      t.setAttributeNS('http://www.w3.org/XML/1998/namespace', 'xml:space', 'preserve');
      t.textContent = trozo;
      r.appendChild(t);
    });
  });
  return r;
}

/** Un .docx mínimo con estos párrafos (datos simulados de la demo). */
export function docxMinimo(parrafos: { texto: string; estilo?: string }[]): Record<string, string> {
  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const cuerpo = parrafos
    .map((p) => `<w:p>${p.estilo ? `<w:pPr><w:pStyle w:val="${p.estilo}"/></w:pPr>` : ''}<w:r>${p.estilo ? '<w:rPr><w:b/></w:rPr>' : ''}<w:t xml:space="preserve">${esc(p.texto)}</w:t></w:r></w:p>`)
    .join('');
  return {
    '[Content_Types].xml':
      '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
    '_rels/.rels':
      '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
    'word/document.xml': `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="${W}"><w:body>${cuerpo}<w:sectPr/></w:body></w:document>`,
  };
}
