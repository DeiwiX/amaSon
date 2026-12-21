import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { IdentApi } from '../../core/auth/app-modules';
import { DEPARTMENT_NAMES } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { Apunte, AuditoriaApi, FiltroAuditoria, FormatoExportacion, nombreExportacion } from './auditoria.api';

/** Textos de la pantalla. [PROVISIONAL, RF-139] En el código hasta que el backend sirva /contenidos. */
export const TEXTOS = {
  titulo: 'Auditoría',
  aviso:
    'Quién hizo qué y cuándo: entradas, salidas e intentos fallidos de sesión, correos enviados y recibidos, ' +
    'operaciones por SFTP, altas, cambios, bajas, permisos, descargas, fichas consultadas y consultas denegadas. ' +
    'Del correo se guardan el remitente y los destinatarios, nunca el asunto ni el contenido. ' +
    'Solo administración ve y exporta la auditoría, y tu consulta también queda apuntada.',
  vacio: 'No hay apuntes con esos filtros.',
  sistema: 'Proceso automático',
  desconocido: 'Desconocido',
  exportar_csv: 'Exportar a CSV',
  exportar_pdf: 'Exportar a PDF',
  exportar_ayuda: 'Se exportan, con los filtros de arriba, hasta 10.000 apuntes. El CSV se abre con Excel. La descarga también queda apuntada.',
  exportando: 'Preparando…',
};

/** Nombre de cada acción del servidor (nucleo::auditoria::Accion). */
export const ACCIONES: Record<string, string> = {
  acceso: 'Acceso',
  consulta: 'Consulta',
  alta: 'Alta',
  modificacion: 'Modificación',
  baja: 'Baja',
  eliminacion: 'Eliminación',
  descarga: 'Descarga',
  permiso: 'Roles y permisos',
  inicio_sesion: 'Inicio de sesión',
  fallo_sesion: 'Inicio de sesión fallido',
  cierre_sesion: 'Cierre de sesión',
  envio: 'Correo enviado',
  recepcion: 'Correo recibido',
};

/** Grupos del filtro «Tipo» (nucleo::auditoria::TipoApunte; hoja del cliente, 21 dic 2026). */
export const TIPOS: Record<string, string> = {
  sesion: 'Sesiones (entradas, salidas y fallos)',
  correo: 'Correo enviado y recibido',
  ftp: 'FTP / SFTP',
  documentos: 'Documentos',
  datos: 'Altas, cambios y bajas',
  permisos: 'Roles y permisos',
  consultas: 'Consultas y descargas',
};

/** Módulos del servidor que apuntan en la auditoría. */
export const MODULOS: Record<string, string> = {
  ident: 'Identidad y acceso',
  docs: 'Documentos',
  terceros: 'Clientes y proveedores',
  correo: 'Correo',
  catalogo: 'Catálogo',
  almacen: 'Almacén',
  pedidos: 'Pedidos',
  puntos: 'Puntos de recogida',
  notif: 'Avisos',
  sftp: 'SFTP',
  flota: 'Flota',
  reparto: 'Reparto',
  envios: 'Envíos',
  facturacion: 'Facturación',
  rrhh: 'RR. HH.',
};

const RESULTADOS: Record<string, string> = { ok: 'Hecho', denegado: 'Denegado', error: 'Error' };

/** Opciones del filtro «Resultado»: «Fallido» reúne lo denegado y los errores. */
const FILTRO_RESULTADO: Record<string, string> = { ok: 'Éxito', fallido: 'Fallido (denegado o error)', denegado: 'Denegado', error: 'Error' };

/** Nombre legible del objeto afectado (tabla del servidor); lo que no esté aquí se enseña tal cual. */
const ENTIDADES: Record<string, string> = {
  ident_sesion: 'Sesión',
  ident_usuario: 'Usuario',
  ident_usuario_rol: 'Rol de usuario',
  ident_rol: 'Rol',
  ident_rol_permiso: 'Permiso de rol',
  nucleo_parametro: 'Parámetro',
  ident_contenido: 'Texto o imagen',
  nucleo_auditoria: 'Auditoría',
  docs_documento: 'Documento',
  docs_carpeta: 'Carpeta',
  terceros_cliente: 'Cliente',
  terceros_proveedor: 'Proveedor',
  terceros_solicitud: 'Solicitud',
  correo_mensaje: 'Mensaje de correo',
  correo_cuenta: 'Cuenta de correo',
  correo_regla: 'Regla de correo',
  catalogo_articulo: 'Artículo',
  catalogo_tipo_impuesto: 'Tipo de impuesto',
  almacen_movimiento: 'Movimiento de almacén',
  almacen_ubicacion: 'Ubicación',
  pedidos_pedido: 'Pedido',
  puntos_punto: 'Punto de recogida',
  notif_aviso: 'Aviso',
  sftp: 'Fichero por SFTP',
};

const TAM = 50;

interface Empleado {
  id: string;
  nombre: string;
  email: string;
}

/**
 * Auditoría (RF-106, PI-94, RNF-13): qué ha hecho cada empleado y cuándo, con filtros combinables por
 * tipo, empleado, fechas, módulo, acción y resultado, y exportación de lo filtrado a CSV o PDF.
 * Contra GET /api/v1/ident/auditoria. Solo administración la ve (§8.1, regla 11, cambiada el 21 dic
 * 2026): lo decide el servidor, la pantalla solo enseña lo que devuelve (RNF-05).
 * [PROVISIONAL, PI-112] La auditoría de la actividad de los trabajadores sigue pendiente de validación legal.
 * `?usuario=<id>` abre la pantalla ya filtrada por esa persona (enlace desde «Usuarios y roles»).
 */
@Component({
  selector: 'app-auditoria-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './auditoria.page.html',
  styleUrls: ['../../shared/controles.css', '../panel/users.page.css', './auditoria.page.css'],
})
export class AuditoriaPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);
  private readonly api = inject(AuditoriaApi);
  private readonly ident = inject(IdentApi);

  protected readonly t = TEXTOS;
  protected readonly acciones = Object.entries(ACCIONES);
  protected readonly modulos = Object.entries(MODULOS);
  protected readonly tipos = Object.entries(TIPOS);
  protected readonly resultados = Object.entries(FILTRO_RESULTADO);

  protected readonly rows = signal<Apunte[]>([]);
  protected readonly total = signal(0);
  protected readonly page = signal(1);
  protected readonly loading = signal(true);
  protected readonly error = signal<string | null>(null);
  /** Apunte desplegado para ver el detalle. */
  protected readonly openId = signal<string | null>(null);
  /** Formato que se está exportando, para desactivar los botones mientras tanto. */
  protected readonly exportando = signal<FormatoExportacion | null>(null);

  /** Empleados para el desplegable: los que deja ver GET /ident/usuarios (permiso ident.usuarios_ver). */
  protected readonly empleados = signal<Empleado[]>([]);
  protected readonly usuario = signal(this.route.snapshot.queryParamMap.get('usuario') ?? '');
  protected readonly desde = signal('');
  protected readonly hasta = signal('');
  protected readonly tipo = signal('');
  protected readonly modulo = signal('');
  protected readonly accion = signal('');
  protected readonly resultado = signal('');
  /**
   * Instante en que empezó esta búsqueda. Cada consulta añade un apunte, así que las páginas
   * siguientes se piden con `hasta` fijo para que no se desplacen.
   */
  private corte = '';

  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  /** Nombre del empleado filtrado, para el subtítulo. */
  protected readonly empleadoFiltrado = computed(() => {
    const id = this.usuario();
    if (!id) return null;
    return this.empleados().find((e) => e.id === id)?.nombre ?? this.rows().find((r) => r.autor?.id === id)?.autor?.nombre ?? `#${id}`;
  });

  constructor() {
    if (this.auth.hasPermission('ident.usuarios_ver')) {
      this.ident.users({ size: 200 }).subscribe({
        next: (p) => this.empleados.set(
          p.datos.filter((u) => u.type !== 'cliente').map((u) => ({ id: u.id, nombre: u.fullName, email: u.email }))
            .sort((a, b) => a.nombre.localeCompare(b.nombre, 'es')),
        ),
        error: () => this.empleados.set([]),
      });
    }
    this.search();
  }

  /** Cambia un filtro y vuelve a buscar desde la primera página. */
  protected set(campo: 'usuario' | 'desde' | 'hasta' | 'tipo' | 'modulo' | 'accion' | 'resultado', valor: string): void {
    this[campo].set(valor);
    if (campo === 'usuario') this.syncUrl();
    this.search();
  }

  /** Filtra por quien hizo la operación (botón en cada fila). */
  protected soloDe(a: Apunte): void {
    if (!a.autor) return;
    this.set('usuario', a.autor.id);
  }

  protected limpiar(): void {
    for (const s of [this.usuario, this.desde, this.hasta, this.tipo, this.modulo, this.accion, this.resultado]) s.set('');
    this.syncUrl();
    this.search();
  }

  protected search(): void {
    this.corte = new Date().toISOString();
    this.load(1);
  }

  protected load(pagina: number): void {
    this.loading.set(true);
    this.openId.set(null);
    this.api.consultar(this.filtro(pagina)).subscribe({
      next: (p) => {
        this.rows.set(p.datos);
        this.total.set(p.total);
        this.page.set(p.pagina);
        this.loading.set(false);
        this.error.set(null);
      },
      error: (e) => {
        this.loading.set(false);
        this.rows.set([]);
        this.total.set(0);
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
      },
    });
  }

  /** Fichero con los apuntes de los filtros de ahora, hasta el mismo corte que la tabla. */
  protected exportar(formato: FormatoExportacion): void {
    if (this.exportando()) return;
    this.exportando.set(formato);
    const { pagina: _p, tam: _t, ...filtro } = this.filtro(1);
    this.api.exportar(filtro, formato).subscribe({
      next: (blob) => {
        this.exportando.set(null);
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = nombreExportacion(formato);
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      error: (e) => {
        this.exportando.set(null);
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
      },
    });
  }

  protected toggle(id: string): void {
    this.openId.set(this.openId() === id ? null : id);
  }

  protected accionDe(a: Apunte): string {
    // Hasta el 21 dic 2026 el cierre de sesión se apuntaba como «acceso» con `evento: cierre_sesion`.
    if (a.accion === 'acceso' && a.despues?.['evento'] === 'cierre_sesion') return 'Cierre de sesión';
    return ACCIONES[a.accion] ?? a.accion;
  }

  protected moduloDe(a: Apunte): string {
    return MODULOS[a.modulo] ?? a.modulo;
  }

  protected entidadDe(a: Apunte): string {
    // Lecturas denegadas: el servidor guarda la ruta que se pidió (crates/api/src/denegados.rs).
    if (a.entidad.startsWith('/')) return `Consulta de ${a.entidad}`;
    const nombre = ENTIDADES[a.entidad] ?? a.entidad;
    return a.entidadId ? `${nombre} ${a.entidadId}` : nombre;
  }

  protected departamentoDe(a: Apunte): string {
    return a.departamento ? DEPARTMENT_NAMES[a.departamento] ?? a.departamento : '';
  }

  protected resultadoDe(a: Apunte): string {
    return RESULTADOS[a.resultado] ?? a.resultado;
  }

  /** Fecha y hora en la zona del equipo, p. ej. «14/12/2026, 21:30:05». */
  protected cuando(a: Apunte): string {
    const d = new Date(a.momento);
    if (Number.isNaN(d.getTime())) return a.momento;
    return d.toLocaleString('es-ES', { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit' });
  }

  /** Cambios del detalle, campo a campo: [campo, antes, después]. */
  protected cambios(a: Apunte): [string, string, string][] {
    const campos = [...new Set([...Object.keys(a.antes ?? {}), ...Object.keys(a.despues ?? {})])];
    return campos.map((c) => [c, valor(a.antes?.[c]), valor(a.despues?.[c])]);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }

  private filtro(pagina: number): FiltroAuditoria {
    return {
      usuario: this.usuario(),
      desde: this.desde(),
      hasta: hastaEfectivo(this.hasta(), this.corte),
      tipo: this.tipo(),
      modulo: this.modulo(),
      accion: this.accion(),
      resultado: this.resultado(),
      pagina,
      tam: TAM,
    };
  }

  private syncUrl(): void {
    this.router.navigate([], { relativeTo: this.route, queryParams: { usuario: this.usuario() || null }, replaceUrl: true });
  }
}

/**
 * `hasta` que se envía: el día elegido entero (en UTC, como lo entiende el servidor), pero nunca
 * después del corte de la búsqueda, para que las consultas nuevas no muevan las páginas.
 */
export function hastaEfectivo(dia: string, corte: string): string {
  if (!dia) return corte;
  const finDelDia = Date.parse(`${dia}T00:00:00Z`) + 86_400_000;
  if (Number.isNaN(finDelDia)) return corte;
  return finDelDia < Date.parse(corte) ? dia : corte;
}

function valor(v: unknown): string {
  if (v === undefined) return '';
  if (v === null) return '—';
  return typeof v === 'object' ? JSON.stringify(v) : String(v);
}
