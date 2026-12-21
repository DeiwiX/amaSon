import { DOC_LABELS, DocType, normalizeDoc } from '../../shared/documento';

/**
 * Tipos del escaneo de bultos del repartidor: GET /reparto/mi-ruta y POST /reparto/lecturas del
 * servidor (backend/openapi/openapi.json). El simulado sigue el mismo contrato.
 * Nombres de estados y resultados iguales al modelo de datos (envios_estado, reparto_intento).
 */

/** Qué hace el repartidor con el bulto que escanea. */
export type AccionEscaneo = 'cargar' | 'entregar' | 'no_entregado' | 'recoger' | 'devolver_almacen';

/** Acciones de la pantalla: las del servidor más «Consultar», que solo enseña la ficha y no registra nada. */
export type AccionPantalla = AccionEscaneo | 'consultar';

/** Motivos de un intento fallido (reparto_intento.resultado). Sin firma no se entrega (PI-53). */
export type ResultadoFallido = 'ausente' | 'rechazado' | 'sin_firma' | 'direccion_erronea' | 'otro';

/** Estados del bulto (envios_estado.codigo). */
export type EstadoBulto =
  | 'registrado'
  | 'en_preparacion'
  | 'preparado'
  | 'enviado'
  | 'en_reparto'
  | 'en_punto_recogida'
  | 'recibido'
  | 'problema'
  | 'devuelto_almacen'
  | 'devuelto_remitente'
  | 'cancelado';

export interface BultoRuta {
  codigo_qr: string;
  envio: string;
  estado: EstadoBulto;
  accion: 'entregar' | 'recoger';
  intentos: number;
  /** Quién lo recibió, si ya está entregado. El documento llega siempre enmascarado (****678Z). [PROVISIONAL, PI-112] */
  entrega?: { receptor: string; documento: string };
}

export interface ParadaRuta {
  orden: number;
  tipo: 'entrega' | 'recogida' | 'recogida_devolucion';
  destinatario: string;
  direccion: string;
  bultos: BultoRuta[];
}

/** GET /reparto/mi-ruta: la hoja de ruta del día del repartidor (RF-49). */
export interface MiRuta {
  id: string;
  fecha: string;
  vehiculo: string;
  /** `planificada` o `en_curso`: para entregar hay que empezar la ruta en «Mi reparto». */
  estado?: string;
  /** Número del servicio por base y tipo de vehículo (MLG-F-000001); falta en rutas antiguas. */
  codigo_servicio?: string | null;
  paradas: ParadaRuta[];
}

/** POST /reparto/lecturas: cada lectura de QR queda en la trazabilidad (RF-21, RF-25). */
export interface PeticionLectura {
  codigo_qr: string;
  accion: AccionEscaneo;
  /** Solo con accion = no_entregado. */
  resultado?: ResultadoFallido;
  /** Solo con accion = entregar (reparto_prueba_entrega). */
  receptor?: ReceptorEntrega;
  /** Obligatorias si el cliente se niega a firmar (resultado sin_firma, PI-53). */
  observaciones?: string;
  /** Solo con accion = no_entregado: foto del justificante como data URL (RF-136, hasta 5 MB). */
  justificante?: string;
}

/**
 * Prueba de entrega: quién recibe, su documento y su firma (RN-02, PI-48, PI-51, PI-52).
 * [PROVISIONAL, PI-112] DNI y firma están pendientes de validación legal; el servidor guarda el
 * número cifrado y la firma como documento, y nunca devuelve el número completo.
 */
export interface ReceptorEntrega {
  nombre: string;
  es_destinatario: boolean;
  /** Obligatoria si recibe otra persona (PI-51). */
  autorizacion?: string;
  documento_tipo: DocType;
  documento_numero: string;
  /** Por ahora solo a mano; leer el DNI con la cámara queda fuera (PI-52). */
  documento_metodo: 'manual';
  /** Firma del receptor: PNG en base64 (data URL). */
  firma: string;
}

export interface RespuestaLectura {
  codigo_qr: string;
  envio: string;
  estado: EstadoBulto;
  momento: string;
  /** Número de intento, si la lectura es un intento de entrega o recogida (máximo 2, PI-50). */
  intento?: number;
  /** Aviso para el repartidor (p. ej. «último intento: vuelve al almacén»). */
  aviso?: string;
  /** Documento del receptor, enmascarado (DNI ****678Z). Solo en entregas. */
  documento?: string;
}

/** Lectura ya hecha, tal y como se enseña en la lista de la pantalla. */
export interface LecturaHecha {
  codigo: string;
  accion: AccionPantalla;
  ok: boolean;
  mensaje: string;
  momento: Date;
}

/**
 * Formato propuesto del QR de cada bulto: código del envío y número de bulto (AMS-2038-01). [PROPUESTA]
 * Un pedido puede llevar varios bultos (PI-13), así que cada uno tiene el suyo.
 */
export const PATRON_QR = /^[A-Z]{2,4}-\d{4,10}-\d{2}$/;

/** Limpia lo que llega de la cámara, de un lector de mano (que «teclea» y pulsa Intro) o de la mano. */
export function normalizarCodigo(bruto: string): string {
  return bruto.trim().toUpperCase().replace(/\s+/g, '');
}

export const NOMBRE_ACCION: Record<AccionEscaneo, string> = {
  cargar: 'Cargar en la furgoneta',
  entregar: 'Entregar',
  no_entregado: 'No entregado',
  recoger: 'Recoger devolución',
  devolver_almacen: 'Vuelta al almacén',
};

export const NOMBRE_RESULTADO: Record<ResultadoFallido, string> = {
  ausente: 'Destinatario ausente',
  rechazado: 'Rechazado',
  sin_firma: 'Se niega a firmar',
  direccion_erronea: 'Dirección errónea',
  otro: 'Otro motivo',
};

export const NOMBRE_ESTADO: Record<EstadoBulto, string> = {
  registrado: 'Registrado',
  en_preparacion: 'En preparación',
  preparado: 'Preparado',
  enviado: 'Enviado',
  en_reparto: 'En reparto',
  en_punto_recogida: 'En punto de recogida',
  recibido: 'Entregado',
  problema: 'Intento fallido',
  devuelto_almacen: 'Devuelto al almacén',
  devuelto_remitente: 'Devuelto al remitente',
  cancelado: 'Cancelado',
};

/** Ficha de un bulto escaneado, sacada de la hoja de ruta ya cargada (no se pide nada al servidor). */
export interface FichaBulto {
  bulto: BultoRuta;
  parada: ParadaRuta;
  /** Los demás bultos del mismo envío (un pedido puede ir en varios, PI-13). */
  hermanos: BultoRuta[];
}

/** Busca el bulto en la hoja de ruta; `null` si no está en ella. */
export function fichaDeBulto(ruta: MiRuta | null, codigo: string): FichaBulto | null {
  const c = normalizarCodigo(codigo);
  for (const parada of ruta?.paradas ?? []) {
    const bulto = parada.bultos.find((b) => b.codigo_qr === c);
    if (!bulto) continue;
    const hermanos = (ruta?.paradas ?? []).flatMap((p) => p.bultos).filter((b) => b.envio === bulto.envio && b.codigo_qr !== c);
    return { bulto, parada, hermanos };
  }
  return null;
}

/**
 * Lo que se puede hacer con un bulto según su estado; la primera es la que toca ahora.
 * Una entrega se carga primero en la furgoneta y después se entrega (o se marca como no entregada,
 * o vuelve al almacén); una recogida se recoge y después vuelve al almacén. Vacío si ya no queda nada.
 * Es solo una ayuda de pantalla: quien decide si se puede es el servidor.
 */
export function accionesPosibles(bulto: BultoRuta): AccionEscaneo[] {
  if (bulto.accion === 'recoger') {
    if (bulto.estado === 'registrado') return ['recoger', 'no_entregado'];
    if (bulto.estado === 'problema') return bulto.intentos >= 2 ? [] : ['recoger'];
    return bulto.estado === 'en_reparto' ? ['devolver_almacen'] : [];
  }
  if (['preparado', 'enviado', 'devuelto_almacen'].includes(bulto.estado)) return ['cargar'];
  if (bulto.estado === 'en_reparto' || bulto.estado === 'problema') {
    return bulto.intentos >= 2 ? ['devolver_almacen'] : ['entregar', 'no_entregado', 'devolver_almacen'];
  }
  return [];
}

/** Documento enmascarado para enseñarlo: tipo y solo los 4 últimos caracteres (DNI ****678Z). */
export function enmascararDocumento(tipo: DocType, numero: string): string {
  const n = normalizeDoc(numero);
  return `${DOC_LABELS[tipo]} ****${n.slice(-4)}`;
}
