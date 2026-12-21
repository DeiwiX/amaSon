import { DocType, docError } from '../../shared/documento';
import { MockResult, problem } from './mock-backend';
import {
  BultoRuta,
  EstadoBulto,
  MiRuta,
  PATRON_QR,
  PeticionLectura,
  RespuestaLectura,
  ResultadoFallido,
  enmascararDocumento,
  normalizarCodigo,
} from '../../features/reparto/reparto.models';

/** Máximo de intentos de entrega o recogida (PI-50). */
export const MAX_INTENTOS = 2;

const RESULTADOS: ResultadoFallido[] = ['ausente', 'rechazado', 'sin_firma', 'direccion_erronea', 'otro'];
const DOC_TIPOS: DocType[] = ['dni', 'nie', 'pasaporte'];
/** Una firma de verdad es un PNG en base64 de cierto tamaño (como en origin/feature/frontend). */
const PATRON_FIRMA = /^data:image\/png;base64,[A-Za-z0-9+/=]{200,}$/;
/** Foto del justificante de una entrega fallida (RF-136). */
const PATRON_FOTO = /^data:image\/(jpeg|png|webp);base64,[A-Za-z0-9+/=]+$/;

/** Hoja de ruta FICTICIA del repartidor de prueba (RF-06). Dos bultos en el primer envío (PI-13). */
function rutaInicial(): MiRuta {
  const b = (codigo_qr: string, envio: string, accion: BultoRuta['accion'] = 'entregar', estado: EstadoBulto = 'preparado'): BultoRuta => ({
    codigo_qr,
    envio,
    estado,
    accion,
    intentos: 0,
  });
  return {
    id: 'R-2026-12-14-01',
    fecha: '2026-12-14',
    vehiculo: 'Furgoneta 4821-KLM',
    codigo_servicio: 'MLG-F-000014',
    paradas: [
      { orden: 1, tipo: 'entrega', destinatario: 'Laura Prueba Gómez', direccion: 'C/ Ficticia 12, 2.º B, Málaga',
        bultos: [b('AMS-2038-01', 'AMS-2038'), b('AMS-2038-02', 'AMS-2038')] },
      { orden: 2, tipo: 'entrega', destinatario: 'Comercio Ejemplo S. L.', direccion: 'Av. de Prueba 45, Málaga',
        bultos: [b('AMS-2041-01', 'AMS-2041')] },
      { orden: 3, tipo: 'recogida_devolucion', destinatario: 'Pedro Ficticio Ruiz', direccion: 'Pza. Inventada 3, Málaga',
        bultos: [b('AMS-2017-01', 'AMS-2017', 'recoger', 'registrado')] },
    ],
  };
}

/** Evento de trazabilidad: equivale a una fila de envios_evento con origen app_repartidor (RF-25). */
export interface EventoSimulado {
  codigo_qr: string;
  estado: EstadoBulto;
  momento: string;
  usuario_id: string;
  observaciones: string | null;
}

/**
 * Reparto simulado: hoja de ruta y lecturas de QR del repartidor. [PROPUESTA: aún no está en el backend]
 * Las reglas de qué se puede hacer con cada bulto las aplica el servidor; aquí se imitan.
 */
export class MockRepartoEscaneo {
  private ruta = rutaInicial();
  readonly eventos: EventoSimulado[] = [];
  /**
   * Pruebas de entrega guardadas (reparto_prueba_entrega). En el servidor real el número va cifrado y la
   * firma a MinIO; aquí se guardan tal cual, pero nunca se devuelven. [PROVISIONAL, PI-112]
   */
  readonly pruebas = new Map<string, { documento_tipo: DocType; documento_numero: string; firma: string }>();

  reset(): void {
    this.ruta = rutaInicial();
    this.eventos.length = 0;
    this.pruebas.clear();
  }

  handle(method: string, route: string, body: unknown, userId: string, perms: string[]): MockResult | null {
    // Solo atiende la hoja de ruta por bultos y las lecturas; el resto de /reparto lo lleva MockReparto.
    if (route !== '/reparto/mi-ruta' && route !== '/reparto/lecturas') return null;
    if (method === 'GET' && route === '/reparto/mi-ruta') {
      if (!perms.includes('reparto.mis_rutas_ver')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      return { status: 200, body: structuredClone(this.ruta) };
    }
    if (method === 'POST' && route === '/reparto/lecturas') {
      if (!perms.includes('reparto.mis_entregas_registrar')) return problem(403, 'No tienes permiso para esta acción', 'prohibido');
      return this.lectura((body ?? {}) as Partial<PeticionLectura>, userId);
    }
    return problem(404, 'No existe', 'no_encontrado');
  }

  private lectura(p: Partial<PeticionLectura>, userId: string): MockResult {
    const codigo = normalizarCodigo(String(p.codigo_qr ?? ''));
    if (!PATRON_QR.test(codigo)) return invalido('codigo_qr', 'El código no tiene el formato de una etiqueta de amaSón. Ejemplo: AMS-2038-01.');

    const bulto = this.ruta.paradas.flatMap((x) => x.bultos).find((x) => x.codigo_qr === codigo);
    if (!bulto) return problem(404, 'Este bulto no está en tu hoja de ruta de hoy', 'no_encontrado');

    const conflicto = (msg: string) => problem(409, msg, 'conflicto');
    // Foto del justificante (RF-136): solo en una entrega fallida, JPEG, PNG o WebP.
    if (p.justificante !== undefined && p.justificante !== null) {
      if (p.accion !== 'no_entregado') return invalido('justificante', 'La foto del justificante solo va con una entrega fallida.');
      if (!PATRON_FOTO.test(String(p.justificante))) return invalido('justificante', 'La foto tiene que ser JPEG, PNG o WebP.');
    }
    let nuevo: EstadoBulto;
    let intento: number | undefined;
    let aviso: string | undefined;
    let documento: string | undefined;

    switch (p.accion) {
      case 'cargar':
        if (bulto.accion !== 'entregar') return conflicto('Este bulto es una recogida: no se carga en el almacén');
        if (bulto.estado === 'en_reparto') return conflicto('Este bulto ya está cargado');
        if (bulto.estado !== 'preparado' && bulto.estado !== 'enviado' && bulto.estado !== 'devuelto_almacen') {
          return conflicto('Este bulto no se puede cargar en su estado actual');
        }
        nuevo = 'en_reparto';
        break;
      case 'entregar': {
        if (bulto.accion !== 'entregar') return conflicto('Este bulto es una recogida, no una entrega');
        if (bulto.estado !== 'en_reparto' && bulto.estado !== 'problema') return conflicto('Primero hay que cargar el bulto en la furgoneta');
        const r = p.receptor;
        if (!r?.nombre?.trim()) return invalido('receptor.nombre', 'Escribe el nombre de quien recibe el paquete.');
        // Otra persona solo puede recibirlo con autorización (PI-51).
        if (!r.es_destinatario && !r.autorizacion?.trim()) return invalido('receptor.autorizacion', 'Indica cómo consta la autorización del destinatario.');
        // Documento y firma del receptor (reparto_prueba_entrega, PI-52). [PROVISIONAL, PI-112]
        if (!DOC_TIPOS.includes(r.documento_tipo)) return invalido('receptor.documento_tipo', 'Elige el tipo de documento.');
        const errorDoc = docError(r.documento_tipo, String(r.documento_numero ?? ''));
        if (errorDoc) return invalido('receptor.documento_numero', errorDoc + '.');
        if (r.documento_metodo !== 'manual') return invalido('receptor.documento_metodo', 'Método de lectura del documento no válido.');
        if (!PATRON_FIRMA.test(String(r.firma ?? ''))) return invalido('receptor.firma', 'Falta la firma de quien recibe.');
        if (bulto.intentos >= MAX_INTENTOS) return conflicto('Ya se han hecho los dos intentos: el bulto vuelve al almacén');
        bulto.intentos += 1;
        intento = bulto.intentos;
        nuevo = 'recibido';
        this.pruebas.set(codigo, { documento_tipo: r.documento_tipo, documento_numero: r.documento_numero, firma: r.firma });
        documento = enmascararDocumento(r.documento_tipo, r.documento_numero);
        bulto.entrega = { receptor: r.nombre.trim(), documento };
        break;
      }
      case 'no_entregado':
        if (!p.resultado || !RESULTADOS.includes(p.resultado)) return invalido('resultado', 'Elige el motivo por el que no se ha podido entregar.');
        // Sin firma no se entrega (PI-53): queda como intento fallido y hay que explicar qué ha pasado.
        if (p.resultado === 'sin_firma' && !p.observaciones?.trim()) return invalido('observaciones', 'Explica por qué no firma.');
        if (bulto.estado !== 'en_reparto' && !(bulto.accion === 'recoger' && bulto.estado === 'registrado')) {
          return conflicto('Este bulto no está en reparto');
        }
        if (bulto.intentos >= MAX_INTENTOS) return conflicto('Ya se han hecho los dos intentos: el bulto vuelve al almacén');
        bulto.intentos += 1;
        intento = bulto.intentos;
        nuevo = 'problema';
        aviso =
          bulto.intentos >= MAX_INTENTOS
            ? 'Segundo y último intento (PI-50): lleva el bulto de vuelta al almacén.'
            : 'Primer intento fallido: queda un intento más.';
        break;
      case 'recoger':
        if (bulto.accion !== 'recoger') return conflicto('Este bulto es una entrega, no una recogida');
        if (bulto.estado !== 'registrado' && bulto.estado !== 'problema') return conflicto('Este bulto ya se ha recogido');
        bulto.intentos += 1;
        intento = bulto.intentos;
        nuevo = 'en_reparto';
        break;
      case 'devolver_almacen':
        if (bulto.estado === 'devuelto_almacen') return conflicto('Este bulto ya se ha devuelto al almacén');
        if (bulto.estado === 'recibido') return conflicto('Este bulto ya está entregado');
        if (bulto.estado !== 'en_reparto' && bulto.estado !== 'problema') return conflicto('Este bulto no ha salido del almacén');
        nuevo = 'devuelto_almacen';
        break;
      default:
        return invalido('accion', 'Acción no válida.');
    }

    bulto.estado = nuevo;
    const momento = new Date().toISOString();
    // Sin latitud ni longitud: la geolocalización de trabajadores está pendiente de validación legal (PI-112).
    this.eventos.push({ codigo_qr: codigo, estado: nuevo, momento, usuario_id: userId, observaciones: p.observaciones?.trim() || null });
    const respuesta: RespuestaLectura = { codigo_qr: codigo, envio: bulto.envio, estado: nuevo, momento, ...(intento ? { intento } : {}), ...(aviso ? { aviso } : {}), ...(documento ? { documento } : {}) };
    return { status: 200, body: respuesta };
  }
}

function invalido(campo: string, mensaje: string): MockResult {
  return problem(422, mensaje, 'validacion', { [campo]: [mensaje] }, campo);
}
