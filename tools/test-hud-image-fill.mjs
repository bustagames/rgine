import assert from "node:assert/strict";
import {inflateSync} from "node:zlib";
import {hostBuild, launchChrome, patience} from "./browser-host.mjs";

const [directory, form] = process.argv.slice(2);
const {base, server} = await hostBuild(directory);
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
    for (const backend of ["default","webgl2"]) {
        const page = await browser.newPage({viewport:{width:280,height:260}});
        try {
            await page.goto(base + "/?backend=" + backend);
            await page.locator("canvas[data-backend]").waitFor();
            const button = page.getByRole("button", {name:"Update"});
            await button.waitFor({timeout:10000 * patience});
            assert.equal(await page.locator("main button").count(), form === "dom" ? 1 : 0);
            if (form === "dom") {
                await page.waitForFunction(() => document.querySelector("[data-image-fill]")
                    ?.style.getPropertyValue("--rgine-fill-image"), undefined, {timeout:10000 * patience});
            }
            const mask = async (x,y,shown) => assert.equal(await red(page,x,y), shown ? 255 : 0,
                `${form} ${backend} fill at ${x},${y}`);
            await mask(30,40,true);  await mask(90,40,false);
            await mask(200,40,true); await mask(140,40,false);
            await mask(60,85,true);  await mask(60,115,false);
            await mask(170,115,true); await mask(170,85,false);
            await mask(80,172,true); await mask(80,148,false);
            await mask(190,148,true); await mask(190,172,false);
            await page.mouse.click(50,220);
            for (let i = 0; i < 25 && await red(page,65,40) !== 255; i++) {
                await page.waitForTimeout(40 * patience);
            }
            await mask(65,40,true);
            console.log(form, backend, "linear edges, radial sweeps and state binding passed");
        } finally {
            await page.close();
        }
    }
} finally {
    await browser?.close();
    server.close();
}
