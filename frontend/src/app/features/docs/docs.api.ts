import { HttpClient, HttpHeaders, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { API_CONFIG, apiUrl } from '../../core/api/api-config';
import type { Destinatario, Nivel } from './docs-permisos';

/**
 * Gestión documental (RF-02, RF-102, RF-103, RF-106, RF-108). Contrato real del módulo `docs` del
 * backend Rust (backend/crates/api/src/docs.rs, /api/v1/docs/...): carpetas con privilegios por
 * rama para usuarios y roles (RF-149, ADR-0024), documentos con versiones y vínculos, búsqueda y
 * papelera de una semana (PI-93).
 *
 * Aviso: en backend/openapi/openapi.json el esquema `CarpetaApi` de docs queda tapado por el del
 * correo (los dos se llaman igual); los tipos de aquí siguen el código del servidor.
 */

/** Estado de un documento (el de una carpeta es `activa`). */
export type EstadoDoc = 'activo' | 'papelera';

/** Carpeta (GET /docs/carpetas). */
export interface Carpeta {
  id: string;
  nombre: string;
  carpeta_padre_id?: string | null;
  /** Código del departamento propietario; ya no da acceso, lo da el privilegio (RF-149). */
  departamento?: string | null;
  /** Ojo: en femenino, a diferencia del documento. */
  estado: 'activa' | 'papelera';
  /** Nivel de privilegio de quien consulta en esta carpeta (RF-149). */
  nivel?: Nivel;
  /**
   * Carpeta de las zonas de clientes (RF-150): la raíz «Clientes y empresas», la de un cliente o sus
   * partes privada y pública. No se renombran, ni se mueven, ni van a la papelera.
   */
  zona?: ZonaCarpeta | null;
  en_papelera_desde?: string | null;
  recuperable_hasta?: string | null;
  creado_en: string;
}

export type ZonaCarpeta = 'clientes' | 'cliente' | 'privada' | 'publica' | 'facturas';

/** Carpeta de la parte pública a la que el cliente puede subir (RF-150). */
export interface CarpetaDeZona {
  id: string;
  nombre: string;
  /** Sin ella, es la propia parte pública. */
  carpeta_padre_id?: string | null;
}

/** Archivo que el cliente ha subido a su zona (RF-150). */
export interface ArchivoDeZona {
  id: string;
  nombre: string;
  carpeta_id: string;
  tipo_mime: string;
  tamano_bytes: number;
  version_actual: number;
  creado_en: string;
  actualizado_en?: string | null;
  /** Hasta cuándo lo puede cambiar o borrar él (RN-28). */
  cambiable_hasta: string;
}

/** Factura del cliente en su carpeta «Facturas» (RF-150, 21 dic 2026): solo se ve y se descarga. */
export interface FacturaDeZona {
  id: string;
  nombre: string;
  tipo_mime: string;
  tamano_bytes: number;
  creado_en: string;
}

/** GET /docs/mi-zona: lo que el cliente ve de su zona. */
export interface MiZona {
  publica_id: string;
  carpetas: CarpetaDeZona[];
  /** Solo lo que ha subido él, del más reciente al más antiguo. */
  archivos: ArchivoDeZona[];
  minutos_para_cambiar: number;
  /** Su carpeta «Facturas», que se crea con su primera compra. */
  facturas_id?: string | null;
  /** Sus facturas, de la más reciente a la más antigua. */
  facturas: FacturaDeZona[];
}

/** POST /docs/clientes/{id}/zona: carpetas de la zona de un cliente. */
export interface ZonaDeCliente {
  carpeta_id: string;
  privada_id: string;
  publica_id: string;
}

export interface PasoRuta {
  id: string;
  nombre: string;
}

/** GET /docs/carpetas/{id}: la carpeta con sus migas de pan. */
export interface CarpetaFicha extends Carpeta {
  ruta: PasoRuta[];
  subcarpetas: number;
  documentos: number;
}

export interface DocumentoListado {
  id: string;
  nombre: string;
  carpeta_id?: string | null;
  departamento?: string | null;
  tipo_mime: string;
  sensible: boolean;
  /** Propiedades libres (PI-91). */
  propiedades?: Record<string, unknown> | null;
  version_actual: number;
  tamano_bytes: number;
  estado: EstadoDoc;
  en_papelera_desde?: string | null;
  recuperable_hasta?: string | null;
  creado_en: string;
  creado_por?: string | null;
  /** Propietario: renombra, mueve y borra el documento (hoja del cliente, bloque 3). Al principio, quien lo subió. */
  propietario_id?: string | null;
  propietario_nombre?: string | null;
  actualizado_en?: string | null;
  /** Nivel de privilegio de quien consulta en la carpeta del documento (RF-149). */
  nivel?: Nivel;
  /**
   * Si quien consulta puede renombrar, mover y mandar a la papelera el documento: su propietario,
   * quien gestiona la carpeta o la administración. Con «escribir» solo se toca lo propio.
   */
  puede_tocar?: boolean;
}

/** Asignación de privilegio en una carpeta: a un usuario o a un rol (RF-149). */
export interface Privilegio {
  id: string;
  /** Carpeta en la que está hecha (en los heredados, una de arriba). */
  carpeta_id: string;
  usuario_id?: string | null;
  rol?: string | null;
  /** Con rol: solo quien lo tiene en este departamento. */
  departamento?: string | null;
  nivel: Nivel;
  creado_en: string;
}

/** Asignación con la ruta legible de su carpeta, para el panel de administración. */
export interface PrivilegioConRuta extends Privilegio {
  /** Por ejemplo «LOG / Facturas / 2026». */
  carpeta_ruta: string;
}

/** GET /docs/privilegios: lo que tiene un usuario o un rol en todo el árbol y dónde se le puede dar. */
export interface PrivilegiosDe {
  asignaciones: PrivilegioConRuta[];
  carpetas: { id: string; ruta: string }[];
}

/** GET /docs/carpetas/{id}/privilegios. */
export interface PrivilegiosCarpeta {
  carpeta_id: string;
  propios: Privilegio[];
  /** De la carpeta de arriba más cercana a la raíz; la más cercana manda. */
  heredados: Privilegio[];
}

export interface Version {
  numero: number;
  tamano_bytes: number;
  hash_sha256: string;
  subido_por?: string | null;
  comentario?: string | null;
  creado_en: string;
}

export interface Vinculo {
  id: string;
  entidad: string;
  entidad_id: string;
  creado_en: string;
}

export interface DocumentoFicha extends DocumentoListado {
  /** De la más reciente a la más antigua. */
  versiones: Version[];
  vinculos: Vinculo[];
}

export interface Pagina<T> {
  datos: T[];
  pagina: number;
  tam: number;
  total: number;
}

export interface Papelera {
  carpetas: Carpeta[];
  documentos: DocumentoListado[];
  /** Días que se conserva lo que entra en la papelera (PI-93). */
  dias: number;
}

export interface FiltroDocumentos {
  pagina?: number;
  tam?: number;
  carpeta_id?: string;
  departamento?: string;
  /** Texto contenido en el nombre. */
  buscar?: string;
  /** Tipo que empieza así (`application/pdf`, `image/`…). */
  tipo_mime?: string;
  entidad?: string;
  entidad_id?: string;
  propiedad?: string;
  valor?: string;
}

export interface NuevoDocumento {
  carpeta_id: string;
  nombre: string;
  sensible?: boolean;
  comentario?: string;
}

/** Registros a los que se puede vincular un documento (RF-102). [PROVISIONAL] tablas de cada módulo. */
export const ENTIDADES: { codigo: string; nombre: string }[] = [
  { codigo: 'terceros_cliente', nombre: 'Cliente' },
  { codigo: 'terceros_proveedor', nombre: 'Proveedor' },
  { codigo: 'pedidos_pedido', nombre: 'Pedido' },
  { codigo: 'rrhh_empleado', nombre: 'Empleado' },
];

/** Filtros por tipo de fichero de la búsqueda (PI-01: sobre todo Excel y Word). */
export const TIPOS: { prefijo: string; nombre: string }[] = [
  { prefijo: 'application/vnd.openxmlformats-officedocument.wordprocessingml', nombre: 'Word' },
  { prefijo: 'application/vnd.openxmlformats-officedocument.spreadsheetml', nombre: 'Excel' },
  { prefijo: 'application/pdf', nombre: 'PDF' },
  { prefijo: 'image/', nombre: 'Imagen' },
  { prefijo: 'text/', nombre: 'Texto' },
];

/** Tipo de un fichero para la columna «Tipo» y su icono. */
export function tipoCorto(mime: string, nombre = ''): string {
  const ext = nombre.includes('.') ? nombre.split('.').pop()!.toLowerCase() : '';
  if (mime.includes('wordprocessingml') || mime === 'application/msword' || ['doc', 'docx', 'odt'].includes(ext)) return 'Word';
  if (mime.includes('spreadsheetml') || mime === 'application/vnd.ms-excel' || ['xls', 'xlsx', 'ods', 'csv'].includes(ext)) return 'Excel';
  if (mime === 'application/pdf' || ext === 'pdf') return 'PDF';
  if (mime.startsWith('image/')) return 'Imagen';
  if (mime.startsWith('text/')) return 'Texto';
  return ext ? ext.toUpperCase() : 'Fichero';
}

/** 1536 → «1,5 KB». */
export function formatTamano(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB'];
  let v = bytes / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toLocaleString('es-ES', { maximumFractionDigits: 1 })} ${units[i]}`;
}

/** Tipo que se envía al subir: el del navegador o, si no lo sabe, el de la extensión. */
export function tipoDeFichero(f: File): string {
  if (f.type) return f.type;
  const ext = f.name.split('.').pop()?.toLowerCase() ?? '';
  const porExt: Record<string, string> = {
    docx: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    xlsx: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    doc: 'application/msword',
    xls: 'application/vnd.ms-excel',
    odt: 'application/vnd.oasis.opendocument.text',
    ods: 'application/vnd.oasis.opendocument.spreadsheet',
    pdf: 'application/pdf',
    csv: 'text/csv',
    txt: 'text/plain',
  };
  return porExt[ext] ?? 'application/octet-stream';
}

function params(f: Record<string, string | number | boolean | undefined | null>): HttpParams {
  let p = new HttpParams();
  for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== null && v !== '') p = p.set(k, String(v));
  return p;
}

@Injectable({ providedIn: 'root' })
export class DocsApi {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);

  private url(path: string): string {
    return apiUrl(this.config, `/docs${path}`);
  }

  /** Subcarpetas de una carpeta, o las raíz (una o varias por departamento). */
  carpetas(padreId: string | null): Observable<Carpeta[]> {
    return this.http.get<Carpeta[]>(this.url('/carpetas'), { params: params({ padre_id: padreId }) });
  }

  carpeta(id: string): Observable<CarpetaFicha> {
    return this.http.get<CarpetaFicha>(this.url(`/carpetas/${encodeURIComponent(id)}`));
  }

  /** Crea una carpeta: una subcarpeta pide escribir en la que la contiene; la raíz, que necesita departamento, solo administración (RF-149). */
  crearCarpeta(nombre: string, padreId: string | null, departamento: string | null): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/carpetas'), { nombre, carpeta_padre_id: padreId, departamento: padreId ? null : departamento });
  }

  renombrarCarpeta(id: string, nombre: string): Observable<unknown> {
    return this.http.patch(this.url(`/carpetas/${encodeURIComponent(id)}`), { nombre });
  }

  /** Solo una carpeta vacía (docs.documentos_dar_baja). */
  carpetaAPapelera(id: string): Observable<unknown> {
    return this.http.delete(this.url(`/carpetas/${encodeURIComponent(id)}`));
  }

  restaurarCarpeta(id: string): Observable<unknown> {
    return this.http.post(this.url(`/carpetas/${encodeURIComponent(id)}/restaurar`), null);
  }

  eliminarCarpeta(id: string): Observable<unknown> {
    return this.http.post(this.url(`/carpetas/${encodeURIComponent(id)}/eliminar`), null);
  }

  /** Privilegios de la carpeta, propios y heredados (nivel gestionar; RF-149). */
  privilegios(id: string): Observable<PrivilegiosCarpeta> {
    return this.http.get<PrivilegiosCarpeta>(this.url(`/carpetas/${encodeURIComponent(id)}/privilegios`));
  }

  /** Da o cambia el privilegio de un usuario o de un rol en la carpeta; se hereda hacia abajo. */
  asignarPrivilegio(id: string, destinatario: Destinatario, nivel: Nivel): Observable<{ id: string }> {
    return this.http.put<{ id: string }>(this.url(`/carpetas/${encodeURIComponent(id)}/privilegios`), { ...destinatario, nivel });
  }

  retirarPrivilegio(id: string, privilegioId: string): Observable<unknown> {
    return this.http.delete(this.url(`/carpetas/${encodeURIComponent(id)}/privilegios/${encodeURIComponent(privilegioId)}`));
  }

  /**
   * Privilegios de un usuario o de un rol en todo el árbol (solo administración; hoja del cliente,
   * bloque 3). Valen para la aplicación y para el SFTP.
   */
  privilegiosDe(destinatario: Destinatario): Observable<PrivilegiosDe> {
    return this.http.get<PrivilegiosDe>(this.url('/privilegios'), { params: params({ ...destinatario }) });
  }

  /** Busca documentos (RF-103). */
  documentos(f: FiltroDocumentos): Observable<Pagina<DocumentoListado>> {
    return this.http.get<Pagina<DocumentoListado>>(this.url('/documentos'), { params: params({ ...f }) });
  }

  documento(id: string): Observable<DocumentoFicha> {
    return this.http.get<DocumentoFicha>(this.url(`/documentos/${encodeURIComponent(id)}`));
  }

  /** Sube el fichero tal cual en el cuerpo; la ficha va en la URL (sin multipart, RNF-03). */
  subir(d: NuevoDocumento, fichero: File): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/documentos'), fichero, {
      params: params({ carpeta_id: d.carpeta_id, nombre: d.nombre, sensible: d.sensible || null, comentario: d.comentario }),
      headers: new HttpHeaders({ 'Content-Type': tipoDeFichero(fichero) }),
    });
  }

  /** Versión nueva; las anteriores se conservan (PI-92). */
  subirVersion(id: string, fichero: File, comentario?: string): Observable<{ numero: number }> {
    return this.http.post<{ numero: number }>(this.url(`/documentos/${encodeURIComponent(id)}/versiones`), fichero, {
      params: params({ comentario }),
      headers: new HttpHeaders({ 'Content-Type': tipoDeFichero(fichero) }),
    });
  }

  /** Contenido de la versión actual o de la indicada. */
  descargar(id: string, version?: number): Observable<Blob> {
    return this.http.get(this.url(`/documentos/${encodeURIComponent(id)}/contenido`), { params: params({ version }), responseType: 'blob' });
  }

  modificar(id: string, cambios: { nombre?: string; sensible?: boolean; carpeta_id?: string; propiedades?: Record<string, unknown> }): Observable<unknown> {
    return this.http.patch(this.url(`/documentos/${encodeURIComponent(id)}`), cambios);
  }

  aPapelera(id: string): Observable<unknown> {
    return this.http.delete(this.url(`/documentos/${encodeURIComponent(id)}`));
  }

  restaurar(id: string): Observable<unknown> {
    return this.http.post(this.url(`/documentos/${encodeURIComponent(id)}/restaurar`), null);
  }

  /** Borra el documento y todas sus versiones; no se puede deshacer (P-08). */
  eliminar(id: string): Observable<unknown> {
    return this.http.post(this.url(`/documentos/${encodeURIComponent(id)}/eliminar`), null);
  }

  vincular(id: string, entidad: string, entidadId: string): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url(`/documentos/${encodeURIComponent(id)}/vinculos`), { entidad, entidad_id: entidadId });
  }

  desvincular(id: string, vinculoId: string): Observable<unknown> {
    return this.http.delete(this.url(`/documentos/${encodeURIComponent(id)}/vinculos/${encodeURIComponent(vinculoId)}`));
  }

  papelera(): Observable<Papelera> {
    return this.http.get<Papelera>(this.url('/papelera'));
  }

  /**
   * Vacía la papelera de los departamentos en los que se puede eliminar (P-08). Sin `todo`, solo lo
   * que ya pasó el plazo de recuperación; con `todo`, también lo reciente. Nada se borra solo (RN-18).
   */
  vaciarPapelera(todo: boolean): Observable<{ documentos: number; carpetas: number }> {
    return this.http.post<{ documentos: number; carpetas: number }>(this.url('/papelera/vaciar'), null, { params: params({ todo: todo || null }) });
  }

  // ------------------------------------------------------------ Zona del cliente (RF-150, RN-28)

  /** Lo que el cliente ve de su zona; se crea la primera vez. */
  miZona(): Observable<MiZona> {
    return this.http.get<MiZona>(this.url('/mi-zona'));
  }

  /** Sube un archivo a la parte pública (o a una de sus subcarpetas). Si el nombre está ocupado, se le añade un número. */
  subirAMiZona(fichero: File, nombre: string, carpetaId?: string | null): Observable<{ id: string }> {
    return this.http.post<{ id: string }>(this.url('/mi-zona/archivos'), fichero, {
      params: params({ nombre, carpeta_id: carpetaId || null }),
      headers: new HttpHeaders({ 'Content-Type': tipoDeFichero(fichero) }),
    });
  }

  descargarDeMiZona(id: string): Observable<Blob> {
    return this.http.get(this.url(`/mi-zona/archivos/${encodeURIComponent(id)}/contenido`), { responseType: 'blob' });
  }

  /** Durante los 30 minutos siguientes a la subida (RN-28). */
  renombrarEnMiZona(id: string, nombre: string): Observable<unknown> {
    return this.http.patch(this.url(`/mi-zona/archivos/${encodeURIComponent(id)}`), { nombre });
  }

  /** Sustituye el fichero durante los 30 minutos siguientes a la subida (RN-28); queda como versión nueva. */
  sustituirEnMiZona(id: string, fichero: File): Observable<{ numero: number }> {
    return this.http.put<{ numero: number }>(this.url(`/mi-zona/archivos/${encodeURIComponent(id)}/contenido`), fichero, {
      headers: new HttpHeaders({ 'Content-Type': tipoDeFichero(fichero) }),
    });
  }

  /** Lo envía a la papelera durante los 30 minutos siguientes a la subida (RN-28). */
  borrarDeMiZona(id: string): Observable<unknown> {
    return this.http.delete(this.url(`/mi-zona/archivos/${encodeURIComponent(id)}`));
  }

  /** Abre (y crea si falta) la zona de documentos de un cliente, para la gente de amaSón. */
  zonaDeCliente(clienteId: string): Observable<ZonaDeCliente> {
    return this.http.post<ZonaDeCliente>(this.url(`/clientes/${encodeURIComponent(clienteId)}/zona`), null);
  }
}
