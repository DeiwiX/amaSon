/**
 * Ficheros de texto y CSV dentro de la aplicación (PI-92). El texto se lee como UTF-8 o, si no lo
 * es, como Windows-1252 (lo que suele guardar Excel en español); se guarda siempre en UTF-8 y,
 * si el original llevaba BOM o no era UTF-8, con BOM, para que Excel siga leyendo bien las tildes.
 */

export interface TextoLeido {
  texto: string;
  /** Hay que escribir el BOM al guardar. */
  bom: boolean;
}

export function leerTexto(datos: Uint8Array): TextoLeido {
  const bom = datos[0] === 0xef && datos[1] === 0xbb && datos[2] === 0xbf;
  try {
    return { texto: new TextDecoder('utf-8', { fatal: true }).decode(bom ? datos.subarray(3) : datos), bom };
  } catch {
    return { texto: new TextDecoder('windows-1252').decode(datos), bom: true };
  }
}

export function escribirTexto(texto: string, bom: boolean): Uint8Array {
  const cuerpo = new TextEncoder().encode(texto);
  if (!bom) return cuerpo;
  const todo = new Uint8Array(cuerpo.length + 3);
  todo.set([0xef, 0xbb, 0xbf]);
  todo.set(cuerpo, 3);
  return todo;
}

/** Separador más probable en la primera línea: «;» (Excel en español), «,» o tabulador. */
export function separadorCsv(texto: string): string {
  const linea = texto.split(/\r?\n/, 1)[0] ?? '';
  const cuenta = (c: string) => linea.split(c).length - 1;
  return [';', ',', '\t'].reduce((a, b) => (cuenta(b) > cuenta(a) ? b : a), ';');
}

/** CSV → filas, con comillas dobles como en Excel. */
export function leerCsv(texto: string, sep: string): string[][] {
  const filas: string[][] = [];
  let fila: string[] = [];
  let campo = '';
  let comillas = false;
  for (let i = 0; i < texto.length; i++) {
    const c = texto[i];
    if (comillas) {
      if (c === '"' && texto[i + 1] === '"') {
        campo += '"';
        i++;
      } else if (c === '"') comillas = false;
      else campo += c;
    } else if (c === '"') comillas = true;
    else if (c === sep) {
      fila.push(campo);
      campo = '';
    } else if (c === '\n' || c === '\r') {
      if (c === '\r' && texto[i + 1] === '\n') i++;
      fila.push(campo);
      filas.push(fila);
      fila = [];
      campo = '';
    } else campo += c;
  }
  if (campo || fila.length) {
    fila.push(campo);
    filas.push(fila);
  }
  return filas;
}

export function escribirCsv(filas: string[][], sep: string): string {
  const campo = (v: string) => (/[";\n\r,\t]/.test(v) && (v.includes(sep) || /["\n\r]/.test(v)) ? `"${v.replace(/"/g, '""')}"` : v);
  // Sin filas vacías al final, que Excel convertiría en líneas de separadores.
  let fin = filas.length;
  while (fin > 0 && filas[fin - 1].every((v) => !v)) fin--;
  return filas.slice(0, fin).map((f) => f.map(campo).join(sep)).join('\r\n') + '\r\n';
}
