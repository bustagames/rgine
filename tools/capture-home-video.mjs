// Record the six home-page shots from the gallery's authored replay routes.
// Requires Chrome, Playwright Core and ffmpeg. Temporary frames stay in .rgine/.
import {chromium} from "../.toolchain/node_modules/playwright-core/index.mjs";
import {spawnSync} from "node:child_process";
import {createServer} from "node:http";
import {mkdir, readFile, rm} from "node:fs/promises";
import {extname, join, normalize, resolve, sep} from "node:path";
import {fileURLToPath} from "node:url";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
if (!process.env.RGINE_SITE_VIDEO_BUILD) {
    throw new Error("Set RGINE_SITE_VIDEO_BUILD to a web export of the gallery. See docs/site-footage.md");
}
const build = resolve(root, process.env.RGINE_SITE_VIDEO_BUILD);
const frames = join(root, "samples/gallery/.rgine/site-video-frames");
const fps = 15;
const ticksPerFrame = 4; // Rgine runs at 60 simulation ticks per second.
const shots = [
    {id:"sunwake", scenario:"game/sunwake/tests/crossing.json", windows:[[2310, 300]]},
    {id:"verdant", scenario:"game/verdant-walk/tests/walk.json", windows:[[1, 300]]},
    {id:"ember", scenario:"game/ember-depths/tests/escape.json", windows:[[3475, 300]]},
    {id:"crosswalk", scenario:"game/crosswalk-city/tests/traffic.json", windows:[[1450, 300]]},
    {id:"lantern", scenario:"game/lantern-isles/tests/finish.json", windows:[[1350, 180], [1885, 120]]},
    {id:"ridge", scenario:"game/mesa-karts/tests/kart.json", windows:[[520, 300]]},
];
const chosen = process.argv[2] ? shots.filter(shot => shot.id === process.argv[2]) : shots;
if (!chosen.length) throw new Error(`Unknown shot: ${process.argv[2]}`);
const output = resolve(root, process.argv[3] ?? (process.argv[2]
    ? `samples/gallery/.rgine/site-video-${process.argv[2]}.mp4` : "site/gallery.mp4"));
const types = {".html":"text/html", ".js":"text/javascript", ".css":"text/css",
    ".wasm":"application/wasm", ".json":"application/json"};
let seed = 42;

// The local response exposes the player stepper and stops its wall-clock loop.
// No shipped player file or game source is changed for recording.
const server = createServer(async (request, response) => {
    let name = normalize(new URL(request.url, "http://localhost").pathname);
    if (name.endsWith("/")) name += "index.html";
    if (!name.startsWith("/play/")) return response.writeHead(404).end();
    const path = resolve(build, name.slice("/play/".length));
    if (!path.startsWith(build + sep)) return response.writeHead(404).end();
    try {
        let bytes = await readFile(path);
        if (name === "/play/player.js") {
            let source = bytes.toString();
            const launch = "Player.start(canvas,files,42,gl";
            const loop = "    requestAnimationFrame(draw);\n    if (project.livePreview)";
            if (!source.includes(launch) || !source.includes(loop)) {
                throw new Error("The player recording hook needs review after a player update");
            }
            source = source.replace(launch, `Player.start(canvas,files,${seed},gl`);
            source = source.replace(loop, `    window.__capture = {
        tick: async input => {
            const next = {...input};
            if (viewport) { next.viewport = viewport; viewport = undefined; }
            await step(next);
        },
        draw: () => {
            advancePreload(); streamSpriteTexture();
            game.show_between(0); game.draw(canvas.width, canvas.height);
            hidePageLoading();
        },
        snapshot: () => JSON.parse(game.snapshot())
    };
    if (project.livePreview)`);
            bytes = Buffer.from(source);
        }
        response.writeHead(200, {"content-type":types[extname(name)] ?? "application/octet-stream"}).end(bytes);
    } catch {
        response.writeHead(404).end();
    }
});

function held(input) {
    // A replay step applies presses and look only on its first tick.
    return Object.fromEntries(["movement", "held", "axes", "touch"]
        .filter(key => key in input).map(key => [key, input[key]]));
}

function expand(steps) {
    const inputs = [];
    for (const step of steps) {
        const first = step.input ?? {};
        inputs.push(first);
        for (let tick = 1; tick < (step.ticks ?? 1); tick++) inputs.push(held(first));
    }
    return inputs;
}

// The same line as trail() in game/verdant-walk/source/generate.py.
function trail(z) {
    return -.35 - .53 * Math.cos(.49 * z) - .44 * Math.max(0, Math.min(1, (-z - 4) / 2));
}

function route(shot, scenario) {
    const inputs = expand(scenario.steps);
    if (shot.id === "sunwake") {
        // Stay with the assembly and sunrise; the test later restarts the game.
        inputs.length = 2592;
        // Look up with the rising relic so the assembled shape stays in frame.
        for (let tick = 2443; tick < 2493; tick++) inputs[tick] = {look:[0, .34]};
    }
    if (shot.id === "verdant") {
        // Follow the authored trail centerline and turn slowly toward the falls.
        inputs.length = 0;
        inputs.push({actions:["5"]});
        let x = 0, z = 5, yaw = 0, pitch = 0;
        for (let tick = 0; tick < 300; tick++) {
            const want = trail(z - .04);
            const dx = Math.max(-.025, Math.min(.025, (want - x) * .6));
            const forward = Math.sqrt(1 - (dx / .04) ** 2);
            const turn = 14 * (1 - Math.cos(Math.PI * (tick + 1) / 300));
            const tilt = 2 * (Math.sin(2 * Math.PI * (tick + 1) / 300 + .6) - Math.sin(.6));
            const radians = turn * Math.PI / 180;
            const [sin, cos] = [Math.sin(radians), Math.cos(radians)];
            const east = dx / .04, north = forward;
            inputs.push({movement:[cos * east - sin * north, sin * east + cos * north],
                look:[turn - yaw, tilt - pitch]});
            yaw = turn;
            pitch = tilt;
            x += dx;
            z -= forward * .04;
        }
    }
    if (shot.id === "ember") {
        // Preserve the combat route, but give each turn and strafe an attainable
        // acceleration instead of replaying test-bot look impulses in one tick.
        let desiredYaw = 0, desiredPitch = 0, yaw = 0, pitch = 0;
        let lateral = 1, forward = 0;
        for (let tick = shot.windows[0][0]; tick < shot.windows[0][0] + 300; tick++) {
            const source = inputs[tick] ?? {};
            desiredYaw += source.look?.[0] ?? 0;
            desiredPitch += source.look?.[1] ?? 0;
            const turn = Math.max(-2.2, Math.min(2.2, desiredYaw - yaw));
            const tilt = Math.max(-.8, Math.min(.8, desiredPitch - pitch));
            yaw += turn; pitch += tilt;
            lateral += ((source.movement?.[0] ?? 0) - lateral) * .18;
            forward += ((source.movement?.[1] ?? 0) - forward) * .18;
            const ready = Math.abs(desiredYaw - yaw) < 5 && Math.abs(desiredPitch - pitch) < 3;
            inputs[tick] = {...source, movement:[lateral, forward], look:[turn, tilt],
                held:ready ? source.held : source.held?.filter(action => action !== "interact")};
        }
    }
    if (shot.id === "lantern") {
        // Let the cat descend onto the last beetle, then continue toward the light.
        for (let tick = 1918; tick < 1940; tick++) inputs[tick] = {};
        for (let tick = 1940; tick < inputs.length; tick++) inputs[tick] = {movement:[0, 1]};
    }
    const end = Math.max(...shot.windows.map(([start, length]) => start + length));
    while (inputs.length < end) inputs.push({});
    return inputs;
}

function check(shot, before, after) {
    const start = before.state ?? {}, end = after.state ?? {};
    const okay = {
        sunwake: () => start.count === 3 && after.scene === "sunrise",
        verdant: () => end.last?.[2] < -6 && Math.abs(end.last[0] - trail(end.last[2])) < .2,
        ember: () => start.kills <= 16 && end.kills >= 19 && end.health > 0,
        crosswalk: () => before.scene === "city" && after.scene === "city",
        lantern: () => end.beetles?.[2] === false,
        ridge: () => start.rank === 3 && end.rank === 1,
    }[shot.id]();
    if (!okay) throw new Error(`${shot.id} no longer reaches its chosen moment; review the route`);
}

function encode() {
    const result = spawnSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
        "-framerate", String(fps), "-i", join(frames, "%04d.jpg"),
        "-an", "-c:v", "libx264", "-preset", "slow", "-crf", "29",
        "-pix_fmt", "yuv420p", "-movflags", "+faststart", output], {stdio:"inherit"});
    if (result.status !== 0) throw new Error(`ffmpeg failed: ${result.error ?? result.status}`);
}

let browser;
try {
    await rm(frames, {recursive:true, force:true});
    await mkdir(frames, {recursive:true});
    await new Promise((resolve, reject) => server.listen(0, "127.0.0.1", error => error ? reject(error) : resolve()));
    browser = await chromium.launch({channel:"chrome", headless:true});
    const base = `http://127.0.0.1:${server.address().port}/play/`;
    let number = 0;
    for (const shot of chosen) {
        const scenario = JSON.parse(await readFile(join(root, "samples/gallery", shot.scenario)));
        const inputs = route(shot, scenario);
        seed = scenario.seed;
        const page = await browser.newPage({viewport:{width:1280, height:720}, deviceScaleFactor:1});
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        await page.goto(`${base}?backend=webgl2`);
        await page.waitForFunction(() => !!window.__capture, null, {timeout:20000});
        let tick = 0;
        async function advanceTo(target) {
            while (tick < target) {
                const end = Math.min(target, tick + 100);
                await page.evaluate(async portion => {
                    for (const input of portion) await window.__capture.tick(input);
                }, inputs.slice(tick, end));
                tick = end;
            }
        }
        const first = shot.windows[0][0];
        await advanceTo(first);
        const before = await page.evaluate(() => window.__capture.snapshot());
        await page.addStyleTag({content:shot.id === "ridge"
            ? "rgine-ui main > :not(.score), #version {visibility:hidden!important} rgine-ui .score {top:165px!important;right:15%!important}"
            // The map is a camera view, so keep the frame that the HUD draws around it.
            : shot.id === "lantern" ? "rgine-ui, #version {visibility:hidden!important} rgine-ui .map {visibility:visible!important}"
            : "rgine-ui, #version {visibility:hidden!important}"});
        for (const [start, length] of shot.windows) {
            await advanceTo(start);
            for (let frame = 0; frame < length / ticksPerFrame; frame++) {
                await page.evaluate(() => window.__capture.draw());
                await page.screenshot({path:join(frames, `${String(number++).padStart(4, "0")}.jpg`),
                    type:"jpeg", quality:82});
                await advanceTo(tick + ticksPerFrame);
            }
        }
        const after = await page.evaluate(() => window.__capture.snapshot());
        if (process.env.RGINE_SITE_VIDEO_DEBUG) {
            const brief = snapshot => ({scene:snapshot.scene, position:snapshot.position,
                yaw:snapshot.yaw, pitch:snapshot.pitch, count:snapshot.state?.count,
                kills:snapshot.state?.kills, health:snapshot.state?.health});
            console.log(shot.id, {before:brief(before), after:brief(after)});
        }
        check(shot, before, after);
        if (await page.locator("#rgine-error").count()) {
            throw new Error(`${shot.id}: the browser player displayed a graphics or runtime error`);
        }
        await page.close();
        if (errors.length) throw new Error(`${shot.id}: ${errors.join("; ")}`);
        console.log(`Captured ${shot.id} at ${shot.windows.map(([at, length]) => `${at}–${at + length}`).join(", ")}`);
    }
    encode();
    console.log(`Wrote ${output}`);
} finally {
    await browser?.close();
    server.close();
    await rm(frames, {recursive:true, force:true});
}
