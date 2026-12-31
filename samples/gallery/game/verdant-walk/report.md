# Verdant Reach measurements

## Walking and wildlife checks

On 2026-12-29 the 0.4.24 development build ran the 396-tick `walk`
and 785-tick `shoreline` replays with seed 73. On the latter route the
player stopped at X 0.24 on the west shore, then reached the bridge at
Z −8. The handrails stopped the player at Z −8.48 and −7.52. The player
crossed to X 10.04 and stepped down about 12 cm onto the east bank.
The falls started without interaction. Their spatial gain rose from
0.062 at the entrance to 0.330 near midspan.

The [browser probe](../../../../tools/test-verdant.mjs) ran in Chrome at
1280 × 720 on WebGPU and WebGL2. Each backend matched all 21 native
snapshots across both routes, including the final cooked asset counts.
The probe checks foliage, trail shadows, moving water and the Web Audio nodes for the falls, bees and wings. The walking check records the gain targets sent to active waterfall voices so it can verify increases even when a slow frame skips over the smoothed gain peak. Close views
show the stones under the water and bees at the hive. The native render
check covers three frames with no warmup. These are functional checks.
Speaker playback, phone testing and a new performance profile remain open.

## Cost of the natural materials and wildlife

On 2026-12-29 the version with photographed materials, a refracting lake, birds and bees was compared with the one before it, engine 0.4.19 at `b2ca636`. Both ran the `walk` scenario from the debug CLI and its release module runner at 1280 × 720 on the advanced tier, on Linux with Mesa's software Vulkan driver. Memory and triangle counts do not depend on the driver.

| Peak | Limit | Meadow before | Meadow now | Pilot before | Pilot now |
| --- | ---: | ---: | ---: | ---: | ---: |
| GPU assets | 64 MiB | 51.5 MiB | 55.7 MiB | **65.9 MiB** | 63.8 MiB |
| CPU assets | 64 MiB | 46.4 MiB | 54.3 MiB | 46.5 MiB | 54.3 MiB |
| Render targets | 64 MiB | 21.3 MiB | 36.2 MiB | 53.2 MiB | 60.2 MiB |
| Triangles, all passes | | 544,209 | 1,748,609 | 1,950,950 | 4,719,273 |

The pilot is back under its GPU limit with 0.2 MiB to spare. The render targets of the meadow grew because it now uses HDR and the lake reads a copy of the image. The triangles are mostly leaf sprays, drawn in the main, shadow and reflected views.

On the software driver, the median time to draw a frame rose from 489 to 807 ms in the meadow and from 1,051 to 1,441 ms in the pilot. These numbers only show the direction. Frame times on a real GPU, and on phones, have not been measured for this version. The Metal results below belong to the earlier art.

The browser probe passed in Chrome on WebGL2 with software rendering. On WebGPU the software adapter left the canvas empty, in this scene and in one that did not change, so WebGPU still needs a run on a real GPU. Nobody has listened to the new sounds through speakers yet.

## Earlier measurements

Recorded before this sample moved into the gallery, when it was a separate
project. Package sizes, revisions and tick counts refer to that project.

Measured on 2026-12-16 at project revision `09981c6496101fba66c752d60f58d358bfebf4b60dc8d017a79269b02f0025bb`. The engine workspace lacked Git metadata at measurement time. These are local development measurements.

## Browser package

The 396-tick walk passed eight assertions, including acquisition of the overlook target, the interaction and the sound event. Chrome WebGPU and WebGL2 ran the same 1280 × 720 export. The [browser probe](../../../../tools/test-verdant.mjs) checks atlas dimensions, leaf UV bounds, cloud and trail shadow contrast, surface variation, animated water pixels and page errors. It sends movement and pointer input. Camera motion and physical audio playback require separate observation.

| Measurement | Result |
| --- | ---: |
| Cooked assets | 28,839,746 bytes |
| Browser Wasm | 8,577,099 bytes |
| Complete browser directory | 38,945,206 bytes |
| Development itch.io ZIP | 19,198,945 bytes |
| PNG atlas | 3072 × 2048 RGBA |
| Leaf cards per foreground tree | 2,025 |

The local ZIP passed CRC, path, count and size checks. All 25 entries matched the browser build byte for byte. Hosting inside itch.io remains unverified. Local captures show Metal, WebGPU and WebGL2.

## Browser decoding

On 2026-12-16 the [decoder probe](../../../../tools/test-decode.mjs) ran against an extracted development ZIP built from the same project revision with local engine changes on `a5854242321f`. The archive had 26 entries, 19,218,011 bytes compressed and 39,019,359 bytes expanded. Its SHA-256 was `f4ee0beee2b08de215b2b7cb1dad41a438c39414d4015acddd25ae9984d7a71f`.

On an Apple M3 Max running macOS and headless Chrome 159.0.8154.107 at 1280 × 720, each of three fresh browser launches loaded the same scene in each mode, with no warmup. An 8 ms timer sampled event loop gaps from page initialization until the first frame was ready to draw. The table gives the median of the three largest gaps, one maximum per run. Each backend ran the modes in the order shown, so caching may affect the comparison.

| Backend | No worker API | Worker | Worker creation blocked |
| --- | ---: | ---: | ---: |
| WebGPU | 125.1 ms | 52.3 ms | 155.9 ms |
| WebGL2 | 181.9 ms | 64.5 ms | 188.2 ms |

The worker returned 40,022,496 bytes of pixels and vertices per run. The main thread processed 13–14 timer callbacks during each 102–109 ms worker operation. At zero simulation ticks all three modes produced byte-identical screenshots within each backend. The gaps include other startup work and say nothing about GPU time or total load time. The blocked case incurs an attempted worker launch and local buffer staging. Hosted iframe behavior and mobile performance remain unverified.

## Native Metal profile

Apple M3 Max, macOS, release CLI, seed 73, 1280 × 720 offscreen, 60 warmup ticks. The short profile measured a full route cycle. The long profile crossed the 2,048-frame query batch boundary. Profiles loop the replay when it ends.

| Metric | 396 frames median / p95 | 2,400 frames median / p95 |
| --- | ---: | ---: |
| Simulation update | 5.833 / 23.875 µs | 8.667 / 31.875 µs |
| CPU render submission | 476.708 / 727.333 µs | 587.458 / 1,302.959 µs |
| GPU render passes | 0.761 / 1.221 ms | 0.752 / 1.596 ms |
| Positive GPU intervals | 396 of 396 | 2,400 of 2,400 |

The GPU interval spans the shadow, reflection, sky and main passes. It excludes presentation, browser compositing, HTML and audio. Timing spread between runs warrants repeated measurements before setting regression thresholds.

Peak submitted geometry was 543,249 triangles including shadow casters, reflected geometry and water. Peak CPU asset residency was 40,244,690 bytes. GPU asset payload was 54,002,216 bytes, including 33,546,240 bytes for the atlas and mip chain. Render targets, including the shadow map, transient allocations and driver overhead are excluded.

## Shadow cost

Before adding metal/roughness lighting and atmosphere, two 2,400-frame runs on the same machine varied only the directional shadow setting. The disabled run measured 0.336 ms median and 0.470 ms p95 with 366,328 peak triangles. The 2048 × 2048 run measured 0.562 ms median and 0.915 ms p95 with 543,249 peak triangles. Both returned all 2,400 GPU intervals. These single runs give a rough cost estimate for the scene.

## Production pilot

On 2026-12-29 the pilot scene ran on an Apple M3 Max with macOS and Metal, from clean engine 0.4.12 at `c935d183f413`. The project revision was `000bd3547b4e`. Each profile used the release module runner, the `walk` scenario with seed 73, 1280 × 720 offscreen, 120 warmup ticks and 600 measured frames. Every tier ran three times, in the order advanced, standard, portable. The table gives the largest p95 of the three runs. Other desktop programs were open.

| Metric | Limit | Advanced | Standard | Portable |
| --- | ---: | ---: | ---: | ---: |
| CPU update | 4 ms | 0.10 ms | 0.09 ms | 0.09 ms |
| CPU render submission | 6 ms | 3.17 ms | 1.36 ms | 1.08 ms |
| GPU render passes | 16.7 ms | 3.05 ms | 2.11 ms | 1.80 ms |
| Peak CPU assets | 64 MiB | 46.5 MiB | 46.5 MiB | 46.5 MiB |
| Peak GPU assets | 64 MiB | **65.9 MiB** | **65.9 MiB** | **65.9 MiB** |
| Peak render targets | 64 MiB | 53.2 MiB | 41.2 MiB | 24.8 MiB |
| Peak triangles | | 2,014,540 | 813,466 | 613,287 |

GPU timestamps covered all 600 frames of every run. GPU assets are over their limit by 1.9 MiB. The atlas takes 32.0 MiB and geometry 33.8 MiB. The limit is provisional, so either the scene or the limit has to change.

The slowest single submission took 13 to 16 ms in eight runs and 39.6 ms in the other. The limits apply to p95, so these spikes do not break them, but their cause is not known.

Captures of the three tiers at tick 120 show the same scene. The portable tier draws without HDR, dynamic bounce or local shadows, and its markers look paler. All three tiers ran on Metal, so this says nothing about WebGL2 or an adapter that needs the SDR fallback. Phones were not measured.
