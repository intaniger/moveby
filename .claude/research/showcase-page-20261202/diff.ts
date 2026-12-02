import { compileSource, init, toWasm, loadWasm } from '/Users/intaniger/works/ride/src/index.ts';
import { readFileSync } from 'fs';
import { resolve as r, dirname } from 'path';
export async function build(file: string) {
  const res = await compileSource(readFileSync(file, 'utf8'), 'file://' + file, { resolve: (p: string, imp: string) => readFileSync(r(dirname(imp.replace('file://', '')), p), 'utf8') });
  if (!res.ok) throw new Error(JSON.stringify(res.errors));
  return res;
}
const S = '/Users/intaniger/works/ride/experiments/beats-corpus/scenes/';
const files = process.argv.slice(2);
for (const f of files) {
  const res = await build(f);
  const w = toWasm(res.bytecode);
  if (!w.ok) { console.log(f.split('/').pop(), 'toWasm REFUSED', w.diagnostic.message); continue; }
  const using = res.manifest.using.includes('anchor') ? { anchor: 0 } : {};
  const a = init(res.bytecode, using), b = loadWasm(w.bytes).init(using);
  let frames = 0, leaves = 0, mism = 0, first = '';
  // a ride: position 0→420 m at 12 m/s, 60 fps
  for (let i = 0; i <= 2100; i++) {
    const st = { position: -30 + i * 0.2, time: i / 60 };
    const fa = a.draw(st), fb = b.draw(st);
    frames++;
    for (const k of Object.keys(fa)) {
      const va = fa[k], vb = fb[k];
      const pairs = typeof va === 'number' ? [[k, va, vb]] : Object.keys(va).filter(p => typeof va[p] === 'number').map(p => [k + '.' + p, va[p], vb[p]]);
      for (const [n, x, y] of pairs) { leaves++; if (!Object.is(x, y)) { mism++; if (!first) first = `${n} @${st.position}: ${x} vs ${y}`; } }
    }
  }
  console.log(f.split('/').pop(), `wasm ${w.bytes.length}B, frames ${frames}, leaves ${leaves}, mismatches ${mism}`, first);
}
