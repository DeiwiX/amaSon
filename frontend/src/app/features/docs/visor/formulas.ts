import { aNumero, partirRef, ref } from './excel';

/**
 * Calculadora de fórmulas sencillas para que, al editar un Excel dentro de la app, los totales se
 * vean al día sin abrirlo en Excel (PI-92). Entiende números, referencias (B2, $B$2), rangos,
 * + - * / y paréntesis, y SUMA/SUM, PROMEDIO/AVERAGE, MIN, MAX y CONTAR/COUNT. Lo demás devuelve
 * null y se enseña el último valor que guardó Excel; Excel lo recalcula todo al abrir el fichero.
 */

/** Valor de una celda: número, texto (si no es número) o null si está vacía. Para una fórmula, su resultado. */
export type LeerCelda = (ref: string) => number | string | null;

export function evaluar(formula: string, leer: LeerCelda): number | null {
  try {
    const p = new Analizador(formula.replace(/\s+/g, ''), leer);
    const v = p.expresion();
    return p.fin() && Number.isFinite(v) ? Math.round(v * 1e10) / 1e10 : null;
  } catch {
    return null;
  }
}

const FUNCIONES: Record<string, (xs: number[]) => number> = {
  SUM: (xs) => xs.reduce((a, b) => a + b, 0),
  SUMA: (xs) => xs.reduce((a, b) => a + b, 0),
  AVERAGE: (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : NaN),
  PROMEDIO: (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : NaN),
  MIN: (xs) => (xs.length ? Math.min(...xs) : 0),
  MAX: (xs) => (xs.length ? Math.max(...xs) : 0),
  COUNT: (xs) => xs.length,
  CONTAR: (xs) => xs.length,
};

class Analizador {
  private i = 0;
  constructor(
    private readonly s: string,
    private readonly leer: LeerCelda,
  ) {}

  fin(): boolean {
    return this.i === this.s.length;
  }

  expresion(): number {
    let v = this.termino();
    while (this.s[this.i] === '+' || this.s[this.i] === '-') v = this.s[this.i++] === '+' ? v + this.termino() : v - this.termino();
    return v;
  }

  private termino(): number {
    let v = this.factor();
    while (this.s[this.i] === '*' || this.s[this.i] === '/') v = this.s[this.i++] === '*' ? v * this.factor() : v / this.factor();
    return v;
  }

  private factor(): number {
    const c = this.s[this.i];
    if (c === '-') {
      this.i++;
      return -this.factor();
    }
    if (c === '+') {
      this.i++;
      return this.factor();
    }
    if (c === '(') {
      this.i++;
      const v = this.expresion();
      this.esperar(')');
      return v;
    }
    const num = this.s.slice(this.i).match(/^\d+(\.\d+)?/);
    if (num) {
      this.i += num[0].length;
      return Number(num[0]);
    }
    const fn = this.s.slice(this.i).match(/^([A-Z]+)\(/i);
    if (fn && FUNCIONES[fn[1].toUpperCase()]) {
      this.i += fn[0].length;
      const valores: number[] = [];
      while (this.s[this.i] !== ')') {
        valores.push(...this.argumento());
        if (this.s[this.i] === ';' || this.s[this.i] === ',') this.i++;
        else break;
      }
      this.esperar(')');
      return FUNCIONES[fn[1].toUpperCase()](valores);
    }
    const r = this.referencia();
    if (r) {
      const v = this.leer(r);
      if (v === null) return 0;
      if (typeof v === 'number') return v;
      const n = aNumero(v);
      if (n === null) throw new Error('texto en una operación');
      return n;
    }
    throw new Error('no se entiende');
  }

  /** Argumento de una función: un rango (solo cuentan los números, como en Excel) o una expresión. */
  private argumento(): number[] {
    const m = this.s.slice(this.i).match(/^\$?([A-Z]{1,3})\$?(\d+):\$?([A-Z]{1,3})\$?(\d+)/i);
    if (m) {
      this.i += m[0].length;
      const a = partirRef(`${m[1].toUpperCase()}${m[2]}`);
      const b = partirRef(`${m[3].toUpperCase()}${m[4]}`);
      const xs: number[] = [];
      for (let f = Math.min(a.fila, b.fila); f <= Math.max(a.fila, b.fila); f++)
        for (let c = Math.min(a.columna, b.columna); c <= Math.max(a.columna, b.columna); c++) {
          const v = this.leer(ref(f, c));
          if (typeof v === 'number') xs.push(v);
        }
      return xs;
    }
    return [this.expresion()];
  }

  private referencia(): string | null {
    const m = this.s.slice(this.i).match(/^\$?([A-Z]{1,3})\$?(\d+)(?![\d(])/i);
    if (!m) return null;
    this.i += m[0].length;
    return `${m[1].toUpperCase()}${m[2]}`;
  }

  private esperar(c: string): void {
    if (this.s[this.i] !== c) throw new Error(`falta «${c}»`);
    this.i++;
  }
}
