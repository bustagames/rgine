// Check that the address of a gallery build can open a game directly.
import assert from "node:assert/strict";
import {hostBuild, launchChrome, patience} from "./browser-host.mjs";

const directory = process.argv[2];
assert(directory, "usage: node tools/test-parameters.mjs GALLERY_DIRECTORY");
const {base, server} = await hostBuild(directory);
let browser;
try {
    browser = await launchChrome();
    for (const backend of ["default", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:640, height:480}});
        page.setDefaultTimeout(20000 * patience);
        const errors = [], warnings = [];
        page.on("pageerror", error => errors.push(String(error)));
        page.on("console", message => { if (message.type() === "warning") warnings.push(message.text()); });
        await page.addInitScript(() => {
            window.progress = [];
            window.menus = window.panels = 0;
            const set = Element.prototype.setAttribute;
            Element.prototype.setAttribute = function(name, value) {
                if (name === "aria-valuenow") progress.push(value);
                return set.call(this, name, value);
            };
            new MutationObserver(() => {
                if (document.querySelector(".grid")) window.menus++;
                if (document.querySelector("#asset-transfer")) window.panels++;
            }).observe(document, {childList:true, subtree:true});
        });
        const menu = page.locator(".grid");
        const started = () => page.locator("body > rgine-loading").waitFor({state:"hidden"});
        const open = async address => {
            await page.goto("about:blank");
            await page.goto(`${base}/?backend=${backend}${address}`);
            await started();
        };
        const title = name => page.locator('[data-bind="title"]', {hasText:name});
        const cargo = title("Cargo Cove");
        const cloud = title("Cloudstep");

        await open("&game=cargo-cove&utm_source=elsewhere");
        await cargo.waitFor();
        assert.deepEqual(await page.evaluate(() => [menus, panels]), [0, 0], "neither the menu nor a second indicator shows");
        const shown = await page.evaluate(() => progress);
        assert(shown.every((value, at) => !at || value >= shown[at - 1]), "the bar never moves back: " + shown);
        // The link opens its game once, so the menu stays when the player returns to it.
        await page.keyboard.press("Escape");
        await menu.waitFor();
        await page.waitForTimeout(300 * patience);
        assert(await menu.isVisible());

        // The hash wins over the query, and a changed one opens another game.
        await open("&game=cargo-cove#game=cloudstep");
        await cloud.waitFor();
        await page.evaluate(() => { window.kept = true; location.hash = "elsewhere=1&game=cloudstep"; });
        await page.waitForTimeout(300);
        assert(await page.evaluate(() => window.kept), "an equal value keeps the game running");
        await page.evaluate(() => { location.hash = "game=cargo-cove"; });
        await cargo.waitFor();

        for (const address of ["", "&game=no-such-game", "&game=" + "x".repeat(1025)]) {
            warnings.length = 0;
            await open(address);
            await menu.waitFor();
            assert.equal(warnings.some(text => text.includes("too long")), address.length > 1025);
        }
        assert.deepEqual(errors, []);
        await page.close();
        console.log(backend, "address parameters passed");
    }
} finally {
    await browser?.close();
    server.close();
}
