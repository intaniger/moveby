// Raw `.glsl` imports resolve to their source as a string — webpack `asset/source` (app runtime,
// next.config.js) and bun's `text` loader (tests, bunfig.toml). This ambient declaration types them.
declare module "*.glsl" {
  const source: string;
  export default source;
}
