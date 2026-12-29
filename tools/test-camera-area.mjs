// Check that a camera keeps a rectangle of the ground inside an element of the HUD.
import {launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {execFileSync, spawn} from "node:child_process";
import {cp, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createInterface} from "node:readline";

const project = await mkdtemp(join(tmpdir(), "rgine-camera-area-"));
await cp("fixtures/views", project, {recursive:true});
const edit = async (path, change) => writeFile(join(project, path), change(await readFile(join(project, path), "utf8")));
await edit("scenes/garden.json", text => {
    const scene = JSON.parse(text);
    scene.free_mouse = true;
    scene.cameras = [{id:"main", main:true, fit:{area:"board", box:{center:[0, 0, 0], size:[1, 0, 4]}}}];
    return JSON.stringify(scene);
});
await edit("game.toml", text => text.replaceAll("ui/views.html", "ui/area.html"));
// The module shows where a pointer meets the ground.
await edit("gameplay/src/lib.rs", text => text.replace("let mut state = state.into_value();", `let mut state = state.into_value();
        if state.get("hit").is_none() {
            state["hit"] = json!("");
        }
        for pointer in &input.pointers {
            if pointer.phase == rgine_module_api::PointerPhaseV1::Down {
                let hit = pointer.ray.and_then(|ray| ray.at_height(0.)).unwrap_or_default();
                state["hit"] = json!(format!("{} {}", hit[0], hit[2]));
            }
        }`));
await writeFile(join(project, "ui/area.html"), `<style>
.column{position:absolute;inset:0;display:flex;flex-direction:column}
.head{height:120px}.foot{height:60px}.area{flex:1;margin:0 10%}
@media(max-width:500px){.head{height:200px}}
</style>
<div class="column"><div class="head"></div><div class="area" data-camera-area="board"></div><div class="foot"></div></div>
<span data-bind="hit"></span>`);
execFileSync("target/debug/rgine", ["--project", project, "modules", "build", "--target", "web"], {stdio:"ignore"});
const server = spawn("target/debug/rgine", ["--project", project, "preview"], {stdio:["ignore", "pipe", "inherit"]});
let browser;
try {
    const first = await createInterface({input:server.stdout})[Symbol.asyncIterator]().next();
    assert(!first.done, "preview host failed to start");
    browser = await launchChrome();
    for (const mode of ["default", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:1000, height:600}});
        page.setDefaultTimeout(30000 * patience);
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        await page.addInitScript(() => {
            let frame, now;
            window.requestAnimationFrame = callback => {frame = callback;};
            window.advance = async ticks => {
                if (now === undefined) {
                    now = performance.now();
                    performance.now = () => now;
                }
                while (ticks-- > 0) {
                    now += 16.667;
                    await frame(now);
                    await window.gpuIdle?.();
                }
            };
        });
        // Draw frames until the page passes a check.
        const until = async check => {
            for (let i = 0; i < 200; i++) {
                await page.evaluate(() => window.advance(1));
                if (await page.evaluate(check)) return;
                await page.waitForTimeout(20);
            }
            throw new Error("the page never passed " + check);
        };
        await page.goto(first.value.trim() + "?backend=" + mode);
        await page.waitForFunction(() => document.querySelector("canvas")?.dataset.backend, null, {polling:50});
        await until(() => document.querySelector(".area"));
        await page.evaluate(() => window.advance(2));
        const area = () => page.locator(".area").boundingBox();
        // Where a tap at a part of the area meets the ground.
        let last = "";
        const tap = async ({x, y, width, height}, across, down) => {
            await page.mouse.click(x + width * across, y + height * down);
            await page.evaluate(() => window.advance(1));
            const text = await page.locator("[data-bind=hit]").textContent();
            assert.notEqual(text, last, "the tap did not reach the module");
            last = text;
            return text.split(" ").map(Number);
        };
        const near = (found, expected, what) =>
            assert(Math.abs(found - expected) < .06, `${what}: ${found} is not ${expected}`);
        // A wide area is full from top to bottom.
        const full = async place => {
            near((await tap(place, .5, 0))[1], -2, "the far side");
            near((await tap(place, .5, 1))[1], 2, "the near side");
        };
        const wide = await area();
        assert.deepEqual([wide.x, wide.y, wide.width, wide.height], [100, 120, 800, 420]);
        await full(wide);

        // The camera follows a change of the layout, and stays when the area hides.
        await page.evaluate(() => {document.querySelector(".foot").style.height = "200px";});
        await page.evaluate(() => window.advance(2));
        const short = await area();
        assert.equal(short.height, 280);
        await full(short);
        await page.evaluate(() => {document.querySelector(".column").style.display = "none";});
        await page.evaluate(() => window.advance(2));
        await full(short);
        await page.evaluate(() => {document.querySelector(".column").style.display = "";});

        // A tall area is full from side to side. The left edge meets the near corner.
        await page.setViewportSize({width:400, height:900});
        await until(() => document.querySelector(".area").getBoundingClientRect().width === 320);
        await page.evaluate(() => window.advance(2));
        const tall = await area();
        for (const [across, corner] of [[0, -.5], [1, .5]]) {
            const [a, b] = [await tap(tall, across, .4), await tap(tall, across, .7)];
            near(a[0] + (b[0] - a[0]) * (2 - a[1]) / (b[1] - a[1]), corner, "the near corner");
        }
        assert.deepEqual(errors, []);
        console.log(mode, "camera area passed");
        await page.close();
    }
} finally {
    await browser?.close();
    server.kill();
    await rm(project, {recursive:true, force:true});
}
