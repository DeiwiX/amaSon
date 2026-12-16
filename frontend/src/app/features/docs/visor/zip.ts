/**
 * Lector y escritor mínimo de ficheros ZIP, que es lo que son por dentro los .docx y .xlsx.
 * Usa DecompressionStream / CompressionStream del navegador, así que no añade dependencias
 * (RNF-03). Solo entiende lo que generan Word, Excel y LibreOffice: entradas guardadas sin
 * comprimir (0) o con deflate (8), sin cifrar y sin ZIP64.
 */

export type EntradasZip = Map<string, Uint8Array>;

export class ErrorZip extends Error {}

const FIRMA_FIN = 0x06054b50;
const FIRMA_CENTRAL = 0x02014b50;
const FIRMA_LOCAL = 0x04034b50;

/** Lee todas las entradas de un ZIP, en el orden del directorio central. */
export async function leerZip(datos: Uint8Array): Promise<EntradasZip> {
  const v = new DataView(datos.buffer, datos.byteOffset, datos.byteLength);
  let fin = -1;
  for (let i = datos.length - 22; i >= Math.max(0, datos.length - 22 - 65535); i--) {
    if (v.getUint32(i, true) === FIRMA_FIN) {
      fin = i;
      break;
    }
  }
  if (fin < 0) throw new ErrorZip('No es un fichero ZIP');
  const total = v.getUint16(fin + 10, true);
  let p = v.getUint32(fin + 16, true);
  const nombres = new TextDecoder();
  const salida: EntradasZip = new Map();
  for (let n = 0; n < total; n++) {
    if (v.getUint32(p, true) !== FIRMA_CENTRAL) throw new ErrorZip('Directorio del ZIP dañado');
    const flags = v.getUint16(p + 8, true);
    const metodo = v.getUint16(p + 10, true);
    const comprimido = v.getUint32(p + 20, true);
    const lnom = v.getUint16(p + 28, true);
    const lext = v.getUint16(p + 30, true);
    const lcom = v.getUint16(p + 32, true);
    const local = v.getUint32(p + 42, true);
    const nombre = nombres.decode(datos.subarray(p + 46, p + 46 + lnom));
    p += 46 + lnom + lext + lcom;
    if (flags & 1) throw new ErrorZip('El fichero está protegido con contraseña');
    if (v.getUint32(local, true) !== FIRMA_LOCAL) throw new ErrorZip('Entrada del ZIP dañada');
    const ini = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
    const bruto = datos.subarray(ini, ini + comprimido);
    if (nombre.endsWith('/')) continue;
    if (metodo === 0) salida.set(nombre, bruto.slice());
    else if (metodo === 8) salida.set(nombre, await transformar(bruto, new DecompressionStream('deflate-raw')));
    else throw new ErrorZip(`Compresión no admitida (${metodo})`);
  }
  return salida;
}

/** Escribe un ZIP con deflate si el navegador sabe comprimir; si no, sin comprimir. */
export async function escribirZip(entradas: EntradasZip): Promise<Uint8Array> {
  const partes: { nombre: string; datos: Uint8Array; comprimidos: Uint8Array; metodo: number }[] = [];
  for (const [nombre, datos] of entradas) {
    let comprimidos = datos;
    let metodo = 0;
    if (typeof CompressionStream !== 'undefined' && datos.length > 64) {
      const c = await transformar(datos, new CompressionStream('deflate-raw'));
      if (c.length < datos.length) {
        comprimidos = c;
        metodo = 8;
      }
    }
    partes.push({ nombre, datos, comprimidos, metodo });
  }
  return montar(partes);
}

/** Igual que escribirZip pero síncrono y sin comprimir (lo usan los datos simulados). */
export function zipSinComprimir(entradas: Record<string, string | Uint8Array>): Uint8Array {
  const enc = new TextEncoder();
  return montar(
    Object.entries(entradas).map(([nombre, d]) => {
      const datos = typeof d === 'string' ? enc.encode(d) : d;
      return { nombre, datos, comprimidos: datos, metodo: 0 };
    }),
  );
}

function montar(partes: { nombre: string; datos: Uint8Array; comprimidos: Uint8Array; metodo: number }[]): Uint8Array {
  const enc = new TextEncoder();
  const locales: Uint8Array[] = [];
  const centrales: Uint8Array[] = [];
  let desplazamiento = 0;
  for (const p of partes) {
    const nombre = enc.encode(p.nombre);
    const crc = crc32(p.datos);
    const l = new Uint8Array(30 + nombre.length);
    const lv = new DataView(l.buffer);
    lv.setUint32(0, FIRMA_LOCAL, true);
    lv.setUint16(4, 20, true);
    lv.setUint16(6, 0x0800, true); // nombres en UTF-8
    lv.setUint16(8, p.metodo, true);
    lv.setUint16(12, 0x21, true); // 1 ene 1980
    lv.setUint32(14, crc, true);
    lv.setUint32(18, p.comprimidos.length, true);
    lv.setUint32(22, p.datos.length, true);
    lv.setUint16(26, nombre.length, true);
    l.set(nombre, 30);
    const c = new Uint8Array(46 + nombre.length);
    const cv = new DataView(c.buffer);
    cv.setUint32(0, FIRMA_CENTRAL, true);
    cv.setUint16(4, 20, true);
    cv.setUint16(6, 20, true);
    cv.setUint16(8, 0x0800, true);
    cv.setUint16(10, p.metodo, true);
    cv.setUint16(14, 0x21, true);
    cv.setUint32(16, crc, true);
    cv.setUint32(20, p.comprimidos.length, true);
    cv.setUint32(24, p.datos.length, true);
    cv.setUint16(28, nombre.length, true);
    cv.setUint32(42, desplazamiento, true);
    c.set(nombre, 46);
    locales.push(l, p.comprimidos);
    centrales.push(c);
    desplazamiento += l.length + p.comprimidos.length;
  }
  const tamCentral = centrales.reduce((s, c) => s + c.length, 0);
  const fin = new Uint8Array(22);
  const fv = new DataView(fin.buffer);
  fv.setUint32(0, FIRMA_FIN, true);
  fv.setUint16(8, partes.length, true);
  fv.setUint16(10, partes.length, true);
  fv.setUint32(12, tamCentral, true);
  fv.setUint32(16, desplazamiento, true);
  const todo = new Uint8Array(desplazamiento + tamCentral + 22);
  let o = 0;
  for (const t of [...locales, ...centrales, fin]) {
    todo.set(t, o);
    o += t.length;
  }
  return todo;
}

async function transformar(datos: Uint8Array, flujo: GenericTransformStream): Promise<Uint8Array> {
  const entrada = new ReadableStream<Uint8Array>({
    start(c) {
      c.enqueue(datos);
      c.close();
    },
  });
  const lector = entrada.pipeThrough(flujo as unknown as ReadableWritablePair<Uint8Array, Uint8Array>).getReader();
  const trozos: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await lector.read();
    if (done) break;
    trozos.push(value);
    total += value.length;
  }
  const salida = new Uint8Array(total);
  let o = 0;
  for (const t of trozos) {
    salida.set(t, o);
    o += t.length;
  }
  return salida;
}

let TABLA_CRC: Uint32Array | null = null;

export function crc32(datos: Uint8Array): number {
  if (!TABLA_CRC) {
    TABLA_CRC = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      TABLA_CRC[n] = c >>> 0;
    }
  }
  let crc = 0xffffffff;
  for (let i = 0; i < datos.length; i++) crc = TABLA_CRC[(crc ^ datos[i]) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}
