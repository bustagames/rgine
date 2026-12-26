// Exercise the error window without a game module or mail application.
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import {launchChrome} from "./browser-host.mjs";

const source = (await readFile(new URL("../web/errors.js", import.meta.url), "utf8"))
    .replace("export function errorWindow", "window.errorWindow = function errorWindow");
const browser = await launchChrome();
try {
    const page = await browser.newPage();
    await page.setContent("<button id='before'>Game</button>");
    await page.addScriptTag({content:source});
    await page.evaluate(() => {
        window.report = address => {
            const window_ = window.errorWindow({
                isRelease: () => true,
                describe: () => ({code:"RG-ENGINE", message:"broken", details:"RG-ENGINE: broken\nBuild: a?b&c"}),
                reportEmail: () => address,
                gameName: () => "Game & Friends",
                onOpen() {}, onResume() {}, onQuit() {},
            });
            window_.report(new Error("broken"));
        };
        window.report(undefined);
    });
    const panel = page.locator("#rgine-error");
    const email = panel.locator('a[data-error="email"]');
    assert.equal(await email.count(), 0);
    await page.evaluate(() => {
        document.querySelector("#rgine-error").remove();
        window.report("reports@example.test");
    });
    assert.equal(await email.count(), 1);
    const draft = new URL(await email.getAttribute("href"));
    assert.equal(draft.protocol, "mailto:");
    assert.equal(draft.pathname, "reports@example.test");
    assert.equal(draft.searchParams.get("subject"), "Game & Friends crash report");
    assert.equal(draft.searchParams.get("body"), await panel.locator("textarea").inputValue());
    assert.equal(await panel.locator('button[data-error="copy"]').count(), 1);
    await page.close();
    console.log("crash email window passed");
} finally {
    await browser.close();
}
