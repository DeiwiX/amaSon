import { HttpClient } from '@angular/common/http';
import { Injectable, computed, inject, signal } from '@angular/core';
import { Observable, catchError, forkJoin, map, of, switchMap, tap } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';
import { SESION_POR_TOKEN, borrarToken, guardarToken, idEquipo } from '../api/servidor-conectado';
import { LoginRequest, User } from './auth.models';
import { InfoModulo, PeticionSesion, RespuestaSesion, RespuestaSesionActual } from './ident.models';
import { PERMISOS_POR_ROL, TODOS_LOS_PERMISOS } from './matriz-permisos';

/** Rutas de sesión: un 401 en ellas es la respuesta esperada, no una sesión caducada. */
export const SESSION_PATHS = ['/ident/sesion', '/modulos', '/salud'];

/** Rutas públicas por prefijo (seguimiento por número de pedido, sin sesión). [PROPUESTA: aún no están en el backend] */
export const PUBLIC_PATH_PREFIXES = ['/seguimiento/'];

/**
 * Sesión web con el backend real (ADR-0009): la identifica la cookie HttpOnly `amason_sesion`,
 * que el navegador envía solo. El frontend nunca ve ni guarda el token.
 * En los ejecutables conectados (ADR-0014) se pide una sesión de aplicación: el token llega en la
 * respuesta, se guarda en el equipo y el interceptor lo pone en `Authorization: Bearer`.
 *
 *   POST   /api/v1/ident/sesion                     iniciar sesión
 *   GET    /api/v1/ident/sesion                     quién soy (también al recargar la página)
 *   DELETE /api/v1/ident/sesion                     cerrar sesión
 *   POST   /api/v1/ident/sesion/cambiar-contrasena  cambiar la contraseña propia
 *   GET    /api/v1/modulos                          módulos activos en el servidor
 */
@Injectable({ providedIn: 'root' })
export class AuthService {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private readonly porToken = inject(SESION_POR_TOKEN);

  private readonly currentUser = signal<User | null>(null);
  /** Códigos de los módulos activos en el servidor; null si no se sabe (no se oculta nada). */
  private readonly modules = signal<string[] | null>(null);
  /** Módulos que responde el simulado del navegador (versión «simulado»), no el servidor. */
  private readonly simulated = signal<string[]>([]);

  readonly user = this.currentUser.asReadonly();
  readonly activeModules = this.modules.asReadonly();
  /** Módulos que responde el simulado del navegador; vacío con el servidor real. */
  readonly simulatedModules = this.simulated.asReadonly();
  readonly isAuthenticated = computed(() => this.currentUser() !== null);

  login(request: LoginRequest): Observable<User> {
    const body: PeticionSesion = {
      correo: request.email.trim(),
      contrasena: request.password,
      tipo: this.porToken ? 'aplicacion' : 'web',
      mantener: request.keep ?? false,
      equipo: idEquipo(),
    };
    return this.http.post<RespuestaSesion>(apiUrl(this.config, '/ident/sesion'), body).pipe(
      tap((r) => {
        if (this.porToken) guardarToken(r.token, request.keep ?? false);
      }),
      // Si al arrancar no se pudieron leer los módulos (servidor aún sin levantar), se piden ahora.
      switchMap((r) => (this.modules() === null ? this.loadModules() : of(null)).pipe(map(() => r))),
      // El servidor ya manda roles y permisos al entrar; si no (versiones anteriores), se piden.
      switchMap((r) => (r.sesion ? of(this.guardarUsuario(r.sesion)) : this.me())),
    );
  }

  /** Lee la sesión vigente (la cookie la identifica) y la guarda. */
  me(): Observable<User> {
    return this.http
      .get<RespuestaSesionActual>(apiUrl(this.config, '/ident/sesion'))
      .pipe(map((s) => this.guardarUsuario(s)));
  }

  private guardarUsuario(s: RespuestaSesionActual): User {
    const user = toUser(s, this.simulated());
    this.currentUser.set(user);
    return user;
  }

  /**
   * Al arrancar la app: módulos activos y, si la cookie sigue valiendo, la sesión. Nunca falla.
   * Las dos peticiones van a la vez (RNF-03); el usuario se monta cuando están las dos, porque
   * sus permisos dependen de qué módulos son simulados.
   */
  restoreSession(): Observable<boolean> {
    const sesion = this.http
      .get<RespuestaSesionActual>(apiUrl(this.config, '/ident/sesion'))
      .pipe(catchError(() => of(null)));
    return forkJoin([this.loadModules(), sesion]).pipe(
      map(([, s]) => {
        // Sin sesión no se toca el usuario: no hay ninguno, salvo que alguien haya entrado mientras.
        if (!s) return false;
        this.guardarUsuario(s);
        return true;
      }),
    );
  }

  loadModules(): Observable<string[] | null> {
    return this.http.get<InfoModulo[]>(apiUrl(this.config, '/modulos')).pipe(
      tap((list) => this.simulated.set(list.filter((m) => m.version === 'simulado').map((m) => m.codigo))),
      map((list) => list.map((m) => m.codigo)),
      catchError(() => of(null)),
      tap((codes) => this.modules.set(codes)),
    );
  }

  logout(): Observable<void> {
    return this.http.delete<void>(apiUrl(this.config, '/ident/sesion')).pipe(
      catchError(() => of(undefined)),
      tap(() => this.clearSession()),
      map(() => undefined),
    );
  }

  /** Cambia la contraseña propia; el servidor cierra las demás sesiones del usuario. */
  changePassword(current: string, next: string): Observable<User> {
    return this.http
      .post<void>(apiUrl(this.config, '/ident/sesion/cambiar-contrasena'), {
        contrasena_actual: current,
        contrasena_nueva: next,
      })
      .pipe(switchMap(() => this.me()));
  }

  hasPermission(permission: string): boolean {
    return this.currentUser()?.permissions.includes(permission) ?? false;
  }

  /** true si el servidor tiene el módulo activo (o si no se ha podido saber). */
  isModuleActive(code: string): boolean {
    const list = this.modules();
    return list === null || list.includes(code);
  }

  /** true si el módulo lo responde el simulado del navegador (desarrollo o demo), no el servidor. */
  isModuleSimulated(code: string): boolean {
    return this.simulated().includes(code);
  }

  /** El correo se ofrece si el usuario tiene el permiso y el servidor tiene el módulo. */
  canUseMail(): boolean {
    return this.hasPermission('correo.mi_buzon_usar') && this.isModuleActive('correo');
  }

  /** Pedidos: gestión los ve todos y el cliente los suyos, si el servidor tiene el módulo (o se simula). */
  canUsePedidos(): boolean {
    return (this.hasPermission('pedidos.pedidos_ver') || this.hasPermission('pedidos.mis_pedidos_ver')) && this.isModuleActive('pedidos');
  }

  /**
   * «Mi reparto» y «Escanear bultos»: el repartidor registra sus entregas (DNI y firma) y lee los bultos.
   * [PROVISIONAL · PR 8 del plan de reparto, ADR-0023] Estas dos pantallas piden rutas que solo tiene
   * el simulado (/reparto/ruta, /reparto/mi-ruta, /reparto/lecturas…); el servidor real tiene otras
   * (/reparto/mis-rutas, /reparto/paradas/{id}/intentos). Hasta adaptarlas, solo se ofrecen con el
   * reparto simulado, para no enseñar «no encontrado: ruta».
   */
  canUseReparto(): boolean {
    return this.hasPermission('reparto.mis_entregas_registrar') && this.isModuleSimulated('reparto');
  }

  /** «Mi ficha»: datos, horario y vacaciones del propio empleado, si el servidor tiene el módulo rrhh. */
  canUseMiFicha(): boolean {
    return this.hasPermission('rrhh.mi_ficha_ver') && this.isModuleActive('rrhh');
  }

  /** «Mi vehículo»: la furgoneta que lleva hoy el repartidor, si el servidor tiene el módulo flota. */
  canUseMiVehiculo(): boolean {
    return this.hasPermission('flota.mi_vehiculo_ver') && this.isModuleActive('flota');
  }

  /**
   * «Mi punto»: el punto de recogida del comercio colaborador (P-14), si el servidor tiene el módulo puntos.
   * Quien gestiona todos los puntos (puntos.puntos_ver) ya los tiene en «Puntos de recogida» y no ve «Mi punto».
   */
  canUseMiPunto(): boolean {
    return this.hasPermission('puntos.mi_punto_gestionar') && !this.hasPermission('puntos.puntos_ver') && this.isModuleActive('puntos');
  }

  /**
   * Pantalla de inicio al entrar: «Mi panel» para todos (lo pidió el usuario el 18 dic), salvo que
   * tenga que cambiar la contraseña. Si se entra desde otra pantalla (p. ej. el carrito del
   * Marketplace), el login vuelve allí con `returnUrl` y esto no se usa.
   */
  homeUrl(): string {
    const user = this.currentUser();
    if (!user) return '/paquete';
    return user.mustChangePassword ? '/cambiar-contrasena' : '/panel';
  }

  /** Borra la sesión local sin llamar al servidor (p. ej. cuando el servidor responde 401). */
  clearSession(): void {
    this.currentUser.set(null);
    if (this.porToken) borrarToken();
  }
}

/**
 * Traduce la sesión del servidor. Los permisos son los que envía el servidor (vigentes en ese
 * momento, P-21). Los de los módulos que responde el simulado (desarrollo y demo) no existen en el
 * servidor y se deducen de la matriz aprobada. El superadministrador lo puede todo (P-07).
 */
export function toUser(s: RespuestaSesionActual, simulated: readonly string[] = []): User {
  const roles = s.roles.map((r) => r.rol);
  const fromMatrix = [...new Set(roles.flatMap((r) => PERMISOS_POR_ROL[r] ?? []))];
  const permissions = s.es_superadministrador
    ? [...TODOS_LOS_PERMISOS]
    : s.permisos
      ? [...new Set([...s.permisos, ...fromMatrix.filter((p) => simulated.includes(p.split('.')[0]))])]
      : fromMatrix;
  return {
    id: s.usuario.id,
    fullName: s.usuario.nombre_visible,
    email: s.correo,
    roles,
    roleAssignments: s.roles.map((r) => ({ role: r.rol, department: r.departamento ?? null })),
    department: s.roles.find((r) => r.departamento)?.departamento ?? null,
    isSuperAdmin: s.es_superadministrador,
    mustChangePassword: s.debe_cambiar_contrasena,
    permissions,
  };
}
