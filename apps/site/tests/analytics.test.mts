// The pure core of the analytics (site-analytics Phase 1): the gate, the consent state, the buffer and the no-throw
// rule, against a fake transport. These tests load no vendor code and no DOM.
import { describe, expect, test } from "bun:test";
import { BUFFER, createAnalytics, type Consent, type Transport } from "../src/lib/analytics-core.ts";

const PRODUCTION = "https://moveby.i7r.tech";

/// A transport that records its calls. `consent` is what the "vendor" reports after `init`. `fail` names a call that throws.
function fake(consent: Consent = "pending", fail?: "init" | "capture" | "optIn") {
  const calls: string[] = [];
  const sent: { event: string; properties: Record<string, unknown>; timestamp?: Date }[] = [];
  let current = consent;
  const transport: Transport = {
    init() {
      calls.push("init");
      if (fail === "init") throw new Error("blocked");
    },
    capture(event, properties, timestamp) {
      calls.push("capture");
      if (fail === "capture") throw new Error("blocked");
      sent.push({ event, properties, timestamp });
    },
    optIn() {
      calls.push("optIn");
      if (fail === "optIn") throw new Error("blocked");
      current = "granted";
    },
    optOut() {
      calls.push("optOut");
      current = "denied";
    },
    consent: () => current,
  };
  return { transport, calls, sent };
}

const make = (transport: Transport, origin = PRODUCTION, context?: () => Record<string, unknown>) =>
  createAnalytics({ origin, production: PRODUCTION, transport, context });
const names = (sent: { event: string }[]) => sent.map((entry) => entry.event);

describe("analytics", () => {
  test("no init off the production origin", async () => {
    for (const origin of ["http://127.0.0.1:4173", "https://moveby-git-x.vercel.app", ""]) {
      const { transport, calls } = fake();
      const analytics = make(transport, origin);
      expect(await analytics.init()).toBe("off");
      analytics.capture({ event: "x" });
      analytics.pageview();
      expect(analytics.accept()).toBe("off");
      expect(analytics.reject()).toBe("off");
      expect({ origin, calls }).toEqual({ origin, calls: [] });
    }
    // The same call on the production origin calls `init` once, even if it is called twice.
    const { transport, calls } = fake();
    const analytics = make(transport);
    await Promise.all([analytics.init(), analytics.init()]);
    await analytics.init();
    expect(calls).toEqual(["init"]);
  });

  test("no capture while undecided", async () => {
    const { transport, sent } = fake("pending");
    const analytics = make(transport);
    analytics.capture({ event: "before-init" });
    expect(await analytics.init()).toBe("pending");
    analytics.capture({ event: "after-init" });
    analytics.pageview();
    expect(sent).toEqual([]);
    expect(analytics.status()).toBe("pending");
  });

  test("accept calls opt_in_capturing, reject calls opt_out_capturing", async () => {
    for (const [choice, call, status] of [
      ["accept", "optIn", "granted"],
      ["reject", "optOut", "denied"],
    ] as const) {
      const { transport, calls, sent } = fake("pending");
      const analytics = make(transport);
      await analytics.init();
      expect(analytics[choice]()).toBe(status);
      expect(calls.filter((name) => name === call)).toEqual([call]);
      expect(calls.filter((name) => name === (call === "optIn" ? "optOut" : "optIn"))).toEqual([]);
      analytics.capture({ event: "after", properties: { a: 1 } });
      expect(sent.map((entry) => [entry.event, entry.properties, entry.timestamp])).toEqual([["after", { a: 1 }, undefined]]);
    }
  });

  test("a returning visitor sends at once, and can change the choice", async () => {
    const { transport, calls, sent } = fake("granted");
    const analytics = make(transport);
    analytics.capture({ event: "early" });
    expect(await analytics.init()).toBe("granted");
    // The event that arrived before `init` is sent: the choice was already made.
    expect(names(sent)).toEqual(["early"]);
    expect(analytics.reject()).toBe("denied");
    expect(analytics.accept()).toBe("granted");
    expect(calls.filter((name) => name !== "capture")).toEqual(["init", "optOut", "optIn"]);
  });

  test("the buffer replays in order, at most 16", async () => {
    expect(BUFFER).toBe(16);
    const { transport, sent } = fake("pending");
    const analytics = make(transport);
    // Some events arrive before `init` finishes, the others after. All wait for the choice.
    for (let at = 0; at < 8; at++) analytics.capture({ event: `e${at}` });
    await analytics.init();
    for (let at = 8; at < 20; at++) analytics.capture({ event: `e${at}` });
    expect(sent).toEqual([]);
    analytics.accept();
    expect(names(sent)).toEqual(Array.from({ length: 16 }, (_, at) => `e${at}`));
    // A replayed event carries the time it happened. A later event carries none.
    expect(sent.every((entry) => entry.timestamp instanceof Date)).toBe(true);
    analytics.capture({ event: "live" });
    expect(sent.at(-1)).toMatchObject({ event: "live", timestamp: undefined });
    // The buffer is empty after the replay: a second choice replays nothing.
    analytics.reject();
    expect(sent.length).toBe(17);
  });

  test("a buffered event keeps the context of the moment it arrived", async () => {
    const { transport, sent } = fake("pending");
    let page = "/a/";
    const analytics = make(transport, PRODUCTION, () => ({ $pathname: page }));
    await analytics.init();
    analytics.pageview();
    page = "/b/";
    analytics.capture({ event: "later", properties: { x: 1 } });
    analytics.reject();
    expect(sent.map((entry) => [entry.event, entry.properties])).toEqual([
      ["$pageview", { $pathname: "/a/" }],
      ["later", { $pathname: "/b/", x: 1 }],
    ]);
  });

  test("a failed init drops the buffer and every later capture", async () => {
    const { transport, calls } = fake("pending", "init");
    const analytics = make(transport);
    analytics.capture({ event: "buffered" });
    expect(await analytics.init()).toBe("off");
    expect(() => {
      analytics.capture({ event: "later" });
      analytics.pageview();
      analytics.accept();
      analytics.reject();
    }).not.toThrow();
    expect(analytics.status()).toBe("off");
    expect(calls).toEqual(["init"]);
  });

  test("a failing transport never throws, and turns analytics off", async () => {
    const capture = fake("granted", "capture");
    const first = make(capture.transport);
    await first.init();
    expect(() => first.capture({ event: "x" })).not.toThrow();
    expect(first.status()).toBe("off");
    first.capture({ event: "y" });
    expect(capture.calls.filter((name) => name === "capture").length).toBe(1);

    const optIn = fake("pending", "optIn");
    const second = make(optIn.transport);
    await second.init();
    second.capture({ event: "waiting" });
    expect(() => second.accept()).not.toThrow();
    expect(second.status()).toBe("off");
    expect(optIn.sent).toEqual([]);
  });
});
