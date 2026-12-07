// The share cards of the site (Open Graph and X): one 1200 × 630 JPEG per page, written to `static/og/`. Each card is
// the page's headline from `src/lib/meta.ts`, beside a frame that the library itself drew from the BUILT site,
// or beside a cover image from `static/` (shown from its left edge, at full brightness).
// The cards are committed files. Run this after a change to a card's text or frame, or to the look of a track:
//
//   bun run --cwd apps/site build && bun run --cwd apps/site og && bun run --cwd apps/site build
//
// (The second build copies the new cards into `build/`, which the tests read.) Name routes to draw only their cards:
// `bun run --cwd apps/site og / /playground/`. Chrome is the one this machine has;
// set CHROME_PATH to use another. It holds its own small DevTools client: `check.mts` runs its checks on import.
// A preview service caches a card by its URL: a card redrawn under the same file name does not refresh a preview that
// was already crawled. Give a changed card a new file name in `meta.ts` once the site is live.
import { existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { CARD, META, ORIGIN, type Frame, type PageMeta } from "../src/lib/meta.ts";
import { SITE } from "./samples.mts";

const BUILD = join(SITE, "build");
const OUT = join(SITE, "static/og");
const CHROME = process.env.CHROME_PATH ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const PORT = 9336;
/// A frame is drawn at twice the CSS size, so it stays sharp when the card scales it.
const FRAME_SCALE = 2;

if (!existsSync(join(BUILD, "playground/index.html"))) {
  throw new Error('apps/site/build/ is missing: run "bun run --cwd apps/site build" first');
}
mkdirSync(OUT, { recursive: true });

// ── The built site, and the frames as they are drawn ───────────────────────────

const frames = new Map<string, Uint8Array>();
const server = Bun.serve({
  hostname: "127.0.0.1",
  port: 0,
  fetch(request) {
    const path = decodeURIComponent(new URL(request.url).pathname);
    if (path.startsWith("/__frame/")) {
      const frame = frames.get(path.slice("/__frame/".length));
      const type = path.endsWith(".png") ? "image/png" : "image/jpeg";
      return frame ? new Response(frame, { headers: { "content-type": type } }) : new Response("no frame", { status: 404 });
    }
    if (path === "/__card") return new Response(cardHtml, { headers: { "content-type": "text/html; charset=utf-8" } });
    const file = join(BUILD, path.endsWith("/") ? `${path}index.html` : path);
    if (!file.startsWith(BUILD) || !existsSync(file)) return new Response("not found", { status: 404 });
    return new Response(Bun.file(file));
  },
});
const base = `http://127.0.0.1:${server.port}`;
let cardHtml = "";

// ── One headless Chrome, over the DevTools protocol ────────────────────────────

const profile = mkdtempSync(join(tmpdir(), "moveby-site-og-"));
const chrome = Bun.spawn(
  [CHROME, "--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, "--no-first-run",
    "--no-default-browser-check", "--hide-scrollbars", "about:blank"],
  { stdout: "ignore", stderr: "ignore" },
);
let socketUrl = "";
for (let attempt = 0; attempt < 100 && !socketUrl; attempt++) {
  await Bun.sleep(200);
  const list = await fetch(`http://127.0.0.1:${PORT}/json/list`)
    .then((response) => response.json() as Promise<{ type: string; webSocketDebuggerUrl?: string }[]>)
    .catch(() => []);
  socketUrl = list.find((target) => target.type === "page")?.webSocketDebuggerUrl ?? "";
}
if (!socketUrl) throw new Error("the Chrome instance opened no DevTools page");
const socket = new WebSocket(socketUrl);
await new Promise<void>((resolve, reject) => {
  socket.addEventListener("open", () => resolve(), { once: true });
  socket.addEventListener("error", () => reject(new Error("no DevTools connection")), { once: true });
});
let next = 0;
const waiting = new Map<number, (reply: { result?: any; error?: { message: string } }) => void>();
socket.addEventListener("message", (event) => {
  const message = JSON.parse(String(event.data));
  if (message.id === undefined) return;
  waiting.get(message.id)?.(message);
  waiting.delete(message.id);
});
const send = (method: string, params: object = {}) =>
  new Promise<any>((resolve, reject) => {
    const id = ++next;
    waiting.set(id, (reply) => (reply.error ? reject(new Error(`${method}: ${reply.error.message}`)) : resolve(reply.result)));
    socket.send(JSON.stringify({ id, method, params }));
  });
async function evaluate<T>(expression: string): Promise<T> {
  const reply = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (reply.exceptionDetails) throw new Error(`in the page: ${reply.exceptionDetails.exception?.description ?? reply.exceptionDetails.text}`);
  return reply.result.value as T;
}
async function until(what: string, expression: string): Promise<void> {
  for (let attempt = 0; attempt < 150; attempt++) {
    if (await evaluate<boolean>(expression)) return;
    await Bun.sleep(100);
  }
  throw new Error(`timed out waiting for ${what}`);
}
await send("Page.enable");

// ── A frame: the track at one position, drawn by the library ───────────────────

const READY = `document.querySelector('.playground')?.dataset.status === 'ready'`;
const setPosition = (value: number) => `(() => {
  const input = document.querySelector('input[type=range][name=position]');
  input.value = String(${value});
  input.dispatchEvent(new Event('input', { bubbles: true }));
})()`;

async function drawFrame(frame: Frame): Promise<Uint8Array> {
  await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 900, deviceScaleFactor: FRAME_SCALE, mobile: false });
  await send("Page.navigate", { url: `${base}/playground/` });
  await until("the playground to load", READY);
  await evaluate(`(() => {
    const select = document.querySelector('.playground select');
    select.value = ${JSON.stringify(frame.variant)};
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await until(`${frame.variant} to load`, `${READY} && document.querySelector('.playground select').value === ${JSON.stringify(frame.variant)}`);
  // A running clock moves the picture while the position steps: stop it. It stops at whatever time it reached, so a
  // card whose frame moves with `time` can differ from run to run. Of the frames in `meta.ts`, two cards show
  // an object that reads `time`: the showcase card, with Launch Night's comet (a few pixels near the horizon), and the
  // lighting card, with the searchlight of Night ride (its beam may light the ground at the left of the road, or not).
  // (Switchbacks' bush reads it too, and is behind the camera at 193 m and 424 m.)
  await evaluate(`(() => { const button = document.querySelector('.pg-controls button'); if (button?.textContent.trim() === 'Pause') button.click(); })()`);
  // Drive to the position in steps of 1 m, from 15 m before it: a block on `delta position` starts as it does for a reader.
  for (let position = Math.max(0, frame.at - 15); position <= frame.at; position++) {
    await evaluate(setPosition(position));
    await Bun.sleep(40);
  }
  await Bun.sleep(400);
  const box = await evaluate<{ x: number; y: number; width: number; height: number }>(`(() => {
    const canvas = document.querySelector('.pg-stage canvas');
    canvas.scrollIntoView({ block: 'center', behavior: 'instant' });
    const rect = canvas.getBoundingClientRect();
    return { x: rect.x + scrollX, y: rect.y + scrollY, width: rect.width, height: rect.height };
  })()`);
  const shot = await send("Page.captureScreenshot", { format: "png", clip: { ...box, scale: 1 }, captureBeyondViewport: true });
  return Buffer.from(shot.data, "base64");
}

// ── The card ───────────────────────────────────────────────────────────────────

const escape = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/// The card's page: the site's dark colours (`site.css`), the brand mark of the top bar, and the text on the left. The
/// picture stands on the right. A frame fades into the background and shows its right part. A cover keeps its left
/// part, with only a short fade at its edge, so its content stays bright.
function card(meta: PageMeta, picture: string, cover: boolean): string {
  const host = new URL(ORIGIN).host;
  const eyebrow = `<div class="eyebrow">${escape(meta.card.eyebrow)}</div>`;
  return `<!doctype html><html><head><meta charset="utf-8"><style>
  * { box-sizing: border-box; margin: 0; }
  html, body { width: ${CARD.width}px; height: ${CARD.height}px; overflow: hidden; background: #121715; }
  body { position: relative; color: #e3ebe7; font-family: "Space Grotesk", "Segoe UI", system-ui, -apple-system, sans-serif; }
  .frame { position: absolute; top: 0; right: 0; width: ${cover ? 600 : 680}px; height: 100%; }
  .frame img { width: 100%; height: 100%; object-fit: cover; object-position: ${cover ? "0% 50%" : "78% 50%"}; display: block; }
  .frame::after { content: ""; position: absolute; inset: 0; background: linear-gradient(90deg, #121715 0%, ${cover ? "rgba(18,23,21,0) 8%" : "#121715 12%, rgba(18,23,21,0) 34%"}); }
  .text { position: absolute; left: 64px; top: 56px; bottom: 56px; width: 540px; display: flex; flex-direction: column; }
  .brand { display: flex; align-items: center; gap: 12px; font-size: 26px; font-weight: 600; letter-spacing: -0.005em; line-height: 1; }
  .brand svg { width: 12px; height: 28px; color: #e3ebe7; }
  .eyebrow { margin-top: ${meta.card.eyebrowBelow ? 28 : 44}px; font: 500 24px ui-monospace, "SF Mono", Menlo, monospace; color: #6cc4a4; }
  h1 { margin-top: ${meta.card.eyebrowBelow ? 48 : 18}px; font-size: ${meta.card.headline.length > 40 ? (cover ? 54 : 58) : 66}px; line-height: 1.05; font-weight: 700; letter-spacing: -0.025em; }
  .host { margin-top: auto; font-size: 22px; color: #9aa8a1; }
  </style></head><body>
  <div class="frame"><img src="/__frame/${picture}" alt=""></div>
  <div class="text">
    <div class="brand"><svg viewBox="8.2 1.5 9.6 23" aria-hidden="true"><path d="M9 24 L12 2 L14 2 L17 24 Z" fill="currentColor" opacity="0.9"/><path d="M13 5 L13 8 M13 11.5 L13 15 M13 18.5 L13 22.5" stroke="#e8b759" stroke-width="1.4" fill="none"/></svg>@i7r.tech/moveby</div>
    ${meta.card.eyebrowBelow ? "" : eyebrow}
    <h1>${escape(meta.card.headline)}</h1>
    ${meta.card.eyebrowBelow ? eyebrow : ""}
    <div class="host">${escape(host)}</div>
  </div>
  </body></html>`;
}

try {
  const only = process.argv.slice(2);
  for (const route of only) if (!META[route]) throw new Error(`${route} has no entry in src/lib/meta.ts`);
  for (const [route, meta] of Object.entries(META)) {
    if (only.length > 0 && !only.includes(route)) continue;
    const picture = meta.card.picture;
    const cover = "cover" in picture;
    const id = cover ? picture.cover : `${picture.variant}-${picture.at}.png`;
    if (!frames.has(id)) frames.set(id, cover ? await Bun.file(join(SITE, "static", picture.cover)).bytes() : await drawFrame(picture));
    cardHtml = card(meta, id, cover);
    await send("Emulation.setDeviceMetricsOverride", { width: CARD.width, height: CARD.height, deviceScaleFactor: 1, mobile: false });
    await send("Page.navigate", { url: `${base}/__card` });
    await until(`the card of ${route}`, `document.readyState === 'complete' && [...document.images].every((image) => image.complete && image.naturalWidth > 0)`);
    await Bun.sleep(300);
    const shot = await send("Page.captureScreenshot", { format: "jpeg", quality: 86, clip: { x: 0, y: 0, ...CARD, scale: 1 } });
    await Bun.write(join(OUT, meta.card.file), Buffer.from(shot.data, "base64"));
    console.log(`og: ${route} → static/og/${meta.card.file}`);
  }
} finally {
  socket.close();
  chrome.kill();
  server.stop();
  await chrome.exited;
  rmSync(profile, { recursive: true, force: true });
}
