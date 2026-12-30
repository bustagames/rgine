// Check the project's icons in the texts of a browser HUD.
import {launchChrome} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {createInterface} from "node:readline";

const [root, screenshot] = process.argv.slice(2);
assert(root, "usage: node tools/test-text-icons.mjs PROJECT_DIRECTORY [SCREENSHOT]");
let server, browser;
try {
    server = spawn("target/debug/rgine", ["--project", root, "preview"], {stdio:["ignore", "pipe", "inherit"]});
    const first = await createInterface({input:server.stdout})[Symbol.asyncIterator]().next();
    assert(!first.done, "preview host failed to start");
    browser = await launchChrome();
    const page = await browser.newPage({viewport:{width:1280,height:720}});
    const errors = [];
    page.on("pageerror", error => errors.push(String(error)));
    page.on("console", message => { if (message.type() === "error") errors.push(message.text()); });
    await page.goto(first.value);
    await page.locator("canvas[data-backend]").waitFor();
    await page.locator(".authored").waitFor();
    if (screenshot) await page.screenshot({path:screenshot});
    await page.waitForFunction(() => [...document.querySelectorAll("main img")].every(image => image.complete));
    // Sizes are relative to the text around the image.
    const icons = await page.locator("main img").evaluateAll(images => images.map(image => {
        const {width, height} = image.getBoundingClientRect();
        const size = parseFloat(getComputedStyle(image.parentElement).fontSize);
        return {alt:image.alt, width:width / size, height:height / size, loaded:image.naturalWidth > 0};
    }));
    const near = (a, b) => Math.abs(a - b) < 0.02;
    const coin = icons.find(icon => icon.alt === "Coins");
    assert(coin?.loaded && near(coin.width, 1) && near(coin.height, 1), JSON.stringify(icons));
    const tall = icons.find(icon => icon.alt === "bar");
    assert(tall?.loaded && near(tall.width, .5) && near(tall.height, 2), JSON.stringify(icons));
    const text = selector => page.locator(selector).innerText();
    assert.equal(await text(".authored"), "12 at 10:20:30 :unknown:");
    assert.equal(await page.locator(".message").locator("img").count(), 2);
    // An icon stays on the line of its number.
    assert(await page.locator(".message rgine-word").first().evaluate(word => word.getClientRects().length === 1));
    assert.deepEqual(errors, []);
    console.log("text icons passed");
} finally {
    await browser?.close();
    if (server && server.exitCode === null) {
        server.kill();
        await once(server, "exit");
    }
}
