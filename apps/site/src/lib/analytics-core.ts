// The pure core of the site's analytics (site-analytics Phase 1). It knows no vendor and no DOM: `analytics.ts` binds it
// to PostHog, and `tests/analytics.test.mts` binds it to a fake. It holds four rules:
//   - the gate: nothing starts unless the page's origin is the production origin;
//   - the consent state: nothing reaches the transport until the visitor has chosen;
//   - the buffer: an event that arrives before that is kept (at most `BUFFER`) and sent after the choice;
//   - the no-throw rule: analytics never breaks a page (a deliberate exception to fail-loud, PRINCIPLES.md §7).

/// What the vendor says about the visitor's choice (`posthog.get_explicit_consent_status()`).
export type Consent = 'granted' | 'denied' | 'pending';
/// `off`: the gate is closed, or the transport failed. `starting`: `init()` has not finished.
export type Status = 'off' | 'starting' | Consent;

export interface Transport {
  /// Start the client. It can be asynchronous (the thin file loads the vendor code here). A throw or a rejection
  /// turns analytics off for good.
  init(): void | Promise<void>;
  capture(event: string, properties: Record<string, unknown>, timestamp?: Date): void;
  optIn(): void;
  optOut(): void;
  consent(): Consent;
}

/// One event, as a call site names it. A builder (Phase 3) makes each one, so a name is spelled once.
export interface AnalyticsEvent {
  event: string;
  properties?: Record<string, unknown>;
}

export interface AnalyticsDeps {
  /// The page's origin, and the one origin that may send (`ORIGIN` of `$lib/meta.ts`).
  origin: string;
  production: string;
  transport: Transport;
  /// Properties that describe where the event happened. They are read when the event arrives, not when it is sent:
  /// a buffered `$pageview` keeps the URL of the page it was for.
  context?: () => Record<string, unknown>;
}

// ── The events of the dictionary (site-analytics, Architecture) ───────────────────────────────────────────────────
// One builder for each event, so a test reads its properties, and a name is spelled once. No event carries free text,
// an error message or an input value. `$pageview` and `$pageleave` come from the core and the vendor, and `$web_vitals`
// from the vendor's own extension.

/// Whether a copy button copied, or left the text for the reader to select.
export type Outcome = 'copied' | 'fallback';

export const installCopyEvent = (outcome: Outcome): AnalyticsEvent => ({ event: 'install_copy', properties: { outcome } });

export const codeCopyEvent = (block: string, outcome: Outcome): AnalyticsEvent => ({
  event: 'code_copy',
  properties: { block, outcome }
});

export const playgroundVariantEvent = (variant: string): AnalyticsEvent => ({
  event: 'playground_variant',
  properties: { variant }
});

export const playgroundLayersEvent = (layers: readonly string[]): AnalyticsEvent => ({
  event: 'playground_layers',
  properties: { layers: [...layers] }
});

/// The fault of the playground, as `Playground.svelte` keeps it: its code is sent, its message never is (a plain error's
/// message is free text).
export const faultEvent = (fault: { code: string; message?: string }): AnalyticsEvent => ({
  event: 'playground_fault',
  properties: { code: fault.code }
});

/// The most events that the core keeps while the visitor has not chosen. The next ones are dropped.
export const BUFFER = 16;

interface Held extends AnalyticsEvent {
  properties: Record<string, unknown>;
  /// Set only on a buffered event: the transport sends it with the time it happened.
  at?: Date;
}

export function createAnalytics({ origin, production, transport, context }: AnalyticsDeps) {
  let state: Status = origin === production ? 'starting' : 'off';
  let started = false;
  let held: Held[] = [];

  /// Run a transport call. A failure turns analytics off: the next call does nothing.
  function guard(call: () => void): boolean {
    try {
      call();
      return true;
    } catch {
      state = 'off';
      held = [];
      return false;
    }
  }

  const send = (entry: Held) => guard(() => transport.capture(entry.event, entry.properties, entry.at));

  function flush() {
    const waiting = held;
    held = [];
    for (const entry of waiting) if (!send(entry)) return;
  }

  /// Record the choice, then send what waited. Only the first choice has anything to send: the buffer is empty after it.
  function decided(choice: Consent) {
    state = choice;
    if (choice !== 'pending') flush();
  }

  function capture(event: AnalyticsEvent): void {
    if (state === 'off') return;
    const entry: Held = { event: event.event, properties: { ...context?.(), ...event.properties } };
    if (state === 'granted' || state === 'denied') {
      send(entry);
    } else if (held.length < BUFFER) {
      held.push({ ...entry, at: new Date() });
    }
  }

  return {
    /// Start the client once. It returns the state: a returning visitor is `granted` or `denied`, a new one `pending`.
    async init(): Promise<Status> {
      if (state !== 'starting' || started) return state;
      started = true;
      try {
        await transport.init();
        decided(transport.consent());
      } catch {
        state = 'off';
        held = [];
      }
      return state;
    },

    capture,

    pageview: (): void => capture({ event: '$pageview' }),

    /// A visitor can change the choice later, so `accept` and `reject` work from every started state.
    accept(): Status {
      if (state === 'off' || state === 'starting') return state;
      if (guard(() => transport.optIn())) decided('granted');
      return state;
    },

    reject(): Status {
      if (state === 'off' || state === 'starting') return state;
      if (guard(() => transport.optOut())) decided('denied');
      return state;
    },

    status: (): Status => state
  };
}

export type Analytics = ReturnType<typeof createAnalytics>;
