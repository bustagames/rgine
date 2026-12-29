// Check that a scene's play area stays inside a wide page, HUD and pointer included.
import {launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {execFileSync, spawn} from "node:child_process";
import {cp, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createInterface} from "node:readline";

const project = await mkdtemp(join(tmpdir(), "rgine-play-area-"));
await cp("fixtures/views", project, {recursive:true});
const edit = async (path, change) => writeFile(join(project, path), change(await readFile(join(project, path), "utf8")));
await edit("scenes/garden.json", text => JSON.stringify({...JSON.parse(text), orientation:"portrait",
    play_area:{max_aspect:[9, 16], pattern:"quest-art", pattern_size:.5}}));
await edit("game.toml", text => text.replaceAll("ui/views.html", "ui/area.html"));
await writeFile(join(project, "ui/area.html"), `<style>
.half{position:absolute;left:0;top:0;width:50vw;height:25vh}
.wide{display:none}
@media(min-aspect-ratio:1/1){.wide{display:block}}
.edge{position:absolute;right:0;bottom:0;width:40px;height:30px}
</style>
<div class="half"></div><div class="wide"></div><button class="edge" data-action="jump">Go</button>
<span data-bind="title"></span>`);
execFileSync("target/debug/rgine", ["--project", project, "modules", "build", "--target", "web"], {stdio:"ignore"});
const server = spawn("target/debug/rgine", ["--project", project, "preview"], {stdio:["ignore", "pipe", "inherit"]});
let browser;
try {
    const first = await createInterface({input:server.stdout})[Symbol.asyncIterator]().next();
    assert(!first.done, "preview host failed to start");
    browser = await launchChrome();
    for (const mode of ["default", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:1280, height:720}});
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
        await until(() => document.querySelector(".edge"));
        await page.evaluate(() => window.advance(2));
        const box = async selector => {
            const {x, y, width, height} = await page.locator(selector).boundingBox();
            return [x, y, width, height].map(Math.round);
        };
        const wide = () => page.locator(".wide").evaluate(element => getComputedStyle(element).display);
        // How many colors a part of the page has.
        const colors = async clip => {
            const png = await page.screenshot({clip});
            return page.evaluate(async bytes => {
                const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)], {type:"image/png"}));
                const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
                ctx.drawImage(bitmap, 0, 0);
                return new Set(new Uint32Array(ctx.getImageData(0, 0, bitmap.width, bitmap.height).data.buffer)).size;
            }, [...png]);
        };

        // 405 by 720 pixels in the middle of a wide page.
        const [left, top, width, height] = await box(".half");
        assert(Math.abs(left - 437) <= 1 && top === 0, "the HUD starts at the play area: " + left);
        assert(Math.abs(width - 202) <= 1 && height === 180, "vw and vh measure the play area");
        assert.equal(await wide(), "none", "media queries measure the play area");
        const edge = await box(".edge");
        assert(Math.abs(edge[0] + edge[2] - 842) <= 1 && edge[1] + edge[3] === 720, "the last corner: " + edge);
        for (const x of [20, 900]) assert(await colors({x, y:100, width:360, height:360}) > 6, "the pattern fills both sides");

        // A narrow page has no room beside the game.
        await page.setViewportSize({width:390, height:844});
        await until(() => document.querySelector(".half").getBoundingClientRect().width === 195);
        assert.deepEqual(await box(".half"), [0, 0, 195, 211]);

        // The next scene has no play area and gets the whole page back.
        await page.setViewportSize({width:1280, height:720});
        await until(() => document.querySelector(".half").getBoundingClientRect().left > 400);
        await page.locator(".edge").click();
        await until(() => document.querySelector(".half")?.getBoundingClientRect().width === 640);
        assert.equal(await wide(), "block");
        assert.deepEqual(errors, []);
        console.log(mode, "play area passed");
        await page.close();
    }
} finally {
    await browser?.close();
    server.kill();
    await rm(project, {recursive:true, force:true});
}
