import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable, map } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina, UsuarioListado } from '../../core/auth/ident.models';

/**
 * Cliente del módulo `puntos` del servidor (backend/openapi/openapi.json, etiqueta «puntos»):
 * gestión de los puntos físicos de recogida (RF-58), «Mi punto» del comercio (P-14) y los puntos
 * disponibles para los clientes (RF-63). El alta sale de una solicitud aceptada (RN-13), desde
 * «Solicitudes». Los tipos son los del contrato, tal cual (snake_case).
 */

export type EstadoPunto = 'alta' | 'baja';

/** Turno de apertura (PI-44). Un día puede tener hasta 4. */
export interface Turno {
  /** 1 lunes … 7 domingo. */
  dia_semana: number;
  /** HH:MM */
  apertura: string;
  /** HH:MM, después de la apertura. */
  cierre: string;
}

export interface Direccion {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais?: string | null;
}

export interface Importe {
  centimos: number;
  moneda: string;
}

/** Fila del listado (GET /puntos/puntos). */
export interface PuntoListado {
  id: string;
  codigo: string;
  nombre_comercio: string;
  email: string;
  telefono?: string | null;
  localidad?: string | null;
  provincia?: string | null;
  capacidad_maxima: number;
  /** Se ofrece a los clientes (RF-58). */
  activo: boolean;
  estado: EstadoPunto;
}

/** Ficha completa (GET /puntos/puntos/{id} y GET /puntos/mi-punto). */
export interface PuntoFicha {
  id: string;
  codigo: string;
  nombre_comercio: string;
  documento_fiscal: string;
  persona_contacto?: string | null;
  email: string;
  telefono?: string | null;
  direccion?: Direccion | null;
  /** Solicitud de colaboración de la que salió (RN-13). */
  solicitud_id: string;
  /** Cuenta de comercio vinculada. */
  usuario_id?: string | null;
  capacidad_maxima: number;
  dias_custodia: number;
  comision: Importe;
  activo: boolean;
  estado: EstadoPunto;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
  horarios: Turno[];
  /** Contadores de la hoja del cliente (21 dic 2026); faltan si el servidor no tiene envíos. */
  contadores?: ContadoresPunto | null;
}

/**
 * Contadores de la ficha del punto (RF-64): servicios (órdenes de entrega hacia el punto, sin las
 * canceladas), entregados (los que el repartidor ya ha dejado en el punto) y recogidos (los que el
 * cliente ya se ha llevado).
 */
export interface ContadoresPunto {
  servicios: number;
  entregados: number;
  recogidos: number;
}

/** Punto que puede elegir un cliente: sin datos de contacto ni condiciones (GET /puntos/disponibles). */
export interface PuntoDisponible {
  codigo: string;
  nombre_comercio: string;
  direccion: Direccion;
  horarios: Turno[];
}

/** Datos del formulario de la ficha (texto tal cual se escribe). */
export interface DatosPunto {
  nombre_comercio: string;
  documento_fiscal: string;
  persona_contacto: string;
  email: string;
  telefono: string;
  linea1: string;
  linea2: string;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais: string;
  capacidad_maxima: string;
  dias_custodia: string;
  /** Euros, con coma o punto. */
  comision: string;
}

function params(f: object): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

const numero = (v: string): number | null => (v.trim() ? Number(v.trim().replace(',', '.')) : null);

/** «1,50» → 150; vacío o no numérico → null. */
export function centimos(euros: string): number | null {
  const n = numero(euros);
  return n === null || Number.isNaN(n) ? null : Math.round(n * 100);
}

/** Ficha → formulario. */
export function formularioDe(p: PuntoFicha): DatosPunto {
  const d = p.direccion;
  return {
    nombre_comercio: p.nombre_comercio,
    documento_fiscal: p.documento_fiscal,
    persona_contacto: p.persona_contacto ?? '',
    email: p.email,
    telefono: p.telefono ?? '',
    linea1: d?.linea1 ?? '',
    linea2: d?.linea2 ?? '',
    codigo_postal: d?.codigo_postal ?? '',
    localidad: d?.localidad ?? '',
    provincia: d?.provincia ?? '',
    pais: d?.pais ?? 'ES',
    capacidad_maxima: String(p.capacidad_maxima),
    dias_custodia: String(p.dias_custodia),
    comision: (p.comision.centimos / 100).toFixed(2).replace('.', ','),
  };
}

/** Clave para comparar horarios sin que importe el orden. */
export function claveHorario(h: Turno[]): string {
  return [...h].map((t) => `${t.dia_semana}-${t.apertura}-${t.cierre}`).sort().join('|');
}

/**
 * Lo que ha cambiado respecto a la ficha, para el PATCH: solo se envía lo distinto (el servidor
 * rechaza un PATCH vacío). Contacto o teléfono vacíos se envían como texto vacío, que los borra.
 */
export function cambiosDePunto(antes: PuntoFicha, d: DatosPunto, horario: Turno[]): Record<string, unknown> {
  const c: Record<string, unknown> = {};
  const t = (v: string) => v.trim();
  if (t(d.nombre_comercio) !== antes.nombre_comercio) c['nombre_comercio'] = t(d.nombre_comercio);
  if (t(d.documento_fiscal).toUpperCase() !== antes.documento_fiscal) c['documento_fiscal'] = t(d.documento_fiscal);
  if (t(d.persona_contacto) !== (antes.persona_contacto ?? '')) c['persona_contacto'] = t(d.persona_contacto);
  if (t(d.email).toLowerCase() !== antes.email.toLowerCase()) c['email'] = t(d.email);
  if (t(d.telefono) !== (antes.telefono ?? '')) c['telefono'] = t(d.telefono);
  const a = antes.direccion;
  const nueva: Direccion = {
    linea1: t(d.linea1), linea2: t(d.linea2) || null, codigo_postal: t(d.codigo_postal), localidad: t(d.localidad),
    provincia: t(d.provincia), pais: t(d.pais).toUpperCase() || 'ES',
  };
  const igual = !!a && a.linea1 === nueva.linea1 && (a.linea2 ?? null) === nueva.linea2 && a.codigo_postal === nueva.codigo_postal
    && a.localidad === nueva.localidad && a.provincia === nueva.provincia && (a.pais ?? 'ES') === nueva.pais;
  if (!igual && (nueva.linea1 || a)) c['direccion'] = nueva;
  const cap = numero(d.capacidad_maxima);
  if (cap !== null && cap !== antes.capacidad_maxima) c['capacidad_maxima'] = cap;
  const dias = numero(d.dias_custodia);
  if (dias !== null && dias !== antes.dias_custodia) c['dias_custodia'] = dias;
  const com = centimos(d.comision);
  if (com !== null && com !== antes.comision.centimos) c['comision'] = { centimos: com, moneda: antes.comision.moneda };
  if (claveHorario(horario) !== claveHorario(antes.horarios)) c['horarios'] = horario;
  return c;
}

/**
 * Paquete de un punto como lo ve su comercio (GET /envios/mi-punto/paquetes, RF-64): sin teléfono,
 * dirección ni contenido (P-14). `en_transito`/`en_reparto` vienen, `en_punto` espera, `entregada`
 * ya se recogió.
 */
export interface PaqueteDePunto {
  codigo: string;
  destinatario: string;
  estado: 'en_transito' | 'en_reparto' | 'en_punto' | 'entregada' | 'incidencia';
  bultos: number;
  llegada_en: string | null;
  /** Hasta cuándo lo guarda el punto (PI-45). */
  vence_en: string | null;
  /** Sigue en el punto y pasó el plazo: vuelve al almacén (PI-46). */
  plazo_vencido: boolean;
  recogido_en: string | null;
}

export interface PaquetesDeMiPunto {
  punto_codigo: string;
  nombre_comercio: string;
  dias_custodia: number;
  capacidad_maxima: number;
  ocupacion: number;
  paquetes: PaqueteDePunto[];
}

/** Quién recoge el paquete (PI-48). [PROVISIONAL · PI-112] */
export interface EntregaEnPunto {
  nombre: string;
  /** DNI o NIE. */
  documento: string;
  /** PNG en data URL. */
  firma: string;
}

@Injectable({ providedIn: 'root' })
export class PuntosApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(ruta: string): string {
    return apiUrl(this.config, `/puntos${ruta}`);
  }

  private punto(id: string, extra = ''): string {
    return this.url(`/puntos/${encodeURIComponent(id)}${extra}`);
  }

  /** GET /puntos/puntos (puntos.puntos_ver). */
  puntos(f: { estado?: EstadoPunto | ''; activo?: boolean | ''; buscar?: string; pagina?: number; tam?: number }): Observable<Pagina<PuntoListado>> {
    return this.http.get<Pagina<PuntoListado>>(this.url('/puntos'), { params: params(f) });
  }

  ficha(id: string): Observable<PuntoFicha> {
    return this.http.get<PuntoFicha>(this.punto(id));
  }

  /** PATCH (puntos.puntos_modificar): solo los cambios, ver `cambiosDePunto`. */
  modificar(id: string, cambios: Record<string, unknown>): Observable<void> {
    return this.http.patch<void>(this.punto(id), cambios);
  }

  /** Activar o desactivar: sigue de alta, pero se ofrece o no a los clientes (RF-58). */
  activar(id: string, activo: boolean): Observable<void> {
    return this.http.post<void>(this.punto(id, activo ? '/activar' : '/desactivar'), {});
  }

  darDeBaja(id: string, motivo: string): Observable<void> {
    return this.http.delete<void>(this.punto(id), { params: params({ motivo: motivo.trim() }) });
  }

  reactivar(id: string): Observable<void> {
    return this.http.post<void>(this.punto(id, '/reactivar'), {});
  }

  /** Elimina para siempre un punto dado de baja (puntos.puntos_eliminar; P-08). */
  eliminar(id: string): Observable<void> {
    return this.http.post<void>(this.punto(id, '/eliminar'), {});
  }

  vincularCuenta(id: string, usuarioId: string): Observable<void> {
    return this.http.post<void>(this.punto(id, '/cuenta'), { usuario_id: usuarioId });
  }

  desvincularCuenta(id: string): Observable<void> {
    return this.http.delete<void>(this.punto(id, '/cuenta'));
  }

  /**
   * Cuentas de comercio activas para vincular a un punto (P-14). El servidor no filtra por tipo en
   * GET /ident/usuarios: se busca por texto y se filtran aquí (decisión D-05 del plan, 17 dic 2026).
   */
  cuentasComercio(buscar: string): Observable<UsuarioListado[]> {
    return this.http
      .get<Pagina<UsuarioListado>>(apiUrl(this.config, '/ident/usuarios'), { params: params({ buscar: buscar.trim(), estado: 'activo', tam: 200 }) })
      .pipe(map((p) => p.datos.filter((u) => u.tipo === 'comercio')));
  }

  /** GET /puntos/mi-punto (puntos.mi_punto_gestionar). 404 si la cuenta no está vinculada. */
  miPunto(): Observable<PuntoFicha> {
    return this.http.get<PuntoFicha>(this.url('/mi-punto'));
  }

  /** GET /envios/mi-punto/paquetes (puntos.mi_punto_gestionar; RF-64, P-14). */
  paquetesDeMiPunto(): Observable<PaquetesDeMiPunto> {
    return this.http.get<PaquetesDeMiPunto>(apiUrl(this.config, '/envios/mi-punto/paquetes'));
  }

  /** POST /envios/mi-punto/paquetes/{codigo}/llegada: el paquete ha llegado al punto (PI-45). */
  registrarLlegada(codigo: string): Observable<PaqueteDePunto> {
    return this.http.post<PaqueteDePunto>(apiUrl(this.config, `/envios/mi-punto/paquetes/${encodeURIComponent(codigo.trim().toUpperCase())}/llegada`), {});
  }

  /** POST /envios/mi-punto/paquetes/{codigo}/entrega: entregado al cliente con nombre, DNI y firma (PI-48). */
  entregar(codigo: string, datos: EntregaEnPunto): Observable<PaqueteDePunto> {
    return this.http.post<PaqueteDePunto>(apiUrl(this.config, `/envios/mi-punto/paquetes/${encodeURIComponent(codigo)}/entrega`), datos);
  }

  /** GET /puntos/disponibles, pública (RF-63). `codigo_postal` admite el comienzo («29»). */
  disponibles(f: { codigo_postal?: string; localidad?: string; pagina?: number; tam?: number }): Observable<Pagina<PuntoDisponible>> {
    return this.http.get<Pagina<PuntoDisponible>>(this.url('/disponibles'), { params: params(f) });
  }
}
