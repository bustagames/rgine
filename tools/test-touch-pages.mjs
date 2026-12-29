// Check what only phones do in a browser: the picture that asks to turn the device,
// and a HUD that scrolls with a finger without pressing the buttons under it.
import {launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {execFileSync, spawn} from "node:child_process";
import {cp, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createInterface} from "node:readline";

const backend = process.argv[2] ?? "default";
const project = await mkdtemp(join(tmpdir(), "rgine-touch-pages-"));
await cp("fixtures/views", project, {recursive:true});
const edit = async (path, change) => writeFile(join(project, path), change(await readFile(join(project, path), "utf8")));
await edit("game.toml", text => text.replaceAll("ui/views.html", "ui/list.html") +
    '\n[distribution]\norientation = "landscape"\nrotation_hint = true\n');
await writeFile(join(project, "ui/list.html"), `<style>
.page{display:flex;flex-direction:column}
.list{min-height:0;overflow-y:auto;pointer-events:auto}
button{display:block;width:100%;height:200px}
</style>
<div class="page" data-safe-area><div class="list">${'<button data-action="jump">Go</button>'.repeat(6)}</div></div>
<span data-bind="title"></span>`);
execFileSync("target/debug/rgine", ["--project", project, "modules", "build", "--target", "web"], {stdio:["ignore", "ignore", "inherit"]});
const server = spawn("target/debug/rgine", ["--project", project, "preview"], {stdio:["ignore", "pipe", "inherit"]});
const tall = {width:390, height:780}, wide = {width:780, height:390};
let browser;
try {
    const first = await createInterface({input:server.stdout})[Symbol.asyncIterator]().next();
    assert(!first.done, "preview host failed to start");
    const url = new URL(first.value.trim());
    url.searchParams.set("backend", backend);
    browser = await launchChrome();
    const open = async (viewport, phone = true) => {
        const context = await browser.newContext({viewport, hasTouch:phone, isMobile:phone});
        const page = await context.newPage();
        page.setDefaultTimeout(30000 * patience);
        page.errors = [];
        page.on("pageerror", error => page.errors.push(String(error)));
        // The picture stays until the test lets its time pass.
        await page.addInitScript(() => {
            const later = window.setTimeout;
            window.setTimeout = (run, delay, ...rest) => {
                if (delay !== 4000) return later(run, delay, ...rest);
                window.timePasses = run;
                return 0;
            };
        });
        await page.goto(url.href);
        await page.locator(".list").waitFor();
        assert.equal(await page.locator("canvas").getAttribute("data-backend"),
            backend === "webgl2" ? "Gl" : "BrowserWebGpu");
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        return page;
    };
    const hints = page => page.locator("rgine-turn-hint").count();
    const close = async page => {
        assert.deepEqual(page.errors, []);
        await page.context().close();
    };

    for (const [viewport, phone] of [[wide, true], [tall, false]]) {
        const page = await open(viewport, phone);
        assert.equal(await hints(page), 0, "no picture for a turned phone or a narrow desktop window");
        await close(page);
    }
    for (const leave of ["turn", "wait", "tap"]) {
        const page = await open(tall);
        assert.equal(await hints(page), 1);
        if (leave === "turn") await page.setViewportSize(wide);
        if (leave === "wait") await page.evaluate(() => window.timePasses());
        if (leave === "tap") await page.touchscreen.tap(195, 390);
        await page.locator("rgine-turn-hint").waitFor({state:"detached"});
        // Only a scene that opens shows it.
        await page.setViewportSize(wide);
        await page.setViewportSize(tall);
        await page.waitForTimeout(100);
        assert.equal(await hints(page), 0);
        await close(page);
    }

    const page = await open(wide);
    const touch = await page.context().newCDPSession(page);
    const finger = (type, y) => touch.send("Input.dispatchTouchEvent",
        {type, touchPoints:y === undefined ? [] : [{x:390, y}]});
    await finger("touchStart", 300);
    for (let y = 280; y >= 100; y -= 20) await finger("touchMove", y);
    await finger("touchEnd");
    await page.waitForFunction(() => document.querySelector(".list").scrollTop > 100);
    await close(page);
    console.log(backend, "rotation picture and scrolling passed");
} finally {
    await browser?.close();
    server.kill();
    await rm(project, {recursive:true, force:true});
}
