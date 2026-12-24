# Home page gameplay footage

The home page uses [gallery.mp4](../site/gallery.mp4), a silent 30-second loop of
six five-second shots at 1280×720 and 15 frames per second. The [capture
tool](../tools/capture-home-video.mjs) steps the browser player with the gallery's
authored replay inputs on WebGL2, renders every fourth simulation tick and encodes an
H.264 MP4 with its playback index at the front. The Sunwake image stays behind
the video for unavailable playback and reduced motion.

| Shot | Source and capture ticks | Moment to preserve |
| --- | --- | --- |
| Sunwake | `crossing`, 2310–2610 | Approach the altar after collecting three relics. Follow the assembled relic upward with a gentle camera tilt and show the sunrise portal. The generated mountain faces must not overlap. Stop replay inputs before the later restart. |
| Verdant Reach | `walk` scene, 1–301 | Follow the trail centerline and look around gently without leaving the path. Show the continuous waterfall and a bridge that reaches both banks. End before the camera reaches the rock. |
| Ember Depths | `escape`, 3475–3775 | Fight in the gold wing with eased aim and strafing instead of single-tick test-bot turns. Show enemies, green defeat bursts and at least three defeated enemies during the shot. |
| Crosswalk City | `traffic`, 700–1000 | Switch the crossing to pedestrians and show varied crosswalk flows without a symmetric hooked pattern or packs standing in the junction. Walkers should steer around one another on their authored routes. |
| Lantern Isles | `finish`, 1350–1530 and 1885–2005 | Bounce from the mushroom onto the right branch, then cut to a stomp on the last beetle near the lighthouse. Briefly release forward movement so the fox descends onto it. Preserve the pickup and stomp bursts. |
| Mesa Karts | `kart`, 520–820 | Drive on the track, pass rival cars and move from third to first place. Place the position counter below the home page navigation and keep it visible after the video is cropped. |

The tool checks the state at the end of these moments. If a game changes, review
its replay and the shot windows together; a passing state check is not a substitute
for watching the full loop for camera clipping, obscured subjects or awkward cuts.
The short Lantern Isles cut joins two points in the same replay.

The current montage uses a local export of the updated samples. By default the
tool records the versioned gallery in `play/`; to include changed sample content
before updating that published build, export it into the game's
ignored `.rgine/` directory, then point the tool there:

```sh
tools/cargo build --locked -p rgine
tools/build-web
target/debug/rgine --project samples/gallery export --development --output samples/gallery/.rgine/site-video-build
RGINE_SITE_VIDEO_BUILD=samples/gallery/.rgine/site-video-build node tools/capture-home-video.mjs
```

Run `node tools/capture-home-video.mjs GAME` to inspect a single five-second
shot in the ignored `.rgine/` directory. The full run writes `site/gallery.mp4`.
Check the home page at desktop and mobile widths, then verify that reduced motion
and a failed video request show the image. Updating `play/` remains a separate
gallery publication step.
