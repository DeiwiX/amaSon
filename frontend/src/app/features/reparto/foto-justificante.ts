/**
 * Foto del justificante de una entrega fallida (RF-136, hoja del cliente del 21 dic 2026): el
 * repartidor fotografía el aviso que deja en el buzón o la puerta cerrada y el servidor la guarda en
 * la gestión documental y avisa a Flota.
 *
 * La foto de un móvil pesa varios MB: se reduce en el propio equipo a 1600 px y JPEG antes de
 * enviarla (RNF-03, y el servidor admite hasta 5 MB). Si el navegador no puede dibujarla, se manda
 * tal cual siempre que quepa.
 */

/** Lado mayor de la foto reducida, en píxeles: se lee bien un aviso de paso. */
export const LADO_MAXIMO = 1600;
/** Lo que admite el servidor por foto (MAXIMO_FOTO_BYTES de reparto). */
export const MAXIMO_BYTES = 5 * 1024 * 1024;
export const TIPOS_FOTO = ['image/jpeg', 'image/png', 'image/webp'];

/** Medidas de la foto reducida: el lado mayor como mucho `maximo`, sin agrandar nunca. */
export function medidasReducidas(ancho: number, alto: number, maximo = LADO_MAXIMO): { ancho: number; alto: number } {
  const mayor = Math.max(ancho, alto);
  if (mayor <= maximo || mayor === 0) return { ancho, alto };
  const f = maximo / mayor;
  return { ancho: Math.round(ancho * f), alto: Math.round(alto * f) };
}

/** Bytes que ocupa el contenido de una data URL en base64. */
export function bytesDeDataUrl(url: string): number {
  const b64 = url.slice(url.indexOf(',') + 1);
  const relleno = b64.endsWith('==') ? 2 : b64.endsWith('=') ? 1 : 0;
  return Math.floor((b64.length * 3) / 4) - relleno;
}

function leerComoDataUrl(fichero: Blob): Promise<string> {
  return new Promise((ok, mal) => {
    const lector = new FileReader();
    lector.onload = () => ok(String(lector.result));
    lector.onerror = () => mal(lector.error);
    lector.readAsDataURL(fichero);
  });
}

async function reducir(fichero: File): Promise<string | null> {
  if (typeof createImageBitmap !== 'function' || typeof document === 'undefined') return null;
  try {
    const imagen = await createImageBitmap(fichero);
    const { ancho, alto } = medidasReducidas(imagen.width, imagen.height);
    const lienzo = document.createElement('canvas');
    lienzo.width = ancho;
    lienzo.height = alto;
    const ctx = lienzo.getContext('2d');
    if (!ctx) return null;
    ctx.drawImage(imagen, 0, 0, ancho, alto);
    imagen.close?.();
    const url = lienzo.toDataURL('image/jpeg', 0.8);
    return url.startsWith('data:image/jpeg') ? url : null;
  } catch {
    return null;
  }
}

/**
 * Prepara la foto elegida para mandarla en `justificante`: data URL JPEG reducida o, si no se puede
 * reducir, la original. Lanza un `Error` con un mensaje para el repartidor si no vale.
 */
export async function prepararFoto(fichero: File): Promise<string> {
  if (!TIPOS_FOTO.includes(fichero.type)) throw new Error('La foto tiene que ser JPEG, PNG o WebP.');
  const url = (await reducir(fichero)) ?? (await leerComoDataUrl(fichero));
  if (bytesDeDataUrl(url) > MAXIMO_BYTES) throw new Error('La foto pesa más de 5 MB. Hazla con menos resolución.');
  return url;
}
