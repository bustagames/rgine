import assert from "node:assert/strict";
import {inflateSync} from "node:zlib";
import {hostBuild, launchChrome, patience} from "./browser-host.mjs";

const [directory, mode] = process.argv.slice(2);
const {base, server} = await hostBuild(directory);
const pause = (page, ms) => page.waitForTimeout(ms * patience);
let browser;

async function red(page, x, y) {
    const png = await page.screenshot({clip:{x,y,width:1,height:1}});
    const chunks = [];
    for (let offset = 8; offset < png.length;) {
        const length = png.readUInt32BE(offset);
        if (png.toString("ascii", offset + 4, offset + 8) === "IDAT") {
            chunks.push(png.subarray(offset + 8, offset + 8 + length));
        }
        offset += length + 12;
    }
    return inflateSync(Buffer.concat(chunks))[1];
}

try {
    browser = await launchChrome();
    for (const backend of ["default", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:400,height:350}, hasTouch:true});
        try {
            const errors = [];
            page.on("pageerror", error => errors.push(String(error)));
            await page.addInitScript(() => {
                window.buttonSounds = [];
                const start = AudioBufferSourceNode.prototype.start;
                AudioBufferSourceNode.prototype.start = function (...args) {
                    window.buttonSounds.push(this.buffer.duration);
                    return start.apply(this, args);
                };
            });
            await page.goto(base + "/?backend=" + backend);
            await page.bringToFront();
            await page.locator("canvas[data-backend]").waitFor();
            try {
                const buttons = mode === "dom" ? "main button" : "[data-rgine-canvas-button]";
                await page.locator(buttons).first().waitFor({state:"attached", timeout:12000 * patience});
            } catch (error) {
                const status = await page.evaluate(() => ({
                    error:document.querySelector("#rgine-error")?.textContent,
                    backend:document.querySelector("canvas")?.dataset.backend,
                    buttons:document.querySelector("#canvas-controls")?.childElementCount,
                    visibility:document.visibilityState
                }));
                throw Error(`${mode} ${backend} did not show its HUD: ${JSON.stringify(status)} ${errors.join("; ")}`, {cause:error});
            }
            assert.equal(await page.locator("main button").count(), mode === "dom" ? 3 : 0);
            assert.equal(await red(page, 19, 28), 0);
            await page.mouse.move(70, 50);
            await pause(page, 260);
            assert(await red(page, 19, 28) > 220, "mouse hover grows the button");
            await page.mouse.down();
            await pause(page, 300);
            assert.equal(await red(page, 22, 28), 0, "holding shrinks the button");
            await page.mouse.move(150, 50);
            await pause(page, 300);
            assert.equal(await red(page, 22, 28), 255, "moving outside restores the button");
            await page.mouse.up();
            assert.equal(await page.evaluate(() => window.buttonSounds.length), 0);

            await page.touchscreen.tap(70, 50);
            await page.waitForFunction(() => window.buttonSounds.length === 1);
            assert.equal(await page.evaluate(() => window.buttonSounds[0]), .03);
            await page.mouse.move(70, 130);
            await page.mouse.down();
            await pause(page, 300);
            assert.equal(await red(page, 22, 108), 255, "animation is disabled");
            await page.mouse.up();
            assert.equal(await page.evaluate(() => window.buttonSounds.length), 1, "sound is disabled");

            await page.mouse.move(70, 210);
            await page.mouse.down();
            await pause(page, 300);
            const tinted = await red(page, 22, 210);
            assert(Math.abs(tinted - 191) <= 2, `tint color without shrinking it: ${tinted}`);
            await page.mouse.up();
            await page.waitForFunction(() => window.buttonSounds.length === 2);
            assert(Math.abs(await page.evaluate(() => window.buttonSounds[1]) - .08) < .001);
            assert.deepEqual(errors, []);
            console.log(mode, backend, "button feedback and sounds passed");
        } finally {
            await page.close();
        }
    }
} finally {
    await browser?.close();
    server.close();
}
