<script lang="ts">
  // The playground (docs-site Phase 3): a prebuilt track drawn with createScene. The reader picks a variant,
  // changes the scene's dynamic inputs, and changes the layer list. It runs in the browser only: the
  // package loads in onMount, and the page prerenders as an empty frame.
  import { onMount, untrack } from 'svelte';
  import { LAYERS, VARIANTS, type LayerName, type Variant } from './variants';

  let { variant: first = VARIANTS[0]!.id, compact = false }: { variant?: string; compact?: boolean } = $props();

  type Moveby = typeof import('@i7r.tech/moveby');
  type Scene = import('@i7r.tech/moveby').Scene<Record<string, number>>;
  type Track = import('@i7r.tech/moveby').Track;

  // The prop names the variant to start with. Later the reader's pick owns the value.
  let variantId = $state(untrack(() => first));
  const variant = $derived(VARIANTS.find((entry) => entry.id === variantId)!);
  let enabled = $state<Record<LayerName, boolean>>({
    backdrop: true,
    road: true,
    field: true,
    sky: true,
    scenery: true,
    text: true
  });
  let values = $state<Record<string, number>>({});
  let playing = $state(true);
  let status = $state<'loading' | 'ready' | 'failed'>('loading');
  /// True while a toggle builds its scene.
  let busy = $state(false);
  let fault = $state<{ code: string; message: string } | null>(null);
  let trackLength = $state(0);
  let seconds = $state(0);

  let host: HTMLDivElement;
  let moveby: Moveby;
  let track: Track | undefined;
  let scene: Scene | undefined;
  let canvas: HTMLCanvasElement | undefined;
  /// The one record that every frame passes to `scene.draw`. It is made once per scene and written in place.
  let frameInput: Record<string, number> = {};
  let names: string[] = [];
  let clock = 0;
  let last = 0;
  let frameRequest = 0;

  const bytes = async (url: string) => {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: ${response.status}`);
    return new Uint8Array(await response.arrayBuffer());
  };

  function report(error: unknown) {
    if (error instanceof moveby.MovebyError) fault = { code: error.code, message: error.message };
    else fault = { code: 'PLAYGROUND', message: String(error) };
  }

  const factories = (): Record<LayerName, () => ReturnType<Moveby['road']>> => ({
    backdrop: () => moveby.backdrop({ ground: [0.35, 0.5, 0.2], sky: [0.53, 0.81, 0.98] }),
    road: () => moveby.road(),
    field: () => moveby.field({ atlas: '/fields.png' }),
    sky: () => moveby.sky(),
    scenery: () => moveby.scenery({ atlas: '/sprites.png' }),
    text: () => moveby.text({ atlas: '/glyphs.png' })
  });

  /// Free the GPU objects of a scene that the reader replaced. A scene has no dispose of its own, so the
  /// whole canvas goes: its context is released, and the element leaves the page.
  function release(old: HTMLCanvasElement | undefined) {
    if (!old) return;
    old.getContext('webgl')?.getExtension('WEBGL_lose_context')?.loseContext();
    old.remove();
  }

  /// A new scene over a loaded track, on a new canvas. A list the library refuses leaves the last scene as
  /// it was. The new scene replaces the old one only after `scene.ready`: until the atlases that it names
  /// as URLs have arrived, a frame can be refused (the field layer throws `FIELD_IMAGE_MISSING`), so no
  /// frame is drawn before then.
  async function buildScene(source: Track, list: Record<LayerName, boolean>): Promise<boolean> {
    const next = document.createElement('canvas');
    next.width = 800;
    next.height = 450;
    next.setAttribute('aria-label', 'The drawn track');
    try {
      const make = factories();
      const layers = LAYERS.filter((name) => list[name]).map((name) => make[name]());
      const created = moveby.createScene<Record<string, number>>(next, source, layers);
      await created.ready;
      host.append(next);
      release(canvas);
      canvas = next;
      scene = created;
      track = source;
      fault = null;
      return true;
    } catch (error) {
      release(next);
      report(error);
      return false;
    }
  }

  /// Load a variant's track, and draw it with every layer.
  async function select(id: string) {
    status = 'loading';
    fault = null;
    const chosen = VARIANTS.find((entry) => entry.id === id) as Variant;
    let loaded: Track;
    try {
      const [trackBytes, sceneBytes] = await Promise.all([
        bytes(`/tracks/${id}/track.bin`),
        bytes(`/tracks/${id}/scene.wasm`)
      ]);
      loaded = await moveby.loadTrack(trackBytes, sceneBytes, {
        assets: chosen.assets.map((entry) => moveby.asset(entry.name, entry))
      });
    } catch (error) {
      status = scene ? 'ready' : 'failed';
      report(error);
      return;
    }
    // A new track starts with every layer: a list that suited the last track can leave out content of this one.
    const every = { backdrop: true, road: true, field: true, sky: true, scenery: true, text: true };
    if (!(await buildScene(loaded, every))) {
      status = scene ? 'ready' : 'failed';
      return;
    }
    enabled = every;
    variantId = id;
    trackLength = loaded.engine.track_length();
    names = chosen.inputs.map((input) => input.name);
    const next: Record<string, number> = {};
    for (const input of chosen.inputs) next[input.name] = input.kind === 'slider' ? (input.initial ?? 0) : 0;
    values = next;
    frameInput = {};
    for (const name of names) frameInput[name] = next[name]!;
    clock = 0;
    status = 'ready';
  }

  async function toggle(name: LayerName, on: boolean) {
    const wanted = { ...enabled, [name]: on };
    busy = true;
    if (await buildScene(track!, wanted)) enabled = wanted;
    busy = false;
  }

  function frame(now: number) {
    frameRequest = requestAnimationFrame(frame);
    if (!scene) return;
    if (playing) clock += (now - last) / 1000;
    last = now;
    for (let at = 0; at < names.length; at++) {
      const name = names[at]!;
      const input = variant.inputs[at]!;
      frameInput[name] = input.kind === 'clock' ? clock : values[name]!;
    }
    seconds = Math.round(clock * 10) / 10;
    try {
      scene.draw(frameInput);
    } catch (error) {
      // A frame that the library refuses stops the clock, and the reader sees why.
      playing = false;
      report(error);
    }
  }

  onMount(() => {
    let alive = true;
    (async () => {
      moveby = await import('@i7r.tech/moveby');
      if (!alive) return;
      await select(first);
      if (!alive) return;
      last = performance.now();
      frameRequest = requestAnimationFrame(frame);
    })();
    return () => {
      alive = false;
      cancelAnimationFrame(frameRequest);
      release(canvas);
    };
  });
</script>

<div class="playground" data-status={status}>
  {#if !compact}
    <div class="pg-row">
      <label>
        Track
        <select value={variantId} onchange={(event) => select(event.currentTarget.value)} disabled={status === 'loading' || busy}>
          {#each VARIANTS as entry (entry.id)}
            <option value={entry.id}>{entry.title}</option>
          {/each}
        </select>
      </label>
      <span class="pg-summary">{variant.summary}</span>
    </div>
  {/if}

  <div class="pg-stage" bind:this={host}>
    {#if status === 'loading'}<p class="pg-note">Loading the track…</p>{/if}
  </div>

  {#if fault}
    <div class="callout pitfall" role="alert" data-fault={fault.code}>
      <div class="label"><code>{fault.code}</code></div>
      <p>{fault.message}</p>
    </div>
  {/if}

  <div class="pg-controls">
    {#each variant.inputs as input (input.name)}
      {#if input.kind === 'clock'}
        <div class="pg-input">
          <span><code>{input.name}</code> {seconds.toFixed(1)} s</span>
          <button type="button" onclick={() => (playing = !playing)}>{playing ? 'Pause' : 'Run'}</button>
        </div>
      {:else}
        <label class="pg-input">
          <span><code>{input.name}</code> {(values[input.name] ?? 0).toFixed(input.kind === 'position' ? 0 : 1)}</span>
          <input
            type="range"
            name={input.name}
            min={input.kind === 'position' ? 0 : input.min}
            max={input.kind === 'position' ? trackLength : input.max}
            step={input.kind === 'position' ? 1 : input.step}
            bind:value={values[input.name]}
          />
        </label>
      {/if}
    {/each}
  </div>

  {#if !compact}
    <fieldset class="pg-layers">
      <legend>Layers</legend>
      {#each LAYERS as name (name)}
        <label>
          <input
            type="checkbox"
            name={name}
            checked={enabled[name]}
            onchange={async (event) => {
              const box = event.currentTarget;
              await toggle(name, box.checked);
              // A list the library refused: the box goes back to what the scene draws.
              box.checked = enabled[name];
            }}
            disabled={status !== 'ready' || busy}
          />
          <code>{name}()</code>
        </label>
      {/each}
    </fieldset>
  {/if}
</div>

<style>
  .playground { display: grid; gap: 12px; margin: 16px 0 24px; }
  .pg-row { display: flex; gap: 14px; align-items: center; flex-wrap: wrap; }
  .pg-summary { color: var(--muted); font-size: 14px; }
  .pg-stage { position: relative; aspect-ratio: 16 / 9; border-radius: 12px; overflow: hidden; background: var(--code-bg); border: 1px solid var(--rule); }
  .pg-stage :global(canvas) { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  .pg-note { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; color: var(--muted); }
  .pg-controls { display: grid; gap: 8px; }
  .pg-input { display: grid; grid-template-columns: 11rem minmax(0, 1fr); gap: 12px; align-items: center; font-size: 14px; }
  .pg-input input[type='range'] { width: 100%; }
  .pg-layers { border: 1px solid var(--rule); border-radius: 10px; display: flex; gap: 8px 18px; flex-wrap: wrap; padding: 8px 14px 12px; }
  .pg-layers legend { font-size: 12px; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); padding: 0 6px; }
  .pg-layers label { display: inline-flex; gap: 6px; align-items: center; }
  select, button { font: inherit; padding: 4px 10px; border-radius: 8px; border: 1px solid var(--rule); background: var(--surface); color: var(--fg); }
  button { cursor: pointer; }
</style>
