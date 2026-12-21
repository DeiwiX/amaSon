import { conContenidos } from '../../core/contenidos/contenidos';

/**
 * Textos de «Tráfico» (PI-34, ADR-0023), con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_TRAFICO = conContenidos({
  'trafico.titulo': 'Tráfico',
  'trafico.subtitulo': 'El simulador del reparto: mueve las furgonetas y lo que pasa en cada puerta.',
  'trafico.actualizar': 'Actualizar',
  'trafico.cargando': 'Cargando…',
  'trafico.no_disponible': 'Este servidor no trae el simulador: encenderlo no moverá nada.',
  'trafico.estado': 'Estado',
  'trafico.encendido': 'Encendido',
  'trafico.apagado': 'Apagado',
  'trafico.encender': 'Encender el simulador',
  'trafico.apagar': 'Apagar el simulador',
  'trafico.desde': 'Mueve las órdenes creadas desde',
  'trafico.nunca': 'Nunca se ha encendido.',
  'trafico.velocidad': 'Velocidad',
  'trafico.velocidad_ayuda': 'Multiplica el reloj: x1 es tiempo real, x60 convierte una hora en un minuto (de 1 a 1000).',
  'trafico.guardar_velocidad': 'Cambiar la velocidad',
  'trafico.preparacion': 'Minutos de preparación de una orden',
  'trafico.ausente': 'Probabilidad de que no haya nadie en casa',
  'trafico.solo_consulta': 'Solo el superadministrador puede encenderlo, apagarlo o cambiar su velocidad.',
  'trafico.cambiado': 'Simulador actualizado',
} as const);

export type ClaveTrafico = keyof typeof TEXTOS_TRAFICO;
