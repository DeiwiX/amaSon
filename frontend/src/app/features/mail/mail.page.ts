import { ChangeDetectionStrategy, Component, OnInit, computed, effect, inject, signal } from '@angular/core';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { roleLabel } from '../../core/auth/auth.models';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { Logo } from '../../shared/logo';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { ComposeWindow } from './components/compose-window';
import { FolderList } from './components/folder-list';
import { MessageList } from './components/message-list';
import { MessageView } from './components/message-view';
import { initials } from './data/mail-format';
import { MailStore } from './data/mail.store';
import { UnreadService } from './data/unread.service';
import { PackageService } from '../package/package.service';

/**
 * Pantalla de correo.
 * - Escritorio: menú del ERP (según permisos), cabecera con búsqueda y tres columnas.
 * - Móvil (≤ 720 px): cabecera azul, lista o lectura a pantalla completa,
 *   cajón de carpetas, botón flotante «Redactar» y barra de pestañas.
 */
@Component({
  selector: 'app-mail-page',
  imports: [Icon, Logo, FolderList, MessageList, MessageView, ComposeWindow, SideNav, BarraSuperior, RouterLink],
  providers: [MailStore],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './mail.page.html',
  styleUrl: './mail.page.css',
})
export class MailPage implements OnInit {
  protected readonly store = inject(MailStore);
  protected readonly auth = inject(AuthService);
  /** Rol principal, p. ej. «Jefe de departamento · Almacén». */
  protected readonly roleText = computed(() => (this.auth.user()?.isSuperAdmin ? 'Superadministrador' : roleLabel(this.auth.user()?.roleAssignments[0] ?? { role: '', department: null })));
  protected readonly viewport = inject(Viewport);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly packages = inject(PackageService);
  private searchTimer: ReturnType<typeof setTimeout> | undefined;

  protected readonly drawerOpen = signal(false);
  protected readonly bump = signal(false);
  protected readonly composeSeeds = computed(() => {
    const seed = this.store.compose();
    return seed ? [seed] : [];
  });
  protected readonly userInitials = computed(() => initials(this.auth.user()?.fullName ?? ''));
  protected readonly mobileTitle = computed(() =>
    this.store.query() ? 'Resultados' : (this.store.currentFolder()?.name ?? 'Correo'),
  );

  constructor() {
    // HU-08: la consulta periódica descubre correo nuevo → se recarga la bandeja sin recargar la página;
    // y lo que el correo sabe tras cada acción (leer, borrar…) se comunica al contador común.
    const unread = inject(UnreadService);
    let known = -1;
    effect(() => {
      const n = unread.count();
      if (n !== null && known >= 0 && n > known) this.store.refresh();
      if (n !== null) known = n;
    });
    effect(() => {
      const n = this.store.inboxUnread();
      if (this.store.folders().length) {
        known = n;
        unread.count.set(n);
        unread.dismiss();
      }
    });
    // Pequeño «salto» del contador cuando cambia el número de no leídos.
    let last = -1;
    effect(() => {
      const n = this.store.inboxUnread();
      if (last >= 0 && n !== last) {
        this.bump.set(false);
        queueMicrotask(() => this.bump.set(true));
        setTimeout(() => this.bump.set(false), 500);
      }
      last = n;
    });
  }

  ngOnInit(): void {
    this.store.init();
    // «Escribirle un correo» desde otra pantalla (p. ej. una solicitud aceptada, RF-98): /correo?para=…
    const para = this.route.snapshot.queryParamMap.get('para')?.trim();
    if (para) this.store.openCompose({ to: [para] });
  }

  protected onSearch(value: string): void {
    clearTimeout(this.searchTimer);
    this.searchTimer = setTimeout(() => this.store.search(value), 300);
  }

  protected logout(): void {
    // Al salir se vuelve al primer paso: el ID del paquete.
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
