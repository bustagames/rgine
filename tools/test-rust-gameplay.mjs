// Exercise a Rust-owned scene in a packaged browser player.
import {hostBuild, launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {resolve} from "node:path";

const directory = resolve(process.argv[2]);
const {server, base} = await hostBuild(directory);
const browser = await launchChrome();

try {
    for (const mode of ["webgl2", "webgpu"]) {
        const context = await browser.newContext({viewport:{width:640,height:400}});
        const page = await context.newPage();
        page.setDefaultTimeout(15000 * patience);
        await page.route("**/rgine_render.js", async route => {
            const response = await route.fetch();
            const source = await response.text();
            await route.fulfill({response, body:source.replace(/^(\s+)snapshot\(\) \{/m,
                "$1snapshot() {\n        window.rgineProbe = () => JSON.parse(this.raw_snapshot());\n" +
                "        return this.raw_snapshot();\n    }\n    raw_snapshot() {")});
        });
        await page.goto(`${base}/?backend=${mode}`);
        const canvas = page.locator("canvas[data-backend]");
        await canvas.waitFor();
        assert.equal(await canvas.getAttribute("data-backend"),
            mode === "webgl2" ? "Gl" : "BrowserWebGpu");
        const snapshot = () => page.evaluate(() => window.rgineProbe?.() ?? null);
        async function until(count) {
            for (const end = Date.now() + 15000 * patience; Date.now() < end;
                 await page.waitForTimeout(20)) {
                const game = await snapshot();
                if (game?.state?.presses === count) return game;
            }
            throw Error(`${mode}: expected ${count} presses, got ${JSON.stringify(await snapshot())}`);
        }
        await until(0);
        await page.mouse.click(84, 94);
        const game = await until(1);
        assert.equal(game.modules.main.presses, 1);
        console.log(`${mode}: Rust scene entry, HUD input and module state passed`);
        await context.close();
    }
} finally {
    await browser.close();
    await new Promise(resolve => server.close(resolve));
}
