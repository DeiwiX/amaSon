/** Tipos del contrato docs/api/openapi.yaml · etiquetas "mail" y "directory". */

/** Carpetas de sistema; el backend puede añadir carpetas propias con otros ids. */
export type SystemFolderId = 'inbox' | 'sent' | 'drafts' | 'starred' | 'archive' | 'trash';

export interface MailFolder {
  id: SystemFolderId | string;
  name: string;
  system: boolean;
  unreadCount: number;
  totalCount: number;
}

export interface MailAddress {
  userId?: string | null;
  name: string;
  email: string;
}

export interface Attachment {
  id: string;
  fileName: string;
  mimeType: string;
  sizeBytes: number;
}

export interface MessageSummary {
  id: string;
  threadId: string;
  folderId: string;
  from: MailAddress;
  to: MailAddress[];
  subject: string;
  snippet: string;
  /** ISO 8601 UTC. */
  sentAt: string;
  isRead: boolean;
  isStarred: boolean;
  hasAttachments: boolean;
}

export interface Message extends MessageSummary {
  cc: MailAddress[];
  bcc?: MailAddress[];
  bodyText: string;
  /** HTML ya saneado por el servidor. Aun así, muéstralo con [innerHTML] (Angular vuelve a sanearlo). */
  bodyHtml?: string | null;
  inReplyTo?: string | null;
  attachments: Attachment[];
}

export interface MessagePage {
  items: MessageSummary[];
  page: number;
  pageSize: number;
  total: number;
}

export interface MessageQuery {
  folder: string;
  q?: string;
  unreadOnly?: boolean;
  /** ISO 8601 */
  from?: string;
  /** ISO 8601 */
  to?: string;
  page?: number;
  pageSize?: number;
}

export interface SendMessageRequest {
  to: string[];
  cc?: string[];
  bcc?: string[];
  subject: string;
  bodyText: string;
  bodyHtml?: string | null;
  attachmentIds?: string[];
  inReplyTo?: string | null;
  draftId?: string | null;
}

export type DraftRequest = Partial<Omit<SendMessageRequest, 'draftId'>>;

export interface MessagePatch {
  isRead?: boolean;
  isStarred?: boolean;
  folderId?: string;
}

export type BatchAction = 'markRead' | 'markUnread' | 'star' | 'unstar' | 'move' | 'trash' | 'restore';

export interface UnreadCount {
  total: number;
  byFolder: Record<string, number>;
}

export interface Recipient {
  kind: 'user' | 'department';
  id?: string;
  name: string;
  email: string;
  department?: string | null;
}
