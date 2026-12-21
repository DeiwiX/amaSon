import { DatePipe, KeyValuePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { Observable, firstValueFrom } from 'rxjs';
import { toApiError } from '../../core/api/api-error';
import { DEPARTMENT_NAMES, ROLE_NAMES } from '../../core/auth/auth.models';
import { IdentApi } from '../../core/auth/app-modules';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { AccionDoc, Destinatario, NIVELES, Nivel, departamentosParaCrear, puedeDoc } from './docs-permisos';
import { DocVisor, DocsVisor } from './visor/docs-visor';
import { EDITABLES, claseDe } from './visor/clase';
import {
  Carpeta,
  CarpetaFicha,
  DocsApi,
  DocumentoFicha,
  DocumentoListado,
  ENTIDADES,
  Papelera,
  Privilegio,
  PrivilegiosCarpeta,
  TIPOS,
  ZonaCarpeta,
  formatTamano,
  tipoCorto,
} from './docs.api';

const TAM = 50;

type Vista = 'carpetas' | 'papelera';
type Formulario = 'carpeta' | 'subir' | 'renombrar-carpeta' | 'privilegios' | null;

/** Qué significa cada nivel, para el panel de privilegios (RF-149). */
const NIVEL_TEXTO: Record<Nivel, { nombre: string; ayuda: string }> = {
  oculto: { nombre: 'Oculto', ayuda: 'No ve la carpeta ni lo que hay dentro' },
  leer: { nombre: 'Leer', ayuda: 'Ve y descarga los documentos' },
  escribir: { nombre: 'Escribir', ayuda: 'Además sube, cambia y envía documentos a la papelera, y crea subcarpetas' },
  gestionar: { nombre: 'Gestionar', ayuda: 'Además renombra, mueve y borra carpetas y da privilegios' },
};

/** Carpetas de las zonas de clientes (RF-150): no se renombran, ni se mueven, ni van a la papelera. */
const ZONA_TEXTO: Record<ZonaCarpeta, { nombre: string; ayuda: string }> = {
  clientes: { nombre: 'Zonas de clientes', ayuda: 'Una carpeta por cliente, con su parte privada y su parte pública' },
  cliente: { nombre: 'Zona del cliente', ayuda: 'Parte privada (solo amaSón), parte pública (el cliente sube y ve lo suyo) y, desde su primera compra, sus facturas' },
  privada: { nombre: 'Privada', ayuda: 'Solo amaSón: el cliente no la ve' },
  publica: { nombre: 'Pública', ayuda: 'El cliente sube aquí y ve solo lo que ha subido él' },
  facturas: { nombre: 'Facturas', ayuda: 'Las guarda la aplicación al comprar el cliente; él las ve y las descarga, pero no las cambia' },
};

interface Confirmacion {
  texto: string;
  boton: string;
  peligro: boolean;
  hacer: () => void;
}

/**
 * Gestión documental (RF-02, RF-102, RF-103, RF-106, RF-108, RN-24). Se navega por carpetas; cada
 * persona ve y hace en cada carpeta lo que le deja su privilegio (oculto, leer, escribir o gestionar,
 * RF-149, ADR-0024), que se hereda hacia abajo y se da a usuarios o a roles desde el panel
 * «Privilegios» de la carpeta. Dentro se suben, descargan y versionan documentos (PI-92), se
 * buscan por nombre y tipo en todo lo que el usuario puede ver (RF-103) y lo borrado va a la
 * papelera, de donde se recupera durante una semana (PI-93). Los documentos se ven y se editan
 * dentro de la app (visor/, PI-92) y se suben también arrastrándolos a la carpeta abierta o, para una
 * versión nueva, a su ficha. Nada se borra solo (RN-18): vaciar la
 * papelera o eliminar para siempre es manual y solo para quien tiene `docs.documentos_eliminar` (P-08).
 * Los botones salen según el nivel que manda el servidor con cada carpeta y documento; el servidor vuelve a comprobarlo todo (RNF-05).
 *
 * [PROVISIONAL, RF-139] Los textos están en el código hasta que el backend sirva /contenidos.
 */
@Component({
  selector: 'app-docs-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, KeyValuePipe, DocsVisor],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './docs.page.html',
  styleUrls: ['../../shared/controles.css', './docs.page.css'],
  // Un fichero soltado fuera de las zonas de subida no debe abrirse en la ventana de la app.
  host: { '(window:dragover)': 'noAbrirFichero($event)', '(window:drop)': 'noAbrirFichero($event)' },
})
export class DocsPage {
  protected readonly auth = inject(AuthService);
  protected readonly viewport = inject(Viewport);
  private readonly api = inject(DocsApi);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);
  private readonly ident = inject(IdentApi);

  protected readonly deptName = DEPARTMENT_NAMES;
  protected readonly niveles = NIVELES;
  protected readonly nivelTexto = NIVEL_TEXTO;
  protected readonly zonaTexto = ZONA_TEXTO;
  protected readonly tipos = TIPOS;
  protected readonly entidades = ENTIDADES;
  protected readonly tamano = formatTamano;
  protected readonly tipo = tipoCorto;
  /** El servidor da el identificador de quien subió, no su nombre: entonces no se enseña. */
  protected readonly quien = (v: string | null | undefined) => (v && !/^\d+$/.test(v) ? v : null);
  protected readonly entidadNombre = (codigo: string) => ENTIDADES.find((e) => e.codigo === codigo)?.nombre ?? codigo;

  protected readonly vista = signal<Vista>('carpetas');
  /** Carpeta abierta; null en la raíz. */
  protected readonly carpeta = signal<CarpetaFicha | null>(null);
  protected readonly subcarpetas = signal<Carpeta[]>([]);
  protected readonly documentos = signal<DocumentoListado[]>([]);
  protected readonly total = signal(0);
  protected readonly pagina = signal(1);
  protected readonly buscar = signal('');
  protected readonly tipoMime = signal('');
  protected readonly papelera = signal<Papelera | null>(null);
  protected readonly ficha = signal<DocumentoFicha | null>(null);

  protected readonly loading = signal(true);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  protected readonly fieldErrors = signal<Record<string, string[]>>({});
  protected readonly formulario = signal<Formulario>(null);
  protected readonly confirmacion = signal<Confirmacion | null>(null);
  /** Documento abierto en el visor, con la versión (si no es la actual) y si empieza editando. */
  protected readonly visor = signal<{ doc: DocVisor; version?: number; editar: boolean } | null>(null);
  /** Se está arrastrando un fichero sobre la carpeta (subir) o sobre la ficha (versión nueva). */
  protected readonly arrastrando = signal<'carpeta' | 'ficha' | null>(null);
  private capasArrastre = 0;

  // Campos de los formularios
  protected readonly nombreCarpeta = signal('');
  protected readonly deptCarpeta = signal('');
  protected readonly fichero = signal<File | null>(null);
  protected readonly nombreDoc = signal('');
  protected readonly sensible = signal(false);
  protected readonly comentario = signal('');
  protected readonly nombreEdit = signal('');
  protected readonly entidad = signal(ENTIDADES[0].codigo);
  protected readonly entidadId = signal('');

  // Panel de privilegios de la carpeta abierta (RF-149)
  protected readonly privilegios = signal<PrivilegiosCarpeta | null>(null);
  /** Usuarios que se pueden elegir; vacío si no hay permiso para listarlos (se escribe el número). */
  protected readonly usuarios = signal<{ id: string; nombre: string }[]>([]);
  protected readonly roles = signal<{ codigo: string; nombre: string }[]>([]);
  protected readonly paraQuien = signal<'usuario' | 'rol'>('usuario');
  protected readonly usuarioSel = signal('');
  protected readonly rolSel = signal('');
  protected readonly deptSel = signal('');
  protected readonly nivelSel = signal<Nivel>('leer');

  /** Buscando en todo lo que puede ver, no en la carpeta abierta. */
  protected readonly buscando = computed(() => !!(this.buscar().trim() || this.tipoMime()));
  protected readonly pages = computed(() => Math.max(1, Math.ceil(this.total() / TAM)));
  /** Departamento de la carpeta abierta (el de la raíz de su ruta). */
  protected readonly deptActual = computed(() => this.carpeta()?.departamento ?? null);
  /** Nivel de quien consulta en la carpeta abierta (RF-149). */
  protected readonly nivelActual = computed(() => this.carpeta()?.nivel ?? null);
  protected readonly deptsCrear = computed(() => departamentosParaCrear(this.auth.user(), Object.keys(DEPARTMENT_NAMES)));
  protected readonly puedeEliminarAlgo = computed(() => this.auth.hasPermission('docs.documentos_eliminar'));
  /** Se puede soltar ficheros en la carpeta abierta. */
  protected readonly admiteArrastre = computed(() => this.vista() === 'carpetas' && !this.buscando() && !!this.carpeta() && this.puede('crear', this.nivelActual()));

  private searchTimer: ReturnType<typeof setTimeout> | undefined;
  private ultimaCarpeta: string | null | undefined;

  constructor() {
    this.route.queryParamMap.subscribe((q) => {
      const id = q.get('carpeta');
      if (id === this.ultimaCarpeta) return;
      this.ultimaCarpeta = id;
      this.abrirCarpeta(id);
    });
  }

  protected puede(accion: AccionDoc, nivel: Nivel | null | undefined): boolean {
    return puedeDoc(this.auth.user(), accion, nivel);
  }

  // ---------------------------------------------------------------- Navegación

  /** Navega a una carpeta (o a la raíz) dejando la ruta en la URL, para que «atrás» funcione. */
  protected ir(id: string | null): void {
    this.vista.set('carpetas');
    this.router.navigate([], { relativeTo: this.route, queryParams: { carpeta: id ?? null } });
    if (id === this.ultimaCarpeta) this.abrirCarpeta(id);
  }

  private abrirCarpeta(id: string | null): void {
    this.cerrarFormularios();
    this.ficha.set(null);
    this.buscar.set('');
    this.tipoMime.set('');
    this.pagina.set(1);
    this.loading.set(true);
    this.error.set(null);
    if (!id) {
      this.carpeta.set(null);
      this.documentos.set([]);
      this.total.set(0);
      this.api.carpetas(null).subscribe({
        next: (c) => {
          this.subcarpetas.set(c);
          this.loading.set(false);
        },
        error: (e) => this.fallo(e),
      });
      return;
    }
    this.api.carpeta(id).subscribe({
      next: (f) => {
        this.carpeta.set(f);
        this.api.carpetas(id).subscribe({ next: (c) => this.subcarpetas.set(c), error: (e) => this.fallo(e) });
        this.cargarDocumentos();
      },
      error: (e) => this.fallo(e),
    });
  }

  private cargarDocumentos(): void {
    this.loading.set(true);
    const enCarpeta = !this.buscando();
    if (enCarpeta && !this.carpeta()) {
      this.documentos.set([]);
      this.total.set(0);
      this.loading.set(false);
      return;
    }
    this.api
      .documentos({
        carpeta_id: enCarpeta ? this.carpeta()!.id : undefined,
        buscar: this.buscar().trim() || undefined,
        tipo_mime: this.tipoMime() || undefined,
        pagina: this.pagina(),
        tam: TAM,
      })
      .subscribe({
        next: (p) => {
          this.documentos.set(p.datos);
          this.total.set(p.total);
          this.loading.set(false);
        },
        error: (e) => this.fallo(e),
      });
  }

  protected onSearch(value: string): void {
    this.buscar.set(value);
    clearTimeout(this.searchTimer);
    this.searchTimer = setTimeout(() => this.recargar(), 300);
  }

  protected setTipo(value: string): void {
    this.tipoMime.set(value);
    this.recargar();
  }

  protected limpiarBusqueda(): void {
    this.buscar.set('');
    this.tipoMime.set('');
    this.recargar();
  }

  private recargar(): void {
    this.pagina.set(1);
    this.cargarDocumentos();
  }

  protected goPage(n: number): void {
    this.pagina.set(Math.min(Math.max(1, n), this.pages()));
    this.cargarDocumentos();
  }

  /** Vuelve a pedir lo que se está viendo. */
  private refrescar(): void {
    if (this.vista() === 'papelera') {
      this.verPapelera();
      return;
    }
    const id = this.carpeta()?.id ?? null;
    if (id && !this.buscando()) {
      this.api.carpeta(id).subscribe({ next: (f) => this.carpeta.set(f), error: () => undefined });
      this.api.carpetas(id).subscribe({ next: (c) => this.subcarpetas.set(c), error: () => undefined });
    } else if (!id) {
      this.api.carpetas(null).subscribe({ next: (c) => this.subcarpetas.set(c), error: () => undefined });
    }
    this.cargarDocumentos();
  }

  // ---------------------------------------------------------------- Ficha del documento

  protected abrirDoc(d: DocumentoListado): void {
    this.cerrarFormularios();
    this.comentario.set('');
    this.entidadId.set('');
    this.api.documento(d.id).subscribe({
      next: (f) => {
        this.ficha.set(f);
        this.nombreEdit.set(f.nombre);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected cerrarFicha(): void {
    this.ficha.set(null);
    this.fieldErrors.set({});
  }

  private recargarFicha(): void {
    const f = this.ficha();
    if (!f) return;
    this.api.documento(f.id).subscribe({ next: (n) => this.ficha.set(n), error: (e) => this.fallo(e) });
  }

  protected descargar(d: { id: string; nombre: string }, version?: number): void {
    this.api.descargar(d.id, version).subscribe({
      next: (blob) => {
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = version ? conVersion(d.nombre, version) : d.nombre;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected guardarNombre(): void {
    const f = this.ficha();
    const nombre = this.nombreEdit().trim();
    if (!f || !nombre || nombre === f.nombre) return;
    this.hacer(this.api.modificar(f.id, { nombre }), 'Nombre cambiado', () => {
      this.recargarFicha();
      this.cargarDocumentos();
    });
  }

  protected cambiarSensible(valor: boolean): void {
    const f = this.ficha();
    if (!f) return;
    this.hacer(this.api.modificar(f.id, { sensible: valor }), valor ? 'Marcado como sensible' : 'Ya no es sensible', () => {
      this.recargarFicha();
      this.cargarDocumentos();
    });
  }

  protected subirVersion(input: HTMLInputElement): void {
    const f = this.ficha();
    const file = input.files?.[0];
    if (!f || !file) return;
    this.hacer(this.api.subirVersion(f.id, file, this.comentario().trim() || undefined), 'Versión nueva subida', () => {
      input.value = '';
      this.comentario.set('');
      this.recargarFicha();
      this.cargarDocumentos();
    });
  }

  protected vincular(): void {
    const f = this.ficha();
    const id = this.entidadId().trim();
    if (!f) return;
    if (!/^\d+$/.test(id)) {
      this.fieldErrors.set({ entidad_id: ['Escribe el número del registro'] });
      return;
    }
    this.hacer(this.api.vincular(f.id, this.entidad(), id), 'Vínculo añadido', () => {
      this.entidadId.set('');
      this.recargarFicha();
    });
  }

  protected desvincular(vinculoId: string): void {
    const f = this.ficha();
    if (!f) return;
    this.hacer(this.api.desvincular(f.id, vinculoId), 'Vínculo quitado', () => this.recargarFicha());
  }

  protected docAPapelera(d: DocumentoListado): void {
    this.confirmar(`«${d.nombre}» irá a la papelera. Se puede recuperar durante una semana.`, 'Enviar a la papelera', false, () =>
      this.hacer(this.api.aPapelera(d.id), 'Enviado a la papelera', () => {
        if (this.ficha()?.id === d.id) this.ficha.set(null);
        this.refrescar();
      }),
    );
  }

  // ---------------------------------------------------------------- Ver y editar (PI-92)

  /** Se puede editar dentro de la app: Word, Excel, CSV o texto, con permiso de modificar. */
  protected editable(d: { tipo_mime: string; nombre: string; nivel?: Nivel }): boolean {
    return EDITABLES.includes(claseDe(d.tipo_mime, d.nombre)) && this.puede('modificar', d.nivel);
  }

  protected ver(d: DocumentoListado, version?: number, editar = false): void {
    this.visor.set({ doc: d, version: version === d.version_actual ? undefined : version, editar });
  }

  protected cerrarVisor(): void {
    this.visor.set(null);
  }

  /** El visor ha guardado una versión nueva: se refrescan la ficha y la lista. */
  protected trasGuardarEnVisor(): void {
    this.recargarFicha();
    this.cargarDocumentos();
  }

  // ---------------------------------------------------------------- Arrastrar y soltar

  protected noAbrirFichero(e: DragEvent): void {
    if (traeFicheros(e)) e.preventDefault();
    if (e.type === 'drop') {
      this.arrastrando.set(null);
      this.capasArrastre = 0;
    }
  }

  protected sobreArrastre(e: DragEvent, zona: 'carpeta' | 'ficha'): void {
    if (!traeFicheros(e)) return;
    const f = this.ficha();
    const admite = zona === 'carpeta' ? this.admiteArrastre() : !!f && this.puede('modificar', f.nivel);
    if (!admite) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    if (e.type === 'dragenter') this.capasArrastre++;
    this.arrastrando.set(zona);
  }

  protected salirArrastre(e: DragEvent): void {
    if (!traeFicheros(e)) return;
    this.capasArrastre = Math.max(0, this.capasArrastre - 1);
    if (!this.capasArrastre) this.arrastrando.set(null);
  }

  protected soltar(e: DragEvent, zona: 'carpeta' | 'ficha'): void {
    const zonaActiva = this.arrastrando();
    this.arrastrando.set(null);
    this.capasArrastre = 0;
    if (!traeFicheros(e) || zonaActiva !== zona) return;
    e.preventDefault();
    e.stopPropagation();
    const { ficheros, carpetas } = ficherosSoltados(e);
    if (carpetas) this.error.set('Las carpetas no se suben arrastrando: crea la carpeta y arrastra dentro sus ficheros.');
    if (!ficheros.length) return;
    const f = this.ficha();
    if (zona === 'ficha' && f) {
      if (ficheros.length > 1) {
        this.error.set('Para una versión nueva suelta un solo fichero.');
        return;
      }
      this.hacer(this.api.subirVersion(f.id, ficheros[0], 'Subida arrastrando el fichero'), 'Versión nueva subida', () => {
        this.recargarFicha();
        this.cargarDocumentos();
      });
      return;
    }
    this.subirVarios(ficheros);
  }

  /**
   * Sube los ficheros soltados en la carpeta abierta, uno detrás de otro. Si ya hay un documento con
   * el mismo nombre, se sube como versión nueva de ese (como hace el SFTP, RF-141), no se duplica.
   */
  private async subirVarios(ficheros: File[]): Promise<void> {
    const c = this.carpeta();
    if (!c) return;
    this.busy.set(true);
    this.error.set(null);
    let nuevos = 0;
    let versiones = 0;
    const fallos: string[] = [];
    for (const [i, f] of ficheros.entries()) {
      this.aviso.set(ficheros.length > 1 ? `Subiendo ${i + 1} de ${ficheros.length}: ${f.name}…` : `Subiendo ${f.name}…`);
      try {
        if (!f.size) throw new Error('está vacío');
        const mismos = await firstValueFrom(this.api.documentos({ carpeta_id: c.id, buscar: f.name, tam: 50 }));
        const existente = mismos.datos.find((d) => d.nombre.toLocaleLowerCase('es') === f.name.toLocaleLowerCase('es'));
        if (existente) {
          await firstValueFrom(this.api.subirVersion(existente.id, f, 'Subida arrastrando el fichero'));
          versiones++;
        } else {
          await firstValueFrom(this.api.subir({ carpeta_id: c.id, nombre: f.name }, f));
          nuevos++;
        }
      } catch (e) {
        const err = e instanceof Error && !('status' in e) ? e.message : toApiError(e).title;
        fallos.push(`${f.name} (${err})`);
      }
    }
    this.busy.set(false);
    const partes = [nuevos ? `${nuevos} ${nuevos === 1 ? 'documento subido' : 'documentos subidos'}` : '', versiones ? `${versiones} ${versiones === 1 ? 'versión nueva' : 'versiones nuevas'} de documentos que ya estaban` : ''].filter(Boolean);
    if (partes.length) this.avisar(partes.join(' y '));
    else this.aviso.set(null);
    if (fallos.length) this.error.set(`No se ha podido subir: ${fallos.join(', ')}`);
    this.refrescar();
    if (versiones) this.recargarFicha();
  }

  // ---------------------------------------------------------------- Carpetas

  protected abrirFormulario(f: Formulario): void {
    this.fieldErrors.set({});
    this.error.set(null);
    this.formulario.set(this.formulario() === f ? null : f);
    if (f === 'carpeta') {
      this.nombreCarpeta.set('');
      this.deptCarpeta.set(this.deptsCrear()[0] ?? '');
    }
    if (f === 'subir') {
      this.fichero.set(null);
      this.nombreDoc.set('');
      this.sensible.set(false);
      this.comentario.set('');
    }
    if (f === 'renombrar-carpeta') this.nombreCarpeta.set(this.carpeta()?.nombre ?? '');
    if (f === 'privilegios' && this.formulario() === 'privilegios') this.abrirPrivilegios();
  }

  private cerrarFormularios(): void {
    this.formulario.set(null);
    this.confirmacion.set(null);
    this.fieldErrors.set({});
  }

  protected crearCarpeta(): void {
    const nombre = this.nombreCarpeta().trim();
    if (!nombre) {
      this.fieldErrors.set({ nombre: ['Escribe un nombre'] });
      return;
    }
    const padre = this.carpeta()?.id ?? null;
    if (!padre && !this.deptCarpeta()) {
      this.fieldErrors.set({ departamento: ['Elige el departamento'] });
      return;
    }
    this.hacer(this.api.crearCarpeta(nombre, padre, this.deptCarpeta() || null), 'Carpeta creada', () => {
      this.formulario.set(null);
      this.refrescar();
    });
  }

  protected renombrarCarpeta(): void {
    const c = this.carpeta();
    const nombre = this.nombreCarpeta().trim();
    if (!c || !nombre) return;
    this.hacer(this.api.renombrarCarpeta(c.id, nombre), 'Carpeta renombrada', () => {
      this.formulario.set(null);
      this.api.carpeta(c.id).subscribe({ next: (f) => this.carpeta.set(f), error: (e) => this.fallo(e) });
    });
  }

  protected carpetaAPapelera(c: Carpeta): void {
    this.confirmar(`La carpeta «${c.nombre}» irá a la papelera. Solo se puede si está vacía.`, 'Enviar a la papelera', false, () =>
      this.hacer(this.api.carpetaAPapelera(c.id), 'Carpeta enviada a la papelera', () => {
        if (this.carpeta()?.id === c.id) this.ir(c.carpeta_padre_id ?? null);
        else this.refrescar();
      }),
    );
  }

  // ---------------------------------------------------------------- Privilegios (RF-149)

  private abrirPrivilegios(): void {
    this.privilegios.set(null);
    this.usuarioSel.set('');
    this.rolSel.set('');
    this.deptSel.set('');
    this.nivelSel.set('leer');
    this.cargarPrivilegios();
    // Para elegir de una lista; si no hay permiso para ver usuarios o roles, se escribe el número
    // del usuario y los roles salen de la lista fija.
    if (!this.usuarios().length) {
      this.ident.users({ size: 200 }).subscribe({
        next: (p) => this.usuarios.set(p.datos.map((u) => ({ id: u.id, nombre: u.fullName ? `${u.fullName} (${u.email})` : u.email }))),
        error: () => undefined,
      });
    }
    if (!this.roles().length) {
      const fijos = Object.entries(ROLE_NAMES).map(([codigo, nombre]) => ({ codigo, nombre }));
      this.roles.set(fijos);
      this.ident.roles().subscribe({
        next: (r) => r.length && this.roles.set(r.filter((x) => x.active).map((x) => ({ codigo: x.code, nombre: x.name }))),
        error: () => undefined,
      });
    }
  }

  private cargarPrivilegios(): void {
    const c = this.carpeta();
    if (!c) return;
    this.api.privilegios(c.id).subscribe({ next: (p) => this.privilegios.set(p), error: (e) => this.fallo(e) });
  }

  /** «Ana Ruiz (ana@…)» o «Ventas · Comercial», para enseñar a quién va una asignación. */
  protected destinatario(p: Privilegio): string {
    if (p.usuario_id) return this.usuarios().find((u) => u.id === p.usuario_id)?.nombre ?? `Usuario n.º ${p.usuario_id}`;
    const rol = this.roles().find((r) => r.codigo === p.rol)?.nombre ?? ROLE_NAMES[p.rol ?? ''] ?? p.rol ?? '';
    const dept = p.departamento ? ` · ${this.deptName[p.departamento] ?? p.departamento}` : ' · todos los departamentos';
    return `Rol ${rol}${dept}`;
  }

  /** Nombre de la carpeta de arriba de la que viene un privilegio heredado. */
  protected carpetaDe(id: string): string {
    return this.carpeta()?.ruta.find((r) => r.id === id)?.nombre ?? 'una carpeta de arriba';
  }

  protected asignarPrivilegio(): void {
    const c = this.carpeta();
    if (!c) return;
    let destino: Destinatario;
    if (this.paraQuien() === 'usuario') {
      const id = this.usuarioSel().trim();
      if (!/^\d+$/.test(id)) {
        this.fieldErrors.set({ usuario_id: ['Elige un usuario o escribe su número'] });
        return;
      }
      destino = { usuario_id: id };
    } else {
      if (!this.rolSel()) {
        this.fieldErrors.set({ rol: ['Elige un rol'] });
        return;
      }
      destino = { rol: this.rolSel(), departamento: this.deptSel() || null };
    }
    this.hacer(this.api.asignarPrivilegio(c.id, destino, this.nivelSel()), 'Privilegio guardado', () => {
      this.usuarioSel.set('');
      this.cargarPrivilegios();
    });
  }

  protected cambiarNivel(p: Privilegio, nivel: Nivel): void {
    const c = this.carpeta();
    if (!c || nivel === p.nivel) return;
    const destino: Destinatario = p.usuario_id ? { usuario_id: p.usuario_id } : { rol: p.rol ?? '', departamento: p.departamento ?? null };
    this.hacer(this.api.asignarPrivilegio(c.id, destino, nivel), 'Privilegio cambiado', () => this.cargarPrivilegios());
  }

  protected retirarPrivilegio(p: Privilegio): void {
    const c = this.carpeta();
    if (!c) return;
    this.confirmar(
      `Se quitará el privilegio de ${this.destinatario(p)} en «${c.nombre}». Pasará a valer el de la carpeta de arriba, si lo hay; si no, dejará de verla.`,
      'Quitar',
      false,
      () => this.hacer(this.api.retirarPrivilegio(c.id, p.id), 'Privilegio quitado', () => this.cargarPrivilegios()),
    );
  }

  // ---------------------------------------------------------------- Subir

  protected elegirFichero(input: HTMLInputElement): void {
    const file = input.files?.[0] ?? null;
    this.fichero.set(file);
    if (file && !this.nombreDoc()) this.nombreDoc.set(file.name);
  }

  protected subir(): void {
    const c = this.carpeta();
    const file = this.fichero();
    const errores: Record<string, string[]> = {};
    if (!file) errores['fichero'] = ['Elige un fichero'];
    if (!this.nombreDoc().trim()) errores['nombre'] = ['Escribe un nombre'];
    if (!c || Object.keys(errores).length) {
      this.fieldErrors.set(errores);
      return;
    }
    const datos = { carpeta_id: c.id, nombre: this.nombreDoc().trim(), sensible: this.sensible(), comentario: this.comentario().trim() || undefined };
    this.hacer(this.api.subir(datos, file!), 'Documento subido', () => {
      this.formulario.set(null);
      this.refrescar();
    });
  }

  // ---------------------------------------------------------------- Papelera

  protected verPapelera(): void {
    this.cerrarFormularios();
    this.ficha.set(null);
    this.vista.set('papelera');
    this.loading.set(true);
    this.error.set(null);
    this.api.papelera().subscribe({
      next: (p) => {
        this.papelera.set(p);
        this.loading.set(false);
      },
      error: (e) => this.fallo(e),
    });
  }

  protected salirPapelera(): void {
    this.vista.set('carpetas');
    this.abrirCarpeta(this.carpeta()?.id ?? null);
  }

  protected restaurarDoc(d: DocumentoListado): void {
    this.hacer(this.api.restaurar(d.id), `«${d.nombre}» recuperado`, () => this.verPapelera());
  }

  protected restaurarCarpeta(c: Carpeta): void {
    this.hacer(this.api.restaurarCarpeta(c.id), `Carpeta «${c.nombre}» recuperada`, () => this.verPapelera());
  }

  protected eliminarDoc(d: DocumentoListado): void {
    this.confirmar(`«${d.nombre}» y todas sus versiones se eliminarán para siempre. No se puede deshacer.`, 'Eliminar para siempre', true, () =>
      this.hacer(this.api.eliminar(d.id), 'Documento eliminado', () => this.verPapelera()),
    );
  }

  protected eliminarCarpeta(c: Carpeta): void {
    this.confirmar(`La carpeta «${c.nombre}» se eliminará para siempre. No se puede deshacer.`, 'Eliminar para siempre', true, () =>
      this.hacer(this.api.eliminarCarpeta(c.id), 'Carpeta eliminada', () => this.verPapelera()),
    );
  }

  protected vaciar(): void {
    this.confirmar(
      'Se eliminará para siempre todo lo que hay en la papelera de los departamentos en los que puedes eliminar. No se puede deshacer.',
      'Vaciar la papelera',
      true,
      () =>
        this.api.vaciarPapelera(true).subscribe({
          next: (r) => {
            this.avisar(`Eliminados ${r.documentos} documentos y ${r.carpetas} carpetas`);
            this.verPapelera();
          },
          error: (e) => this.fallo(e),
        }),
    );
  }

  // ---------------------------------------------------------------- Utilidades

  private confirmar(texto: string, boton: string, peligro: boolean, hacer: () => void): void {
    this.confirmacion.set({ texto, boton, peligro, hacer });
  }

  protected aceptarConfirmacion(): void {
    const c = this.confirmacion();
    this.confirmacion.set(null);
    c?.hacer();
  }

  private hacer(op: Observable<unknown>, ok: string, despues: () => void): void {
    this.busy.set(true);
    this.error.set(null);
    this.aviso.set(null);
    op.subscribe({
      next: () => {
        this.busy.set(false);
        this.fieldErrors.set({});
        this.avisar(ok);
        despues();
      },
      error: (e) => this.fallo(e),
    });
  }

  private avisoTimer: ReturnType<typeof setTimeout> | undefined;

  /** Mensaje de confirmación que se quita solo a los pocos segundos. */
  private avisar(texto: string): void {
    this.aviso.set(texto);
    clearTimeout(this.avisoTimer);
    this.avisoTimer = setTimeout(() => this.aviso.set(null), 5000);
  }

  private fallo(e: unknown): void {
    const err = toApiError(e);
    this.fieldErrors.set(err.fieldErrors);
    this.error.set(err.detail && err.detail !== err.title ? `${err.title}: ${err.detail}` : err.title);
    this.loading.set(false);
    this.busy.set(false);
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}

/** El arrastre trae ficheros (no texto ni un enlace). */
function traeFicheros(e: DragEvent): boolean {
  return !!e.dataTransfer && Array.from(e.dataTransfer.types).includes('Files');
}

/** Ficheros soltados, sin las carpetas (que llegan como ficheros vacíos). */
export function ficherosSoltados(e: DragEvent): { ficheros: File[]; carpetas: boolean } {
  const dt = e.dataTransfer;
  if (!dt) return { ficheros: [], carpetas: false };
  const ficheros: File[] = [];
  let carpetas = false;
  const items = Array.from(dt.items ?? []);
  if (items.length) {
    for (const it of items) {
      if (it.kind !== 'file') continue;
      const entrada = it.webkitGetAsEntry?.();
      if (entrada?.isDirectory) {
        carpetas = true;
        continue;
      }
      const f = it.getAsFile();
      if (f) ficheros.push(f);
    }
  } else ficheros.push(...Array.from(dt.files));
  return { ficheros, carpetas };
}

/** «Contrato.docx», 2 → «Contrato (v2).docx». */
export function conVersion(nombre: string, version: number): string {
  const i = nombre.lastIndexOf('.');
  return i > 0 ? `${nombre.slice(0, i)} (v${version})${nombre.slice(i)}` : `${nombre} (v${version})`;
}
