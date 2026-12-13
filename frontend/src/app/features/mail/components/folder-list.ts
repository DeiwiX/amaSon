import { ChangeDetectionStrategy, Component, inject, output } from '@angular/core';
import { Icon } from '../../../shared/icon';
import { MailStore } from '../data/mail.store';
import { AuthService } from '../../../core/auth/auth.service';

const FOLDER_ICONS: Record<string, string> = {
  inbox: 'inbox', starred: 'star', sent: 'send', drafts: 'draft', archive: 'archive', trash: 'trash',
};

/**
 * Carpetas del correo. Se usa en la columna de escritorio y, con la clase
 * «in-drawer», dentro del cajón lateral del móvil.
 */
@Component({
  selector: 'app-folder-list',
  imports: [Icon],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './folder-list.html',
  styleUrl: './folder-list.css',
})
export class FolderList {
  protected readonly store = inject(MailStore);
  /** Redactar exige usar el buzón propio (correo.mi_buzon_usar). */
  protected readonly canWrite = inject(AuthService).hasPermission('correo.mi_buzon_usar');
  /** Se ha elegido carpeta o «Redactar» (el cajón móvil se cierra). */
  readonly picked = output<void>();

  protected icon(id: string): string {
    return FOLDER_ICONS[id] ?? 'inbox';
  }
}
