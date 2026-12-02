import { compileSource, init, toWasm, decodeHostTable } from '/Users/intaniger/works/ride/src/index.ts';
import { readFileSync, writeFileSync } from 'fs';
import { resolve as r, dirname } from 'path';
async function build(file: string) {
  const res = await compileSource(readFileSync(file, 'utf8'), 'file://' + file, { resolve: (p: string, imp: string) => readFileSync(r(dirname(imp.replace('file://', '')), p), 'utf8') });
  if (!res.ok) throw new Error(JSON.stringify(res.errors)); return res;
}
const S = '/Users/intaniger/works/ride/experiments/beats-corpus/scenes/';
const r4 = (x: number) => Math.round(x * 1000) / 1000;
// position-driven: a fresh instance per sweep, time fixed
async function sweep(file: string, obj: string, props: string[], p0: number, p1: number, n = 400, time = 0) {
  const inst = init((await build(S + file)).bytecode, { anchor: 0 });
  const out: Record<string, number[]> = { position: [] }; props.forEach(p => out[p] = []);
  for (let i = 0; i <= n; i++) { const p = p0 + (p1 - p0) * i / n; const f = inst.draw({ position: p, time }); out.position.push(r4(p)); props.forEach(k => out[k].push(r4(f[obj][k]))); }
  return out;
}
const D: any = {};
D.log1 = await sweep('18.architecture.moveby', 'log_1', ['lateral', 'elevationM'], 205, 225);
D.chaos = {}; for (const o of ['deploy_1', 'deploy_2', 'deploy_3']) D.chaos[o] = await sweep('12.chaos.moveby', o, ['lateral'], 0, 90);
D.tiger = await sweep('6.TA-duty.taDuty.moveby', 'tiger_teaching', ['s', 'elevationM'], 0, 70, 700);
D.rust = await sweep('10.languages-selection.moveby', 'rust_lang', ['s', 'lateral', 'elevationM'], 0, 75, 900);
D.light = await sweep('2.academy-objectives.moveby', 'light', ['elevationM'], 20, 50);
D.parcel = await sweep('19.impact.moveby', 'parcel_1', ['s', 'lateral', 'elevationM'], 15, 40);
D.minute = await sweep('10.languages-selection.moveby', 'minutes_hand', ['rollDeg'], 60, 320);
// time-paced: a ride at 12 m/s through 3.beat-iii, record lateral vs time
{ const inst = init((await build(S + '3.beat-iii.moveby')).bytecode, { anchor: 0 });
  const out: any = { time: [], men: [], art: [], position: [] };
  for (let i = 0; i <= 600; i++) { const t = i / 60, p = 12 * t; const f = inst.draw({ position: p, time: t }); out.time.push(r4(t)); out.position.push(r4(p)); out.men.push(r4(f.men_crossing_the_road.lateral)); out.art.push(r4(f.art_crossing_the_road.lateral)); }
  D.crossing = out; }
// ---- checks
const pk = (a: number[]) => { const m: number[] = []; for (let i = 1; i < a.length - 1; i++) if (a[i] > a[i - 1] && a[i] >= a[i + 1]) m.push(a[i]); return m; };
console.log('parcel_1 peak', Math.max(...D.parcel.elevationM));
console.log('log_1 end elev', D.log1.elevationM.at(-1), 'lat', D.log1.lateral.at(-1));
console.log('tiger peaks', pk(D.tiger.elevationM).slice(0, 12));
console.log('light peaks', pk(D.light.elevationM));
console.log('minute roll end', D.minute.rollDeg.at(-1));
console.log('chaos end', ['deploy_1','deploy_2','deploy_3'].map(o => D.chaos[o].lateral.at(-1)));
// ---- launch night: compile + host table + bytes
const ln = await build('launch-night/launch-night.moveby');
const w = toWasm(ln.bytecode); if (!w.ok) throw 0;
const mod = new WebAssembly.Module(w.bytes);
const table = decodeHostTable(new Uint8Array(WebAssembly.Module.customSections(mod, 'moveby.host')[0]));
console.log('host', table.dynamic, table.using, table.outOffset, table.leaves.length, table.objects.length);
{ const inst = init(ln.bytecode, { anchor: 0 }); const el: number[] = [];
  for (let i = 0; i <= 6000; i++) { const p = i * 0.01; el.push(inst.draw({ position: p, time: 0 }).parcel.elevationM); }
  console.log('launch parcel peaks', pk(el).map(r4)); console.log('expected', [0,1,2,3,4,5].map(n => r4(14 * 0.62 ** (2 * n)))); 
  // firework shell apex: ride
  const inst2 = init(ln.bytecode, { anchor: 0 }); let mx = 0, frame: any;
  for (let i = 0; i <= 900; i++) { const t = i / 60; const f = inst2.draw({ position: 64 + t, time: t }); mx = Math.max(mx, f['fw_a.shell'].elevationM); if (i === 150) frame = f; }
  console.log('fw_a shell max', mx, 'expected 22'); console.log('keys', Object.keys(frame).join(' '));
  console.log('spark speeds', [0,1,2,3,4,5,6,7].map(k => r4(6 + 5 * ((0.5 + 0.25 * (Math.sin(1.7 * (1 + k)) + Math.sin(4.3 * (1 + k)))) % 1 + 1) % 1)));
}
writeFileSync('data.json', JSON.stringify({ D, wasm: Buffer.from(w.bytes).toString('base64'), table: { dynamic: table.dynamic, using: table.using, outOffset: table.outOffset, leaves: table.leaves, objects: table.objects.map((o: any) => ({ name: o.name, firstLeaf: o.firstLeaf, leafCount: o.leafCount, kind: o.kind })) } }));
console.log('data.json', readFileSync('data.json').length);
{ const inst = init(ln.bytecode, { anchor: 0 }); const el: number[] = [];
  for (let i = 0; i <= 7000; i++) el.push(inst.draw({ position: i * 0.01, time: 0 }).parcel.elevationM);
  console.log('v2 parcel peaks', pk(el).map(r4), 'final', el.at(-1));
  const i3 = init(ln.bytecode, { anchor: 0 }); let f: any;
  for (let i = 0; i <= 180; i++) { const t = i / 60; f = i3.draw({ position: 65 + t, time: t }); }
  // at delta time = 2 - (65 - 65) ... the block turned on at position >= 65 (anchor+90-25) on frame 0 → delta time = 2
  const tb = Math.sqrt(22 / 4.9), bt = 3 - tb;
  console.log('spark speeds from module', [0,1,2,3,4,5,6,7].map(k => { const sp = f['fw_a.spark_' + k]; const c = Math.cos(k * Math.PI / 4), s_ = Math.sin(k * Math.PI / 4);
    return r4(Math.abs(c) > 0.5 ? (sp.lateral + 16) / (c * bt) : (sp.elevationM - 22 + 4.9 * bt * bt) / (s_ * bt)); }));
  // rewind proof: pure outputs after any history equal a fresh draw; delta outputs do not
  const hist = init(ln.bytecode, { anchor: 0 }); for (let i = 0; i < 3000; i++) hist.draw({ position: i * 0.05, time: i / 60 });
  const back = hist.draw({ position: 30, time: 1 }), fresh = init(ln.bytecode, { anchor: 0 }).draw({ position: 30, time: 1 });
  console.log('rewind parcel same', JSON.stringify(back.parcel) === JSON.stringify(fresh.parcel), 'comet same', JSON.stringify(back.comet) === JSON.stringify(fresh.comet));
  const h2 = init(ln.bytecode, { anchor: 0 }); for (let i = 0; i < 3000; i++) h2.draw({ position: i * 0.05, time: i / 60 });
  const late = h2.draw({ position: 70, time: 52 }), fr2 = init(ln.bytecode, { anchor: 0 }).draw({ position: 70, time: 52 });
  console.log('fw_a after history elev', late['fw_a.shell'].elevationM, 'fresh', fr2['fw_a.shell'].elevationM, 'snapshots', JSON.stringify(h2.snapshots()));
}
