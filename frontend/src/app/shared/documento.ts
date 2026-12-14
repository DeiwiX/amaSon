/** Documento de identidad que se pide al recibir un paquete (PI-52). */
export type DocType = 'dni' | 'nie' | 'pasaporte';

export const DOC_LABELS: Record<DocType, string> = { dni: 'DNI', nie: 'NIE', pasaporte: 'Pasaporte' };
export const DOC_PLACEHOLDERS: Record<DocType, string> = { dni: '12345678Z', nie: 'X1234567L', pasaporte: 'PAA000000' };

const LETRAS = 'TRWAGMYFPDXBNJZSQVHLCKE';

/** Normaliza lo que escribe el usuario: mayúsculas, sin espacios ni guiones. */
export const normalizeDoc = (raw: string): string => raw.toUpperCase().replace(/[\s-]/g, '');

/** Misma comprobación que hace el servidor: letra de control del DNI y NIE. Devuelve el error o null. */
export function docError(type: DocType, raw: string): string | null {
  const n = normalizeDoc(raw);
  if (!n) return 'Escribe el número de documento';
  if (type === 'dni') {
    if (!/^\d{8}[A-Z]$/.test(n)) return 'El DNI tiene 8 cifras y una letra';
    return LETRAS[Number(n.slice(0, 8)) % 23] === n[8] ? null : 'La letra del DNI no coincide';
  }
  if (type === 'nie') {
    if (!/^[XYZ]\d{7}[A-Z]$/.test(n)) return 'El NIE empieza por X, Y o Z, sigue con 7 cifras y una letra';
    return LETRAS[Number('XYZ'.indexOf(n[0]) + n.slice(1, 8)) % 23] === n[8] ? null : 'La letra del NIE no coincide';
  }
  return /^[A-Z0-9]{3,20}$/.test(n) ? null : 'Número de pasaporte no válido';
}

/** Quién es la persona autorizada a recibir el paquete en lugar del destinatario (PI-51). */
export type Relation = 'vecino' | 'familiar' | 'companero' | 'otro';
export const RELATION_LABELS: Record<Relation, string> = { vecino: 'Vecino/a', familiar: 'Familiar', companero: 'Compañero/a', otro: 'Otra persona' };
