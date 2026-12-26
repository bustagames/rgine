// Packaged browser smoke for the staged Rust menu and meadow.
import {hostBuild, launchChrome, openSample, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {mkdir} from "node:fs/promises";

const {server, base} = await hostBuild(process.argv[2]);
const browser = await launchChrome();
try {
    for (const backend of ["webgpu", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:1280,height:720}});
        page.setDefaultTimeout(30000 * patience);
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        await page.goto(`${base}/?backend=${backend}`);
        const canvas = page.locator("canvas[data-backend]");
        await canvas.waitFor();
        assert.equal(await canvas.getAttribute("data-backend"),
            backend === "webgpu" ? "BrowserWebGpu" : "Gl");
        await openSample(page, 5);
        await page.locator(".notice").getByText("Follow the meadow path").waitFor();
        assert.equal(await page.locator(".title").textContent(), "Verdant Reach");
        if (process.env.RGINE_GALLERY_SCREENSHOTS === "1") {
            await mkdir("target/gallery-feedback", {recursive:true});
            await page.screenshot({path:`target/gallery-feedback/meadow-${backend}.png`});
            await page.keyboard.down("d");
            await page.keyboard.down("w");
            await page.waitForTimeout(2400);
            await page.keyboard.up("w");
            await page.keyboard.up("d");
            await page.screenshot({path:`target/gallery-feedback/meadow-water-${backend}.png`});
        }
        assert.deepEqual(errors, []);
        console.log(`${backend}: Rust meadow opened with the authored HUD`);
        await page.close();
    }
} finally {
    await browser.close();
    await new Promise(resolve => server.close(resolve));
}
