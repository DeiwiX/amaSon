import { HttpClient, HttpHeaders, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import { Pagina } from '../../core/auth/ident.models';
import { tipoDeFichero } from '../docs/docs.api';

/**
 * Cliente del módulo `rrhh` del servidor (backend/openapi/openapi.json, etiqueta «rrhh»):
 * fichas de empleados, horarios, ausencias, calendario, documentos laborales y «Mi ficha».
 * Los tipos son los del contrato, tal cual (snake_case). [PROVISIONAL · PI-112] Datos de RR. HH.
 * pendientes de validación legal: en la demo y en las pruebas solo hay datos ficticios (RF-06).
 */

export type EstadoEmpleado = 'alta' | 'baja';
export type TipoAusencia = 'vacaciones' | 'permiso' | 'baja_medica' | 'otro';
export type EstadoAusencia = 'solicitada' | 'aprobada' | 'rechazada';
export type TipoDocumento = 'contrato' | 'nomina' | 'otro';

export interface Direccion {
  linea1: string;
  linea2?: string | null;
  codigo_postal: string;
  localidad: string;
  provincia: string;
  pais?: string | null;
}

export interface EmpleadoListado {
  id: string;
  codigo: string;
  nombre: string;
  apellidos: string;
  email_corporativo: string;
  telefono: string;
  departamento: string;
  departamento_nombre: string;
  sector?: string | null;
  puesto?: string | null;
  es_repartidor: boolean;
  usuario_id?: string | null;
  estado: EstadoEmpleado;
}

export interface EmpleadoFicha extends EmpleadoListado {
  documento_identidad: string;
  direccion?: Direccion | null;
  permiso_conducir?: string | null;
  fecha_alta: string;
  fecha_baja?: string | null;
  motivo_baja?: string | null;
}

/** Datos del formulario de alta y de modificación. */
export interface DatosEmpleado {
  nombre: string;
  apellidos: string;
  documento_identidad: string;
  email_corporativo: string;
  telefono: string;
  direccion: Direccion;
  departamento: string;
  sector: string;
  puesto: string;
  es_repartidor: boolean;
  permiso_conducir: string;
  /** Id de la cuenta de usuario enlazada; vacío si no tiene. */
  usuario_id: string;
}

export interface Turno {
  /** 1 = lunes … 7 = domingo. */
  dia_semana: number;
  /** HH:MM */
  hora_inicio: string;
  hora_fin: string;
}

export interface Horario {
  empleado_id: string;
  codigo: string;
  nombre: string;
  apellidos: string;
  departamento: string;
  fecha: string;
  vigente_desde?: string | null;
  turnos: Turno[];
  minutos_semanales: number;
}

export interface Ausencia {
  id: string;
  empleado_id: string;
  empleado_codigo: string;
  empleado_nombre: string;
  empleado_apellidos: string;
  departamento: string;
  tipo: TipoAusencia;
  desde: string;
  hasta: string;
  estado: EstadoAusencia;
  resuelta_por?: string | null;
  dias_laborables: number;
  registrada_en: string;
  pedida_por_el_empleado: boolean;
}

/** Ausencia en el calendario: `tipo` es «vacaciones» o «ausencia» (el motivo no se enseña, PI-112). */
export interface AusenciaCalendario {
  empleado_id: string;
  codigo: string;
  nombre: string;
  apellidos: string;
  departamento: string;
  desde: string;
  hasta: string;
  tipo: 'vacaciones' | 'ausencia';
  dias_laborables: number;
}

export interface DocumentoEmpleado {
  documento_id: string;
  tipo: TipoDocumento;
  periodo?: string | null;
  descripcion?: string | null;
  nombre: string;
  tipo_mime: string;
  tamano_bytes: number;
  archivado_en: string;
}

export interface MiFicha {
  empleado: EmpleadoFicha;
  horario: Horario;
  ausencias: Ausencia[];
  dias_vacaciones_anio: number;
}

export interface FiltroEmpleados {
  pagina?: number;
  tam?: number;
  departamento?: string;
  estado?: EstadoEmpleado | '';
  es_repartidor?: boolean | null;
  /** Solo la ficha enlazada a esta cuenta. */
  usuario_id?: string;
  buscar?: string;
}

export interface FiltroAusencias {
  pagina?: number;
  tam?: number;
  empleado_id?: string;
  departamento?: string;
  estado?: EstadoAusencia | '';
  desde?: string;
  hasta?: string;
}

function params(f: object): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

const opcional = (v: string): string | null => (v.trim() ? v.trim() : null);

/** «Lucía Moreno Prieto» → nombre «Lucía» y apellidos «Moreno Prieto» (la primera palabra es el nombre). */
export function separarNombre(completo: string): { nombre: string; apellidos: string } {
  const partes = completo.trim().split(/\s+/).filter(Boolean);
  return { nombre: partes[0] ?? '', apellidos: partes.slice(1).join(' ') };
}

/** Cuenta de la que se copian los datos de una ficha nueva. */
export interface CuentaParaFicha {
  id: string;
  nombre: string;
  correo: string;
  /** Código del departamento de su rol, si tiene. */
  departamento: string | null;
}

/**
 * Rellena en la ficha lo que ya se sabe por la cuenta: nombre y apellidos, correo corporativo,
 * departamento y el enlace a la cuenta. Lo que ya estaba escrito en el formulario no se pisa.
 */
export function rellenarDesdeCuenta(d: DatosEmpleado, c: CuentaParaFicha): DatosEmpleado {
  const { nombre, apellidos } = separarNombre(c.nombre);
  return {
    ...d,
    nombre: d.nombre.trim() || nombre,
    apellidos: d.apellidos.trim() || apellidos,
    email_corporativo: d.email_corporativo.trim() || c.correo,
    departamento: c.departamento ?? d.departamento,
    usuario_id: c.id,
  };
}

/** Cuerpo de POST /rrhh/empleados a partir del formulario. */
export function peticionAlta(d: DatosEmpleado): Record<string, unknown> {
  return {
    nombre: d.nombre.trim(),
    apellidos: d.apellidos.trim(),
    documento_identidad: d.documento_identidad.trim(),
    email_corporativo: d.email_corporativo.trim(),
    telefono: d.telefono.trim(),
    direccion: { ...d.direccion, linea2: opcional(d.direccion.linea2 ?? ''), pais: opcional(d.direccion.pais ?? '') ?? 'ES' },
    departamento: d.departamento,
    sector: opcional(d.sector),
    puesto: opcional(d.puesto),
    es_repartidor: d.es_repartidor,
    permiso_conducir: opcional(d.permiso_conducir),
    usuario_id: opcional(d.usuario_id),
  };
}

/** Cuerpo de PATCH: solo lo que cambia. Un texto opcional vacío se envía como "" para quitarlo. */
export function cambiosDeEmpleado(antes: EmpleadoFicha, d: DatosEmpleado): Record<string, unknown> {
  const c: Record<string, unknown> = {};
  const texto = (k: keyof EmpleadoFicha & keyof DatosEmpleado) => {
    const nuevo = String(d[k] ?? '').trim();
    if (nuevo !== String(antes[k] ?? '')) c[k] = nuevo;
  };
  for (const k of ['nombre', 'apellidos', 'documento_identidad', 'email_corporativo', 'telefono', 'departamento', 'sector', 'puesto', 'permiso_conducir', 'usuario_id'] as const) texto(k);
  if (d.es_repartidor !== antes.es_repartidor) c['es_repartidor'] = d.es_repartidor;
  const dirAntes = JSON.stringify(normalizarDireccion(antes.direccion ?? null));
  const dirNueva = normalizarDireccion(d.direccion);
  if (JSON.stringify(dirNueva) !== dirAntes) c['direccion'] = dirNueva;
  return c;
}

function normalizarDireccion(d: Direccion | null): Direccion | null {
  if (!d) return null;
  return {
    linea1: d.linea1.trim(), linea2: opcional(d.linea2 ?? ''), codigo_postal: d.codigo_postal.trim(),
    localidad: d.localidad.trim(), provincia: d.provincia.trim(), pais: opcional(d.pais ?? '') ?? 'ES',
  };
}

@Injectable({ providedIn: 'root' })
export class RrhhApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(ruta: string): string {
    return apiUrl(this.config, `/rrhh${ruta}`);
  }

  // ---- Empleados (RF-04, PI-101) ----

  empleados(f: FiltroEmpleados): Observable<Pagina<EmpleadoListado>> {
    return this.http.get<Pagina<EmpleadoListado>>(this.url('/empleados'), { params: params(f) });
  }

  empleado(id: string): Observable<EmpleadoFicha> {
    return this.http.get<EmpleadoFicha>(this.url(`/empleados/${encodeURIComponent(id)}`));
  }

  crear(d: DatosEmpleado): Observable<{ id: string; codigo: string }> {
    return this.http.post<{ id: string; codigo: string }>(this.url('/empleados'), peticionAlta(d));
  }

  modificar(id: string, cambios: Record<string, unknown>): Observable<void> {
    return this.http.patch<void>(this.url(`/empleados/${encodeURIComponent(id)}`), cambios);
  }

  darDeBaja(id: string, motivo: string): Observable<void> {
    return this.http.delete<void>(this.url(`/empleados/${encodeURIComponent(id)}`), { params: params({ motivo }) });
  }

  reactivar(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/empleados/${encodeURIComponent(id)}/reactivar`), null);
  }

  /** Eliminación definitiva: solo de una ficha de baja sin documentos (RNF-08). */
  eliminar(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/empleados/${encodeURIComponent(id)}/eliminar`), null);
  }

  // ---- Horarios y calendario (RF-118) ----

  horarios(f: { departamento?: string; fecha?: string; pagina?: number; tam?: number }): Observable<Pagina<Horario>> {
    return this.http.get<Pagina<Horario>>(this.url('/horarios'), { params: params(f) });
  }

  horario(id: string, fecha?: string): Observable<Horario> {
    return this.http.get<Horario>(this.url(`/empleados/${encodeURIComponent(id)}/horario`), { params: params({ fecha }) });
  }

  cambiarHorario(id: string, vigenteDesde: string, turnos: Turno[]): Observable<void> {
    return this.http.put<void>(this.url(`/empleados/${encodeURIComponent(id)}/horario`), { vigente_desde: vigenteDesde, turnos });
  }

  calendario(desde: string, hasta: string, departamento?: string): Observable<{ datos: AusenciaCalendario[] }> {
    return this.http.get<{ datos: AusenciaCalendario[] }>(this.url('/calendario'), { params: params({ desde, hasta, departamento }) });
  }

  // ---- Ausencias ----

  ausencias(f: FiltroAusencias): Observable<Pagina<Ausencia>> {
    return this.http.get<Pagina<Ausencia>>(this.url('/ausencias'), { params: params(f) });
  }

  registrarAusencia(empleadoId: string, tipo: TipoAusencia, desde: string, hasta: string): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/ausencias'), { empleado_id: empleadoId, tipo, desde, hasta });
  }

  aprobar(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/ausencias/${encodeURIComponent(id)}/aprobar`), null);
  }

  rechazar(id: string): Observable<void> {
    return this.http.post<void>(this.url(`/ausencias/${encodeURIComponent(id)}/rechazar`), null);
  }

  anular(id: string): Observable<void> {
    return this.http.delete<void>(this.url(`/ausencias/${encodeURIComponent(id)}`));
  }

  // ---- Documentos laborales (contratos y nóminas) ----

  documentos(empleadoId: string): Observable<{ datos: DocumentoEmpleado[] }> {
    return this.http.get<{ datos: DocumentoEmpleado[] }>(this.url(`/empleados/${encodeURIComponent(empleadoId)}/documentos`));
  }

  /** Sube el fichero tal cual en el cuerpo; los datos van en la URL (sin multipart, RNF-03). */
  archivar(empleadoId: string, d: { tipo: TipoDocumento; nombre: string; periodo?: string; descripcion?: string }, fichero: File): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url(`/empleados/${encodeURIComponent(empleadoId)}/documentos`), fichero, {
      params: params(d),
      headers: new HttpHeaders({ 'Content-Type': tipoDeFichero(fichero) }),
    });
  }

  descargar(empleadoId: string, documentoId: string): Observable<Blob> {
    return this.http.get(this.url(`/empleados/${encodeURIComponent(empleadoId)}/documentos/${encodeURIComponent(documentoId)}/contenido`), { responseType: 'blob' });
  }

  // ---- Mi ficha (cada empleado, lo suyo) ----

  miFicha(): Observable<MiFicha> {
    return this.http.get<MiFicha>(this.url('/mi-ficha'));
  }

  solicitar(tipo: TipoAusencia, desde: string, hasta: string): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/mi-ficha/ausencias'), { tipo, desde, hasta });
  }

  retirar(id: string): Observable<void> {
    return this.http.delete<void>(this.url(`/mi-ficha/ausencias/${encodeURIComponent(id)}`));
  }
}
