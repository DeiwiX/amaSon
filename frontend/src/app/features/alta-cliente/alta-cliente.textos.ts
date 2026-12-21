import { conContenidos } from '../../core/contenidos/contenidos';

/**
 * Textos de la solicitud de alta como cliente, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_ALTA_CLIENTE = conContenidos({
  'alta_cliente.titulo': 'Solicitar el alta como cliente',
  'alta_cliente.subtitulo':
    'Para comprar en el Marketplace o enviar paquetes necesitas ser cliente de amaSón. Rellena tus datos: revisamos la solicitud y, cuando la aceptemos, te avisamos por correo y ya puedes entrar.',
  'alta_cliente.quien': '¿Quién pide el alta?',
  'alta_cliente.particular': 'Particular',
  'alta_cliente.empresa': 'Empresa o autónomo',
  'alta_cliente.nombre': 'Nombre',
  'alta_cliente.razon_social': 'Razón social',
  'alta_cliente.apellidos': 'Apellidos',
  'alta_cliente.documento': 'DNI o NIE',
  'alta_cliente.documento_empresa': 'CIF (o DNI/NIE si eres autónomo)',
  'alta_cliente.email': 'Correo electrónico',
  'alta_cliente.email_ayuda': 'Será también el correo con el que entres.',
  'alta_cliente.telefono': 'Teléfono',
  'alta_cliente.direccion': 'Dirección',
  'alta_cliente.direccion_ayuda': 'La usamos para facturar y como dirección de entrega.',
  'alta_cliente.linea1': 'Calle y número',
  'alta_cliente.linea2': 'Piso, puerta… (opcional)',
  'alta_cliente.codigo_postal': 'Código postal',
  'alta_cliente.localidad': 'Localidad',
  'alta_cliente.provincia': 'Provincia',
  'alta_cliente.acceso': 'Contraseña para entrar',
  'alta_cliente.contrasena': 'Contraseña (10 caracteres o más)',
  'alta_cliente.repetir': 'Repite la contraseña',
  'alta_cliente.contrasena_ayuda': 'La eliges tú y solo se guarda cifrada. No te valdrá hasta que aceptemos el alta.',
  'alta_cliente.comentario': '¿Quieres contarnos algo? (opcional)',
  'alta_cliente.enviar': 'Enviar la solicitud',
  'alta_cliente.enviando': 'Enviando…',
  'alta_cliente.ya_cuenta': '¿Ya eres cliente?',
  'alta_cliente.entrar': 'Inicia sesión',
  'alta_cliente.hecho_titulo': 'Solicitud enviada',
  'alta_cliente.hecho':
    'Hemos recibido tu solicitud. La revisará una persona de amaSón y te avisaremos por correo. Cuando esté aceptada, entra con tu correo y la contraseña que has elegido.',
  'alta_cliente.ir_escaparate': 'Volver al Marketplace',
  'alta_cliente.no_coinciden': 'Las dos contraseñas no coinciden.',
  'alta_cliente.espacios': 'La contraseña no puede empezar ni acabar en espacio.',
  'alta_cliente.corta': 'La contraseña debe tener al menos 10 caracteres.',
  'alta_cliente.enlace': '¿Aún no eres cliente? Solicita el alta',
  'alta_cliente.carrito_aviso': 'Para comprar necesitas ser cliente de amaSón.',
} as const);

export type ClaveAltaCliente = keyof typeof TEXTOS_ALTA_CLIENTE;
export const tac = (k: ClaveAltaCliente): string => TEXTOS_ALTA_CLIENTE[k];

/** Nombre de cada campo en los mensajes de error del servidor. */
export const CAMPOS_ALTA: Record<string, ClaveAltaCliente> = {
  nombre: 'alta_cliente.nombre', apellidos: 'alta_cliente.apellidos', documento_fiscal: 'alta_cliente.documento',
  email: 'alta_cliente.email', telefono: 'alta_cliente.telefono', linea1: 'alta_cliente.linea1', linea2: 'alta_cliente.linea2',
  codigo_postal: 'alta_cliente.codigo_postal', localidad: 'alta_cliente.localidad', provincia: 'alta_cliente.provincia',
  contrasena: 'alta_cliente.contrasena', comentario: 'alta_cliente.comentario',
};
