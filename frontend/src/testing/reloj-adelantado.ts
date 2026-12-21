/**
 * QA: pasa las pruebas como si fuera dentro de 400 días, para encontrar datos simulados o pruebas con
 * fechas fijas que caducan con el calendario (así fallaron la papelera de documentos, que solo deja
 * recuperar 7 días, y una factura de compras que vencía el 4 ene 2027).
 * Uso, desde frontend\:  npm run test:reloj-adelantado
 * Solo cambia `new Date()` y `Date.now()`; las pruebas que paran el reloj con vi.useFakeTimers()
 * siguen usando su propia fecha. No entra en ninguna compilación: solo lo carga ese script.
 */
const DESFASE_MS = 400 * 86_400_000;
const FechaReal = Date;

class FechaAdelantada extends FechaReal {
  constructor(...args: unknown[]) {
    if (args.length === 0) super(FechaReal.now() + DESFASE_MS);
    else super(...(args as [string | number | Date]));
  }

  static override now(): number {
    return FechaReal.now() + DESFASE_MS;
  }
}

(globalThis as { Date: DateConstructor }).Date = FechaAdelantada as unknown as DateConstructor;
