/** Cómo se enseña un documento dentro de la aplicación (PI-92). */
export type ClaseVista = 'imagen' | 'pdf' | 'texto' | 'csv' | 'word' | 'excel' | 'audio' | 'video' | 'otro';

const TEXTO = ['txt', 'md', 'log', 'json', 'xml', 'yml', 'yaml', 'ini', 'conf', 'sql', 'html', 'htm', 'css', 'js', 'ts'];
const IMAGEN = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg', 'ico', 'avif'];

export function claseDe(mime: string, nombre: string): ClaseVista {
  const ext = nombre.includes('.') ? nombre.split('.').pop()!.toLowerCase() : '';
  if (ext === 'docx' || mime.includes('wordprocessingml.document')) return 'word';
  if (ext === 'xlsx' || ext === 'xlsm' || mime.includes('spreadsheetml.sheet')) return 'excel';
  if (ext === 'csv' || ext === 'tsv' || mime === 'text/csv' || mime === 'text/tab-separated-values') return 'csv';
  if (ext === 'pdf' || mime === 'application/pdf') return 'pdf';
  if (IMAGEN.includes(ext) || (mime.startsWith('image/') && mime !== 'image/tiff')) return 'imagen';
  if (mime.startsWith('audio/')) return 'audio';
  if (mime.startsWith('video/')) return 'video';
  if (TEXTO.includes(ext) || mime.startsWith('text/') || mime === 'application/json' || mime === 'application/xml') return 'texto';
  return 'otro';
}

/** Tipo con el que se crea el blob de la vista: nunca HTML, para que no se ejecute nada. */
export function tipoSeguro(clase: ClaseVista, mime: string, nombre: string): string {
  if (clase === 'pdf') return 'application/pdf';
  if (clase === 'imagen') {
    const ext = nombre.split('.').pop()?.toLowerCase() ?? '';
    if (ext === 'svg') return 'image/svg+xml';
    return mime.startsWith('image/') ? mime : `image/${ext === 'jpg' ? 'jpeg' : ext}`;
  }
  if (clase === 'audio' || clase === 'video') return mime;
  return 'application/octet-stream';
}

export const EDITABLES: ClaseVista[] = ['texto', 'csv', 'word', 'excel'];
