export declare const DEFAULT_CHAT_URL: string
export declare const CHAT_EVENT: 'busymate-ai://chat'
export declare const SDK_VERSION: '1.1.3'
export declare const IDENTITY_BUILD: '2.0.0'
export declare const MICROPHONE_ADAPTER: '1.0.0'

export interface ChatOptions {
  /** The tenant's https chat URL, query parameters included. */
  url?: string
  /** Assistant slug: allows exactly https://<assistant>.busymate.ai. Required for identity. */
  assistant?: string | null
  /** Extra EXACT https origins (no paths, wildcards or credentials). */
  origins?: string[]
  /** Install the identity bridge (default true). */
  identity?: boolean
  /** Install the microphone adapter (default true). */
  microphone?: boolean
  title?: string
  width?: number
  height?: number
}

export interface ChatEvent {
  label: string
  kind:
    | 'opened' | 'closed' | 'page-load' | 'navigation-refused' | 'external-open'
    | 'bridge-op' | 'bridge-denied' | 'bridge-event' | 'mint' | 'action' | 'close'
    | 'events-refused' | 'microphone-request' | 'media-decision' | 'renderer-restored'
  detail: string | null
}

export declare function openChat(options: ChatOptions): Promise<string>
export declare function closeChat(label?: string): Promise<void>
export declare function accountChanged(): Promise<void>
export declare function onChatEvent(handler: (event: ChatEvent) => void): Promise<() => void>
export declare function withLocale(url: string, locale: string): string

export declare const UNREAD_EVENT: 'busymate-ai://unread'
export declare const OPENER_EVENT: 'busymate-ai://opener'

/** What is waiting for the visitor in the chat. */
export interface Unread {
  count: number
  /** First sentence of the newest mate message, at most 80 characters. */
  preview: string
  /** ISO-8601 time of that message. */
  at: string | null
}

export interface Opener {
  id: string
  render: string
  variantId: string | null
  /** One to three messages, oldest first. */
  messages: string[]
  /** Up to four suggested replies. */
  quickReplies: string[]
  trigger: { kind: 'delay' | 'scroll' | 'exit'; value: number }
  /** The screen key it was chosen for. */
  screen: string
  /** The Console's "small screens: badge only": in a window narrower than 480 px the launcher shows the badge without the bubbles. */
  smallScreenBadgeOnly: boolean
  isTest: boolean
}

export declare function configure(options: ChatOptions): Promise<void>
export declare function unread(): Promise<Unread>
export declare function refreshUnread(): Promise<Unread>
export declare function onUnread(handler: (unread: Unread) => void): Promise<() => void>
export declare function openConversation(): Promise<string>
export declare function setScreen(screen: string): Promise<void>
export declare function opener(): Promise<Opener | null>
export declare function onOpener(handler: (opener: Opener | null) => void): Promise<() => void>
export declare function tapOpener(index?: number | null): Promise<string | null>
export declare function dismissOpener(): Promise<void>
export declare function reset(): Promise<void>

/** True unless the opener is badge-only and the window is narrower than 480 px (width unknown: true). */
export declare function showsBubbles(opener: Opener | null, width: number | null | undefined): boolean

/** "99+" above 99. */
export declare function badgeText(count: number): string

export interface LauncherOptions {
  position?: 'bottom-right' | 'bottom-left'
  /** A hex colour for the button and the quick replies. */
  accent?: string
  labels?: { open?: string; openWithUnread?: (count: number) => string; dismiss?: string; teaser?: string }
  parent?: Element
  /** The window whose width decides the badge-only rule (default: the document's window). */
  view?: { innerWidth: number; addEventListener?: Function; removeEventListener?: Function }
}

export interface LauncherHandle {
  element: Element
  destroy(): void
}

/** The built-in launcher: button, count badge, follow-up bubble, opener bubbles with quick replies. */
export declare function mountLauncher(options?: LauncherOptions): LauncherHandle
export declare function createLauncher(api: object, options?: LauncherOptions & { document?: Document }): LauncherHandle
