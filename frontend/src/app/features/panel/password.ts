/** Letras y cifras sin las que se confunden al dictarlas (0/O, 1/l/I). */
const ALFABETO = 'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789';

/**
 * Contraseña inicial o restablecida al azar, de 14 caracteres: cumple la política del servidor
 * (ADR-0009: de 10 a 128) y el usuario la cambia en su primer acceso (PI-69).
 */
export function generatePassword(length = 14): string {
  const bytes = new Uint32Array(length);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => ALFABETO[b % ALFABETO.length]).join('');
}
