// The only file that knows PostHog (site-analytics Phase 1). It binds the pure core (`analytics-core.ts`) to the
// vendor's slim client. The client loads through a dynamic `import()` inside `init`: a page off the production
// origin never fetches it, and no page pays for it before the idle init.
import { createAnalytics, type Consent, type Transport } from './analytics-core';
import { ORIGIN } from './meta';

/// A public key: it can only write events, and the resume commits its own the same way (OQ1 = a).
const API_KEY = 'phc_BjSfsjToLyDS6tdt4oY6jnWdYEPxu8sUw77URkv3uxNY';
/// Direct to PostHog's US cloud (OQ2 = b): no proxy, so an ad blocker hides part of the audience.
const API_HOST = 'https://us.i.posthog.com';

type PostHog = typeof import('posthog-js/dist/module.slim').default;
let client: PostHog | undefined;

const transport: Transport = {
  async init() {
    const { default: posthog } = await import('posthog-js/dist/module.slim');
    posthog.init(API_KEY, {
      api_host: API_HOST,
      // A banner decides (OQ3 = c). A visitor who rejects is counted with no cookie and no stored id. The project
      // setting for cookieless mode must be on, or PostHog drops those events.
      cookieless_mode: 'on_reject',
      // The site sends `$pageview` itself, from `afterNavigate`: the router, not a page load, changes the page.
      capture_pageview: false,
      // Set apart from `capture_pageview`: the default ties the leave event to that flag.
      capture_pageleave: true,
      autocapture: false,
      // No replay, no survey, no feature flag (Non-goals). `advanced_disable_flags` also stops the config request
      // that `init` makes, so a visitor who has not chosen causes no request at all. Every feature that the site
      // wants is set here, in the client, not in the remote config.
      disable_session_recording: true,
      disable_surveys: true,
      advanced_disable_flags: true
    });
    client = posthog;
  },
  capture(event, properties, timestamp) {
    client!.capture(event, properties, timestamp ? { timestamp } : undefined);
  },
  // The event of the opt-in is skipped (OQ11 = a).
  optIn: () => client!.opt_in_capturing({ captureEventName: false }),
  optOut: () => client!.opt_out_capturing(),
  consent: (): Consent => client!.get_explicit_consent_status()
};

export const analytics = createAnalytics({
  // `location` exists only in the browser. The page prerenders on a server with no `location`, and `init` is not
  // called there: the empty origin keeps the gate closed.
  origin: typeof location === 'undefined' ? '' : location.origin,
  production: ORIGIN,
  transport,
  context: () => ({ $current_url: location.href, $pathname: location.pathname })
});
