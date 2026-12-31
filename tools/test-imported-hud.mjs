import assert from "node:assert/strict";
import {hostBuild, launchChrome, patience} from "./browser-host.mjs";

const {base, server} = await hostBuild(process.argv[2]);
let browser;

async function red(page, x, y) {
    const png = await page.screenshot({clip: {x, y, width: 1, height: 1}});
    return page.evaluate(async bytes => {
        const bitmap = await createImageBitmap(new Blob([bytes], {type: "image/png"}));
        const context = new OffscreenCanvas(1, 1).getContext("2d");
        context.drawImage(bitmap, 0, 0);
        return context.getImageData(0, 0, 1, 1).data[0];
    }, new Uint8Array(png));
}

try {
    browser = await launchChrome();
    for (const backend of ["default", "webgl2"]) {
        for (const viewport of [{width: 360, height: 480}, {width: 600, height: 240}]) {
            const page = await browser.newPage({viewport});
            try {
                await page.goto(`${base}/?backend=${backend}`);
                const button = page.getByRole("button", {name: "Update"});
                await button.waitFor({timeout: 10000 * patience});
                assert.equal(await page.locator("main button").count(), 0, "HUD uses the engine canvas");
                assert.equal(await page.locator("canvas").getAttribute("data-backend"),
                    backend === "webgl2" ? "Gl" : "BrowserWebGpu");
                const x = (viewport.width - 360) / 2;
                const y = (viewport.height - 240) / 2;
                assert.equal(await red(page, x + 30, y + 170), 255, "the bottom of the meter is filled");
                assert.equal(await red(page, x + 30, y + 140), 0, "the middle starts empty");
                await page.mouse.click(x + 70, y + 44);
                for (let i = 0; i < 25 && await red(page, x + 30, y + 140) === 0; i++) {
                    await page.waitForTimeout(40 * patience);
                }
                assert.equal(await red(page, x + 30, y + 140), 255, "the imported button changes the meter");
                assert.equal(await red(page, x + 30, y + 110), 0, "the top remains empty");
                console.log(backend, viewport, "imported button and fill passed");
            } finally {
                await page.close();
            }
        }
    }
} finally {
    await browser?.close();
    server.close();
}
