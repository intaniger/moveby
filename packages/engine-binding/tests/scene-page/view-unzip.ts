// The viewer page holds its two modules gzipped, as base64 text. This file has no top-level `await`, so
// the engine's loader and the page can both import it.

/// The bytes of a gzipped, base64 file. The buffer is its own: the scene's load takes no view.
export async function unzip(base64: string): Promise<Uint8Array<ArrayBuffer>> {
  const packed = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
  const stream = new Blob([packed]).stream().pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}
