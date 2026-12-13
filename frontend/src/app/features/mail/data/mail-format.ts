import { MailAddress } from './mail.models';

const DAY = 24 * 60 * 60 * 1000;

function startOfDay(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/** Fecha corta de la lista: «10:42», «Ayer», «9 dic» o «9 dic 2025». */
export function listDate(iso: string, now = new Date()): string {
  const d = new Date(iso);
  const diff = startOfDay(now) - startOfDay(d);
  if (diff <= 0) return d.toLocaleTimeString('es-ES', { hour: '2-digit', minute: '2-digit' });
  if (diff === DAY) return 'Ayer';
  const sameYear = d.getFullYear() === now.getFullYear();
  return d
    .toLocaleDateString('es-ES', { day: 'numeric', month: 'short', ...(sameYear ? {} : { year: 'numeric' }) })
    .replace('.', '');
}

/** Fecha completa del panel de lectura: «jueves, 11 de diciembre de 2026, 10:42». */
export function fullDate(iso: string): string {
  return new Date(iso).toLocaleString('es-ES', {
    weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit',
  });
}

export function initials(name: string): string {
  return name.split(/\s+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toUpperCase();
}

const TONES = ['tone-blue', 'tone-orange', 'tone-green', 'tone-grey'];
/** Color de avatar estable para cada dirección. */
export function toneFor(email: string): string {
  let h = 0;
  for (const c of email) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return TONES[h % TONES.length];
}

export function names(list: MailAddress[], myEmail?: string): string {
  return list.map((a) => (a.email === myEmail ? 'mí' : a.name)).join(', ');
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1).replace('.', ',')} MB`;
}

export function fileKind(name: string): string {
  return (name.split('.').pop() ?? '').slice(0, 4).toUpperCase();
}
