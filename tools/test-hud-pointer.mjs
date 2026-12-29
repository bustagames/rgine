// Check that only controls take the pointer and that text is selectable only on request.
import {launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {execFileSync, spawn} from "node:child_process";
import {cp, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createInterface} from "node:readline";

const project = await mkdtemp(join(tmpdir(), "rgine-hud-pointer-"));
await cp("fixtures/views", project, {recursive:true});
// The game ignores this action, so its button stays in the HUD after a press.
const manifest = join(project, "game.toml");
await writeFile(manifest, (await readFile(manifest, "utf8")).replace('actions = ["jump"]', 'actions = ["jump", "idle"]'));
await writeFile(join(project, "ui/views.html"), `<style>
main{color:#fff;font:20px/1.4 system-ui}
main>*{position:absolute;left:20px;width:360px;margin:0}
.panel{top:20px;height:60px;background:#123}
.code{top:100px}
button{top:160px}
.action{top:220px;height:40px}
</style>
<div class="panel"><p>Plain words here</p></div>
<p class="code" data-selectable>Copyable words</p>
<button data-action="jump">Button words</button>
<div class="action" data-action="jump">Action words</div>
<button data-action="idle" style="top:320px">Idle</button>
<span data-bind="title" style="top:280px"></span>`);
execFileSync("target/debug/rgine", ["--project", project, "modules", "build", "--target", "web"], {stdio:"ignore"});
const server = spawn("target/debug/rgine", ["--project", project, "preview"], {stdio:["ignore", "pipe", "inherit"]});
let browser;
try {
    const first = await createInterface({input:server.stdout})[Symbol.asyncIterator]().next();
    assert(!first.done, "preview host failed to start");
    browser = await launchChrome();
    const page = await browser.newPage({viewport:{width:800, height:600}});
    page.setDefaultTimeout(30000 * patience);
    const errors = [];
    page.on("pageerror", error => errors.push(String(error)));
    await page.goto(first.value.trim());
    await page.locator("canvas[data-backend]").waitFor();
    await page.locator(".code").waitFor();
    const selected = () => page.evaluate(() => getSelection().toString().trim());
    const under = selector => page.locator(selector).evaluate(element => {
        const {x, y, height} = element.getBoundingClientRect();
        const hit = document.elementFromPoint(x + 30, y + height / 2);
        return hit === element ? "itself" : hit.localName;
    });
    assert.equal(await under(".panel"), "canvas");
    assert.equal(await under(".panel p"), "canvas");
    for (const control of ["button[data-action=jump]", ".action", ".code"]) assert.equal(await under(control), "itself", control);

    await page.mouse.dblclick(50, 34);
    assert.equal(await selected(), "", "a double click selected plain text");
    await page.mouse.move(700, 500);
    await page.mouse.down();
    await page.mouse.move(25, 25, {steps:5});
    await page.mouse.up();
    assert.equal(await selected(), "", "a drag from the game selected text");
    await page.mouse.dblclick(50, 114);
    assert.equal(await selected(), "Copyable", "data-selectable text must be selectable");
    await page.keyboard.press("ControlOrMeta+A");
    assert.equal(await selected(), "Copyable words", "select all must take only selectable text");

    // The mouse leaves no focus behind, so Space and Enter stay with the game.
    const focused = () => page.evaluate(() => document.activeElement.closest("main button") !== null);
    await page.locator("[data-action=idle]").click();
    assert.equal(await focused(), false, "a clicked HUD button kept the keyboard");
    // The keyboard keeps its place while it presses buttons.
    await page.locator("[data-action=idle]").focus();
    await page.keyboard.press("Enter");
    assert.equal(await focused(), true, "a HUD button lost the keyboard after Enter");
    assert.deepEqual(errors, []);
    console.log("HUD pointer and text selection passed");
} finally {
    await browser?.close();
    server.kill();
    await rm(project, {recursive:true, force:true});
}
