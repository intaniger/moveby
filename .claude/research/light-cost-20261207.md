# The cost of the light, per frame (2026-12-07)

`light-sources` Phase 5. One scene, four ways: `launch-night` unlit, then lit with 0, 1 and 8 lamps. Each lamp
rides ahead of the camera, so all of them are in view in every frame. They show no halo.

Workspace build of `packages/moveby`, Chrome, Apple M1 Max, AC power, canvas 1280 × 720, 120 Hz. 5 launches ×
2 000 frames per row. Times in ms. `paired` is the CPU time plus the GPU time of the same frame.

| Scene | Measure | mean | p50 | p95 | p99 | max | > 8.33 ms |
|---|---|---:|---:|---:|---:|---:|---:|
| unlit | cpu | 0.265 | 0.275 | 0.430 | 0.575 | 1.540 | 0 |
| unlit | gpu | 0.255 | 0.246 | 0.356 | 0.577 | 2.104 | 0 |
| unlit | paired | 0.520 | 0.520 | 0.730 | 1.014 | 2.509 | 0 |
| lit, 0 lights | cpu | 0.268 | 0.275 | 0.465 | 0.625 | 1.700 | 0 |
| lit, 0 lights | gpu | 0.257 | 0.248 | 0.355 | 0.633 | 2.128 | 0 |
| lit, 0 lights | paired | 0.525 | 0.523 | 0.755 | 1.104 | 2.268 | 0 |
| lit, 1 light | cpu | 0.271 | 0.280 | 0.465 | 0.600 | 6.010 | 0 |
| lit, 1 light | gpu | 0.254 | 0.246 | 0.356 | 0.602 | 2.298 | 0 |
| lit, 1 light | paired | 0.524 | 0.528 | 0.753 | 1.006 | 6.262 | 0 |
| lit, 8 lights | cpu | 0.287 | 0.290 | 0.485 | 0.660 | 1.985 | 0 |
| lit, 8 lights | gpu | 0.333 | 0.326 | 0.437 | 0.752 | 2.245 | 0 |
| lit, 8 lights | paired | 0.620 | 0.617 | 0.862 | 1.193 | 2.625 | 0 |

- **The gate holds.** `paired` p99 with 8 lights is 1.193 ms. The limit is 8.33 ms.
- **The light loop costs 0.078 ms of GPU at p50 for 8 lights** (0.326 − 0.248, lit with 8 against lit with 0).
- **Halos.** An earlier run of the same day gave each lamp a halo of 2 m. Its `paired` p99 with 8 lights was
  1.564 ms, and its GPU p50 was 0.327 ms. So 8 small halos cost nothing that this bench resolves at p50. The p99
  of all four scenes was higher in that run, the unlit one too, so the two p99 values do not compare.
- **The ambient colour alone costs no GPU time that this bench resolves** (0.248 against 0.246 at p50).
- **Allocation.** The `--alloc` forbid list exits 0 on the lit scene (8 lamps, with halos): 1 235 B per frame sampled, against 1 264 B
  unlit. The glow pass adds its one view. The two lit clears pass computed numbers, which V8 boxes until it
  optimises the function (about 110 to 125 B each in this 700-frame sample).

Not measured: a phone, and a device with no `highp` in the fragment stage.

```
bun .claude/research/frame-bench-20261202/bench.mts --lit --pkg packages/moveby --passes cpu,gpu --launches 5 --frames 2000 --warm 200 --out light-20261207
```
