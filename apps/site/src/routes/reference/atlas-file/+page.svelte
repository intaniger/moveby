<script lang="ts">
  import PropertyTables from '$lib/PropertyTables.svelte';
  import Sample from '$lib/Sample.svelte';

  let { data } = $props();
</script>

<article class="wide">
  <div class="eyebrow">Reference</div>
  <h1>The atlas file and the font</h1>
  <p class="intro">
    <code>atlas.json</code> says how your images are cut: the grid of the sprite sheet, the grid of the field tiles, and
    the font of the signs. The tables list every key of its schema, and of the font file it names. The site reads them
    from the schema files when it builds.
  </p>
  <h2 id="atlas"><a class="anchor" href="#atlas">atlas.json</a></h2>
  <p>{data.atlasDescription}</p>
  <Sample path="quick-start/atlas.json" name="atlas.json" />
  <PropertyTables scope="atlas" tables={data.atlasTables} />
  <h2 id="font"><a class="anchor" href="#font">The font file</a></h2>
  <p>{data.fontDescription}</p>

  <h3 id="making-font"><a class="anchor" href="#making-font">Making the font file</a></h3>
  <p>
    A font is two files: a <em class="term">glyph sheet</em>, which is one image with every letter on it, and the font
    file, which is a BMFont description in JSON form. <code>common</code> holds the size of the sheet and of a line, and
    <code>chars</code> holds one entry for each glyph. This is the start of the Quick Start's font file:
  </p>
  <Sample path="quick-start/kenpixel_square_fnt.json" name="kenpixel_square_fnt.json" lines={[1, 33]} />
  <p>The file and its sheet must follow these rules:</p>
  <ul>
    <li>The font has one page: one glyph sheet.</li>
    <li>
      <code>scaleW</code> and <code>scaleH</code>, the sides of the sheet, are powers of two, such as 256 or 512. Each
      glyph's <code>x</code>, <code>y</code>, <code>width</code> and <code>height</code> are whole pixels. If not,
      <code>moveby build</code> stops with <code>WIRE_GLYPH_METRIC</code>.
    </li>
    <li>
      Every glyph has a rectangle with a width and a height above 0, the space too. <code>moveby build</code> does not
      check this: <code>loadTrack</code> refuses the track with <code>TEXT_GLYPH</code>.
    </li>
    <li>
      The image that you give <code>text(&#123; atlas &#125;)</code> has power-of-two sides, or the page gets
      <code>TEXT_IMAGE_SIZE</code>.
    </li>
    <li>
      moveby reads only the alpha channel of the sheet. Draw white letters on a transparent background: the scene gives
      each sign its colour.
    </li>
    <li>A sign's <code>height</code> is the height of one line, so <code>lineHeight</code> sets how big its letters look.</li>
  </ul>
  <p>
    The signs on this site use <code>kenpixel_square</code>, a face from the Kenney Fonts pack by Kenney
    (www.kenney.nl), released under CC0 1.0. It draws each small letter as a capital.
  </p>

  <h3>The keys of the font file</h3>
  <PropertyTables scope="font" tables={data.fontTables} />
</article>
