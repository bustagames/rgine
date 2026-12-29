// Open the home page and the built gallery as GitHub Pages serves it: below a subpath, with
// directory indexes and no special headers.
import {launchChrome} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {createServer} from "node:http";
import {readFile, readdir} from "node:fs/promises";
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
const latestTag = "v0.9.1+abc1234";
let browser;

async function checkLanguages() {
    const source = await readFile(join(site, "index.html"), "utf8");
    const keys = [...new Set([...source.matchAll(/data-l10n(?:-\w+)?="(\w+)"/g)].map(match => match[1]))].sort();
    const files = await readdir(join(site, "site/languages"));
    const texts = {};
    for (const file of files) {
        const tag = file.replace(/\.json$/, "");
        texts[tag] = JSON.parse(await readFile(join(site, "site/languages", file), "utf8"));
        assert.deepEqual(Object.keys(texts[tag]).sort(), keys, `${file} and index.html have different keys`);
    }
    const open = async (locale, context) => {
        context ??= await browser.newContext({locale, viewport:{width:1100, height:700}});
        await context.route("https://api.github.com/**", route => route.abort());
        const page = await context.newPage();
        await page.goto(base + mount);
        await page.waitForFunction(() => document.querySelector(".language select")?.value
            && !document.documentElement.classList.contains("translating"));
        return {context, page, lang:await page.locator("html").getAttribute("lang")};
    };
    for (const [locale, expected] of [["pt-PT", "pt-BR"], ["fr-CA", "fr"], ["zh-CN", "zh-Hans"], ["fi-FI", "en"]]) {
        const {context, lang} = await open(locale);
        assert.equal(lang, expected, `${locale} should open in ${expected}`);
        await context.close();
    }
    const {context, page} = await open("de-DE");
    assert.equal(await page.locator("h2").first().textContent(), texts.de.idea);
    const list = page.locator(".language select");
    assert.deepEqual((await list.locator("option").evaluateAll(all => all.map(option => option.value))).sort(),
        ["en", ...Object.keys(texts)].sort());
    for (const tag of Object.keys(texts)) {
        await list.selectOption(tag);
        await page.waitForFunction(tag => document.documentElement.lang === tag, tag);
        assert.equal(await page.title(), texts[tag].title);
        assert.equal(await page.locator("html").getAttribute("dir"), tag === "ar" ? "rtl" : "ltr");
        for (const width of [1100, 768, 390, 320]) {
            await page.setViewportSize({width, height:700});
            assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${tag} scrolls sideways at ${width}`);
            if (process.argv[3]) await page.screenshot({path:join(process.argv[3], `home-${tag}-${width}.png`), fullPage:true});
        }
        await page.setViewportSize({width:1100, height:700});
    }
    await list.selectOption("en");
    await page.waitForFunction(() => document.documentElement.lang === "en");
    assert.equal(await page.locator("h2").first().textContent(), "From idea to playable build");
    const again = await open("de-DE", context);
    assert.equal(again.lang, "en", "the visitor's choice should stay");
    await context.close();
}

try {
    browser = await launchChrome();
    await checkLanguages();
    for (const mode of ["default", "webgl2"]) {
        const page = await browser.newPage({viewport:{width:1100,height:700}});
        await page.route("https://api.github.com/repos/bustagames/rgine/releases/latest", route =>
            route.fulfill({json:{tag_name:latestTag}, headers:{"access-control-allow-origin":"*"}}));
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        page.on("response", response => {
            if (!response.ok() && !response.url().endsWith("/favicon.ico")) errors.push(response.url());
        });
        await page.goto(base + mount);
        const release = page.locator("#engine-release");
        const samples = page.locator("#samples-build");
        await page.waitForFunction(({engine, gallery}) =>
            document.querySelector("#engine-release")?.textContent === engine &&
            document.querySelector("#samples-build")?.textContent === gallery,
            {engine:latestTag.slice(1).split("+")[0], gallery:versionLabel.replace(/^RGine /, "")}, {timeout:5000});
        assert.equal(await release.getAttribute("href"), `https://github.com/bustagames/rgine/releases/tag/${encodeURIComponent(latestTag)}`);
        assert.equal(await release.getAttribute("title"), latestTag.slice(1));
        const changelog = page.locator(".hero-release").getByRole("link", {name:"What’s new", exact:true});
        const changelogUrl = await changelog.getAttribute("href");
        assert.equal(changelogUrl, "site/changelog.html");
        const roadmap = page.locator('.roadmap-home .more');
        const next = page.locator('.roadmap-preview li').first();
        const nextVersion = await next.locator('strong').textContent();
        const nextTitle = await next.locator('span').textContent();
        const versions = await page.locator('.roadmap-preview strong').allTextContents();
        assert.equal(await roadmap.getAttribute('href'), 'site/roadmap.html');
        await roadmap.click();
        await page.waitForURL(`${base}${mount}site/roadmap.html`);
        assert.deepEqual(await page.locator('.release-number').allTextContents(),
            ['0.4','1.0']);
        for (const version of versions) {
            assert.equal(await page.locator('.release-number', {hasText:version}).count(), 1, `${version} is not on the roadmap`);
        }
        const nextRelease = page.locator('.release').filter({has: page.getByText(nextVersion, {exact:true})});
        assert.equal(await nextRelease.locator('h2').textContent(), nextTitle);
        await page.goto(base + mount);
        const links = await page.locator("nav a").evaluateAll(all => all.map(link => link.href));
        const pages = [page.url(), ...links.filter(link => link.startsWith(base))];
        assert.equal(pages.length, 4, "home page and its sub-pages");
        pages.push(new URL(changelogUrl, page.url()).href);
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
                    const start = page.locator(".hero-actions .source");
                    const source = await start.boundingBox();
                    assert.equal(await start.getAttribute("href"), "site/start.html");
                    assert(source.y + source.height < 700, "start button is below the first screen");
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
        const galleryIcon = page.locator('link[rel="icon"]');
        const iconUrl = new URL(await galleryIcon.getAttribute("href", {timeout:5000}), page.url());
        const logoName = new Map([
            [`${mount}assets/logo.svg`, "logo.svg"],
            [`${mount}play/favicon.png`, "logo.png"],
        ]).get(iconUrl.pathname);
        assert.equal(iconUrl.origin, base);
        assert(logoName, "the gallery should link to the default Rgine icon");
        const icon = await page.request.get(iconUrl.href);
        assert.equal(icon.status(), 200);
        assert.equal(icon.headers()["content-type"], types[extname(logoName)]);
        assert.deepEqual(await icon.body(), await readFile(new URL(`../assets/${logoName}`, import.meta.url)));
        await galleryIcon.evaluate(async link => {
            const image = new Image();
            image.src = link.href;
            await image.decode();
        });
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
