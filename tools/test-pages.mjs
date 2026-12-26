// Open the home page and the built gallery as GitHub Pages serves it: below a subpath, with
// directory indexes and no special headers.
import {launchChrome} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {createServer} from "node:http";
import {readFile} from "node:fs/promises";
import {extname, join, normalize} from "node:path";

const site = process.argv[2] ?? "target/pages/site";
const mount = "/rgine/";
const types = {".html":"text/html", ".css":"text/css", ".js":"text/javascript", ".wasm":"application/wasm", ".json":"application/json", ".svg":"image/svg+xml", ".png":"image/png"};
const server = createServer(async (request, response) => {
    let path = normalize(new URL(request.url, "http://localhost").pathname);
    if (!path.startsWith(mount)) return response.writeHead(404).end();
    if (path.endsWith("/")) path += "index.html";
    try {
        const bytes = await readFile(join(site, path.slice(mount.length)));
        response.writeHead(200, {"content-type":types[extname(path)] ?? "application/octet-stream"}).end(bytes);
    } catch {
        response.writeHead(404).end();
    }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const base = "http://127.0.0.1:" + server.address().port;
const {versionLabel} = JSON.parse(await readFile(join(site, "play/project.json")));
let browser;
try {
    browser = await launchChrome();
    for (const mode of ["default", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:1100,height:700}});
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        page.on("response", response => {
            if (!response.ok() && !response.url().endsWith("/favicon.ico")) errors.push(response.url());
        });
        await page.goto(base + mount);
        const roadmap = page.locator('.roadmap-home .more');
        const next = page.locator('.roadmap-preview li').first();
        const nextVersion = await next.locator('strong').textContent();
        const nextTitle = await next.locator('span').textContent();
        assert.equal(await roadmap.getAttribute('href'), 'site/roadmap.html');
        await roadmap.click();
        await page.waitForURL(`${base}${mount}site/roadmap.html`);
        assert.deepEqual(await page.locator('.release-number').allTextContents(),
            ['0.2','0.3','0.4','0.5','0.6','0.7','0.8','0.9','1.0']);
        const nextRelease = page.locator('.release').filter({has: page.getByText(nextVersion, {exact:true})});
        assert.equal(await nextRelease.locator('h3').textContent(), nextTitle);
        await page.goto(base + mount);
        const links = await page.locator("nav a").evaluateAll(all => all.map(link => link.href));
        const pages = [page.url(), ...links.filter(link => link.startsWith(base))];
        assert.equal(pages.length, 4, "home page and its sub-pages");
        for (const [index, url] of pages.entries()) {
            await page.goto(url);
            const icon = await page.locator('link[rel="icon"]').getAttribute("href");
            assert.equal(new URL(icon, url).pathname, `${mount}assets/logo.svg`);
            for (const width of [1100, 768, 390, 320]) {
                await page.setViewportSize({width, height:700});
                for (const image of await page.locator("img").all()) await image.evaluate(node => node.decode());
                assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${url} scrolls sideways at ${width}`);
                if (!index) {
                    const button = await page.locator(".play").boundingBox();
                    assert(button.y + button.height < 640, "play button is below the first screen");
                    const github = page.locator(".hero-actions .source");
                    const source = await github.boundingBox();
                    assert.equal(await github.getAttribute("href"), "https://github.com/ricardobusta/rgine");
                    assert(source.y + source.height < 700, "GitHub button is below the first screen");
                    if (width > 640) {
                        assert(Math.abs(source.y - button.y) < 2, "hero buttons are not side by side");
                    } else {
                        assert(source.y >= button.y + button.height, "hero buttons overlap on mobile");
                    }
                }
                if (process.argv[3]) await page.screenshot({path:join(process.argv[3], `page${index}-${width}.png`), fullPage:true});
            }
        }
        await page.goto(base + mount);
        await page.setViewportSize({width:1100, height:700});
        await page.locator(".play").click();
        await page.waitForURL(`${base}${mount}play/`);
        if (mode !== "default") await page.goto(`${base}${mount}play/?backend=${mode}`);
        await page.locator("canvas[data-backend]").waitFor({timeout:20000});
        const label = page.locator("#version");
        assert.equal(await label.textContent(), versionLabel);
        const checkCorner = async () => {
            const box = await label.boundingBox();
            assert.equal(await label.innerText(), versionLabel, "a HUD style changed the label");
            assert(box.x < 20 && box.y + box.height > 680, "label left the bottom-left corner");
        };
        await checkCorner();
        if (process.argv[3]) await page.screenshot({path:join(process.argv[3], `pages-menu-${mode}.png`)});
        // Any first entry will do, so that menu changes do not affect this check.
        await page.locator("main [data-action]").first().click();
        await page.waitForTimeout(1500);
        await checkCorner();
        if (process.argv[3]) await page.screenshot({path:join(process.argv[3], `pages-sample-${mode}.png`)});
        assert.deepEqual(errors, []);
        console.log(`${mode}: ${await page.locator("canvas").getAttribute("data-backend")}, ${versionLabel}`);
        await page.close();
    }
} finally {
    await browser?.close();
    server.close();
}
