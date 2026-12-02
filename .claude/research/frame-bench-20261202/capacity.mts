// Per scene: each pass's store capacity (max_*_draw_bytes) against the bytes one frame uploads, over a whole ride.
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
const ROOT = "/Users/intaniger/works/moveby";
const SITE = join(ROOT, "apps/site");
const moveby: any = await import(join(SITE, "node_modules/@i7r.tech/moveby/dist/index.js"));
const variants: any[] = [];
const walk = (d: string) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) walk(p); else if (e.name === "variant.json") { const id = dirname(p).split("/").pop()!; if (existsSync(join(SITE, "build/tracks", id, "track.bin"))) variants.push({ id, ...JSON.parse(readFileSync(p, "utf8")) }); } } };
walk(join(SITE, "samples"));
const passes = [["road", "max_draw_bytes", "fill_and_view"], ["field", "max_field_draw_bytes", "fill_field_and_view"], ["scenery", "max_scenery_draw_bytes", "fill_scenery_and_view"], ["text", "max_text_draw_bytes", "fill_text_and_view"]];
for (const v of variants.sort((a, b) => a.id.localeCompare(b.id))) {
  const track = await moveby.loadTrack(new Uint8Array(readFileSync(join(SITE, "build/tracks", v.id, "track.bin"))), new Uint8Array(readFileSync(join(SITE, "build/tracks", v.id, "scene.wasm"))), { assets: v.assets.map((e: any) => moveby.asset(e.name, e)) });
  const e = track.engine; const L = e.track_length(); const n = 3000;
  const used: Record<string, number[]> = {};
  const input: any = {};
  for (let i = 0; i < n; i++) {
    for (const inp of v.inputs) input[inp.name] = inp.kind === "position" ? (i / n) * L : inp.kind === "clock" ? i / 120 : inp.initial ?? 0;
    track.draw(input);
    for (const [name, , fill] of passes) { if (typeof e[fill] !== "function") continue; (used[name] ??= []).push(e[fill]().length * 4); }
  }
  const row = passes.map(([name, max]) => { const u = (used[name] ?? []).sort((a, b) => a - b); const cap = typeof e[max] === "function" ? e[max]() : NaN; return `${name} cap ${cap} B, used p50 ${u[u.length >> 1]} max ${u[u.length - 1]} B`; });
  console.log(v.id.padEnd(15), row.join(" | "));
}
