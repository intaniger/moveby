import { loadTrack, MovebyError } from "@i7r.tech/moveby";

const bytes = async (url: string) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const trackBytes = await bytes("/track.bin");
const sceneBytes = await bytes("/scene.wasm");

try {
  // A track file cut short: a file can come from anywhere, so loadTrack checks it again.
  await loadTrack(trackBytes.slice(0, 20), sceneBytes);
} catch (error) {
  if (error instanceof MovebyError) {
    console.log(error.code); // a stable code, for your program
    console.log(error.message); // a readable text, for a person
  }
}
