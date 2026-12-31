import init, { Player, take_panic } from "./rgine_render.js";
import {openSaves} from "./saves.js";
import {errorWindow} from "./errors.js";
import {buttonFeedback, queuePointer, validateControls, virtualControls} from "./controls.js";
import {soundMemory} from "./sounds.js";
import {scaleHud, setUiScale} from "./ui-scale.js";
import {addTextIcons, setText, setTextIcons} from "./text.js";
import {followOrientation} from "./turn-hint.js";
import {counter, hidePageLoading, pageLoading, phases} from "./loading.js";
import {bundleFormat, fetchContent, plaintextAddress, prepare, preload, readBody, transfer} from "./stream.js";

const canvas = document.querySelector("canvas");
const hud = document.querySelector("main");
const status = document.querySelector("#status");
const safeProbe = document.createElement("div");
safeProbe.setAttribute("aria-hidden", "true");
safeProbe.style.cssText = "position:fixed;left:0;top:0;width:0;height:0;box-sizing:content-box;" +
    "visibility:hidden;pointer-events:none;overflow:hidden;" +
    "padding:var(--rgine-safe-top) var(--rgine-safe-right) " +
    "var(--rgine-safe-bottom) var(--rgine-safe-left)";
document.body.append(safeProbe);
const allowedTags = new Set("div section span button strong em br p h1 h2 h3 small label output style".split(" "));
const allowedAttributes = new Set("style class data-action data-bind data-capture data-release data-visible data-move data-stick data-deadzone data-floating data-button data-button-feedback data-button-sound data-look data-l10n data-locale data-presentation data-prompt data-player data-controls data-fake-reward data-fake-review data-service-diagnostic data-safe-area data-camera-area data-image data-image-fill data-fill-amount data-fill-angle data-fill-sweep data-opacity data-reference data-shift data-selectable aria-label aria-live role".split(" "));
const OPEN_CONTROLS = "open controls";
const fakeRewardStatuses = new Set(["accepted", "confirmed", "cancelled", "closed", "failed", "unavailable"]);
const fakeReviewStatuses = new Set(["accepted", "cancelled", "closed", "failed", "unavailable"]);

function parseHud(bytes, actions, localization) {
    const template = document.createElement("template");
    template.innerHTML = new TextDecoder().decode(bytes);
    for (const node of template.content.querySelectorAll("*")) {
        if (!allowedTags.has(node.localName) || node.namespaceURI !== "http://www.w3.org/1999/xhtml") {
            throw Error("Unsupported HUD element " + node.localName);
        }
        for (const name of node.getAttributeNames()) {
            if (!allowedAttributes.has(name)) throw Error("Unsupported HUD attribute " + name);
        }
        if (node.hasAttribute("data-safe-area")) {
            if (!["div", "section"].includes(node.localName) || node.getAttribute("data-safe-area") ||
                node.parentElement?.closest("[data-safe-area]")) {
                throw Error("data-safe-area requires a non-nested div or section");
            }
        }
        if (node.hasAttribute("data-camera-area") && !/^[A-Za-z0-9_:.-]{1,128}$/.test(node.dataset.cameraArea)) {
            throw Error("data-camera-area needs a name of letters, digits, _, :, - or .");
        }
        if (node.hasAttribute("data-locale")) {
            if (node.localName !== "button") throw Error("data-locale must be set on a button");
            if (!localization?.locales[node.dataset.locale]) {
                throw Error("HUD selects an unavailable locale " + node.dataset.locale);
            }
        }
        if (node.hasAttribute("data-fake-reward") &&
            (node.localName !== "button" || !fakeRewardStatuses.has(node.dataset.fakeReward))) {
            throw Error("Invalid fake reward button");
        }
        if (node.hasAttribute("data-fake-review") &&
            (node.localName !== "button" || !fakeReviewStatuses.has(node.dataset.fakeReview))) {
            throw Error("Invalid fake review button");
        }
        if (node.hasAttribute("data-service-diagnostic") &&
            node.dataset.serviceDiagnostic !== "last_callback") {
            throw Error("Invalid service diagnostic");
        }
        if (node.hasAttribute("data-controls") && (node.localName !== "button" || node.hasAttribute("data-action"))) {
            throw Error("data-controls requires a button without data-action");
        }
        if (node.hasAttribute("data-player") &&
            (!/^[1-8]$/.test(node.dataset.player) || !node.hasAttribute("data-prompt"))) {
            throw Error("data-player names the player of a data-prompt");
        }
    }
    validateControls(template.content, actions);
    return template.content;
}

const LOCALE_VERSION = 3;

function imageFillClip(mode, amount, degrees, backwards) {
    if (amount === 0) return "inset(100%)";
    if (amount === 1) return "inset(0)";
    const rest = (1 - amount) * 100 + "%";
    switch (mode) {
        case "left": return `inset(0 ${rest} 0 0)`;
        case "right": return `inset(0 0 0 ${rest})`;
        case "top": return `inset(0 0 ${rest} 0)`;
        case "bottom": return `inset(${rest} 0 0 0)`;
    }
    const direction = backwards ? -1 : 1;
    const turn = angle => ((angle % 1) + 1) % 1;
    const start = turn(degrees / 360);
    const edge = angle => {
        const radians = 2 * Math.PI * angle;
        const x = Math.sin(radians), y = -Math.cos(radians);
        const length = 50 / Math.max(Math.abs(x), Math.abs(y));
        return [50 + x * length, 50 + y * length];
    };
    const corners = [.125, .375, .625, .875]
        .map(angle => ({angle, along:turn((angle - start) * direction)}))
        .filter(({along}) => along > 0 && along < amount)
        .sort((a, b) => a.along - b.along);
    const points = [[50,50], edge(start), ...corners.map(({angle}) => edge(angle)),
        edge(start + amount * direction)];
    return "polygon(" + points.map(([x,y]) => `${x}% ${y}%`).join(",") + ")";
}

function localizeHud(root, localization, selectedTag) {
    const elements = root.querySelectorAll("[data-l10n]");
    if (!localization) {
        if (elements.length) throw Error("HUD uses data-l10n but game.toml has no localization catalogs");
        return;
    }
    const tag = localization.locales[selectedTag] ? selectedTag : localization.default;
    const locale = localization.locales[tag];
    const fallback = localization.locales[localization.fallback];
    document.documentElement.lang = tag;
    root.lang = tag;
    root.dir = locale.direction;
    for (const button of root.querySelectorAll("[data-locale]")) {
        button.setAttribute("aria-pressed", String(button.dataset.locale === tag));
    }
    for (const element of elements) {
        const key = element.dataset.l10n;
        const message = locale.messages[key] ?? fallback.messages[key];
        if (message === undefined) throw Error(`Missing localization key ${key} in ${tag} and fallback catalog`);
        setText(element, message);
    }
}

// The game's language for a player who prefers these, best first. Another region or
// script of a language is better than the next language. Localization::preferred has
// the same rules for native players.
function preferredLocale(localization, languages = navigator.languages) {
    const read = tag => {
        try { return new Intl.Locale(tag).maximize(); } catch { return undefined; }
    };
    const own = Object.keys(localization.locales).map(tag => ({tag, locale:read(tag)}));
    for (const wanted of languages.map(read)) {
        if (!wanted) continue;
        const score = ({locale}) => 2 * (locale.script === wanted.script) + (locale.region === wanted.region);
        const [best] = own.filter(({locale}) => locale?.language === wanted.language)
            .sort((a, b) => score(b) - score(a));
        if (best) return best.tag;
    }
    return localization.default;
}

// Values that the page's address gives to the parameters in game.toml. The hash
// wins over the query. Other names belong to the page or to whoever linked it.
const MAX_PARAMETER_BYTES = 1024;
function addressParameters(declared = []) {
    const {search, hash} = new URL(location.href);
    const found = new Map();
    for (const part of [search, hash]) {
        const values = new URLSearchParams(part.slice(1));
        for (const name of declared) {
            const value = values.get(name);
            if (value === null) continue;
            if (new TextEncoder().encode(value).length > MAX_PARAMETER_BYTES) {
                console.warn(`The address parameter ${name} is too long, so the game does not receive it`);
            } else {
                found.set(name, value);
            }
        }
    }
    return Object.fromEntries([...found].sort(([a], [b]) => a < b ? -1 : 1));
}

async function fetchFile(path) {
    const response = await fetch(path);
    if (!response.ok) throw new Error("Could not load " + path);
    return response;
}

// Shared by the error window and the game loop. Before a project loads there is
// no game, and the window shows the wording meant for players.
const host = {stopped:false};
// Ten frames, the default, can all belong to the graphics library.
Error.stackTraceLimit = 50;
const errors = errorWindow({
    isRelease: () => host.project?.buildProfile !== "development" && !host.project?.livePreview,
    reportEmail: () => host.project?.reportEmail,
    gameName: () => host.project?.name,
    describe(error, count) {
        const panic = error instanceof WebAssembly.RuntimeError || error?.panic ? take_panic() ?? host.panic : undefined;
        if (panic) host.panic = panic;
        const code = panic ? "RG-PANIC" : error?.code ?? "RG-PAGE";
        const message = panic ?? String(error?.message ?? error);
        const trace = error?.code && !panic ? undefined : error?.stack;
        let details;
        // A panic leaves the game object unusable, so describe only the build.
        if (host.game && !host.panic) {
            details = host.game.failure_report(code, message, BigInt(count), navigator.userAgent, trace);
        } else {
            const {buildId = "unknown", buildProfile = "development", revision = "unknown", engine,
                target, applicationVersion, buildNumber} = host.project ?? {};
            details = [`${code}: ${message}`, `Occurrences: ${count}`, `Build: ${buildId} (${buildProfile})`,
                ...(target ? [`Target: ${target}`] : []),
                ...(applicationVersion ? [`Version: ${applicationVersion}${buildNumber ? ` (${buildNumber})` : ""}`] : []),
                `Project: ${revision}`, `Engine: ${engine?.version ?? engine?.commit ?? "unknown"}`,
                `Platform: web, ${navigator.userAgent}`,
                ...host.position ? [host.position] : [], ...trace ? ["Stack:", trace] : []].join("\n");
        }
        return {code, message, details};
    },
    onOpen() { host.pause?.(); },
    onResume(context) { host.resume?.(context); },
    onQuit() { host.stopped = true; },
    onError(entry) { host.report?.(entry); }
});

function fail(error) {
    const fatal = error instanceof WebAssembly.RuntimeError || error?.code === "RG-GRAPHICS";
    errors.report(error, {resumable:!!host.resume && !host.panic && !fatal});
    status.hidden = true;
    hidePageLoading();
}
window.addEventListener("error", event => {
    // Resource and cross-origin script errors carry no error object.
    if (event.error) fail(event.error);
});
window.addEventListener("unhandledrejection", event => fail(event.reason));
function graphicsError(message, reason) {
    fail({code:"RG-GRAPHICS", message:message + (reason ? ": " + reason : "")});
}
const lostGraphics = reason => graphicsError("The browser lost the graphics device", reason);
canvas.addEventListener("webglcontextlost", event => lostGraphics(event.statusMessage));
if (globalThis.GPUAdapter) {
    const requestDevice = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function(...options) {
        const device = await requestDevice.apply(this, options);
        device.lost.then(info => lostGraphics(info.message));
        // Without a listener the browser only writes a console warning.
        device.addEventListener("uncapturederror",
            event => graphicsError("The graphics device rejected a command", event.error.message));
        return device;
    };
}

async function start() {
    status.textContent = "Loading…";
    status.dataset.state = "loading";
    // Read the player at once, because the preview server sends one file at a
    // time. Its size counts once the project names the total.
    let early = 0;
    let received = bytes => { early += bytes; };
    const wasm = fetchFile("rgine_render_bg.wasm");
    const ready = wasm.then(response => {
        // Compile the original, which the browser can cache, and count a copy.
        const copy = response.clone();
        return Promise.all([init({module_or_path:response}), readBody(copy, bytes => received(bytes), false)]);
    });
    // A failure is reported where the player is needed below.
    ready.catch(() => {});
    let project = await (await fetchFile("project.json")).json();
    host.project = project;
    bundleFormat(project);
    setTextIcons(project.icons);
    document.title = project.name;
    if (project.versionLabel) {
        const label = document.createElement("small");
        label.id = "version";
        label.textContent = project.versionLabel;
        document.body.append(label);
    }
    const requestedLocale = new URL(location.href).searchParams.get("locale");
    const queryLocale = project.localization?.locales[requestedLocale] ? requestedLocale : undefined;
    let selectedLocale = queryLocale ?? (project.localization && preferredLocale(project.localization));
    const parameters = addressParameters(project.parameters);
    const launched = Object.keys(parameters).length > 0;
    // A new hash does not load the page again, so do it for the game.
    const linked = JSON.stringify(parameters);
    window.addEventListener("hashchange", () => {
        if (JSON.stringify(addressParameters(project.parameters)) !== linked) location.reload();
    });
    function validateMedia(doc, name, bytes) {
        if (Object.entries(doc.assets).some(([id,asset])=>id.startsWith("ui-") && asset.path===name)) {
            parseHud(bytes,doc.actions,doc.localization);
        }
    }
    const gl = new URL(location.href).searchParams.get("backend") === "webgl2";
    const phase = phases(pageLoading);
    // The player and the first scene arrive together, so they share one count.
    // The preview names no size, but its server does.
    const playerBytes = project.playerBytes ?? Number((await wasm).headers.get("content-length"));
    received = counter(playerBytes + project.stream.bootstrapBytes, phase(launched ? .5 : .8));
    received(early);
    const game = await prepare(project,project.stream.bootstrap,validateMedia,
        async (files,index,decoded)=>{
            await ready;
            return Player.start(canvas,files,42,gl,index,!!project.livePreview,decoded);
        }, {received, phase});
    host.game = game;
    game.set_identity(JSON.stringify(project));
    const verbose = !!project.livePreview || project.buildProfile === "development";
    function forwardLog() {
        const records = game.take_log();
        if (!records) return;
        for (const {level, text} of JSON.parse(records)) {
            console[{debug:"debug", info:"info", warning:"warn", error:"error"}[level]](text);
            host.report?.({details:text});
        }
    }
    let spritePath, spriteTransfer;
    function streamSpriteTexture() {
        if (!project.spriteTextures) return;
        const path = game.sprite_texture_path();
        if (spritePath === path) return;
        spritePath = path;
        spriteTransfer?.abort();
        const hash = project.spriteTextures[path];
        if (!path || !/^[0-9a-f]{64}$/.test(hash)) return;
        const controller = new AbortController();
        spriteTransfer = controller;
        fetchContent(project,hash,controller.signal).then(bytes=>{
            if (!controller.signal.aborted)
                game.supply_sprite_texture(path,plaintextAddress(project,hash),bytes);
        }).catch(error=>{
            if (!controller.signal.aborted) console.warn("Using portable sprite texture",error);
        });
    }
    let pending, reloading = false, preloading;
    // Hand a finished preload over between ticks, because a waiting tick owns
    // the transferred sources.
    function advancePreload() {
        const paths = game.preload_request();
        const key = paths.join("\n");
        if (preloading && preloading.key !== key) {
            preloading.controller.abort();
            preloading = undefined;
        }
        if (preloading?.batch) {
            const {files, decoded, failure} = preloading.batch;
            preloading = undefined;
            game.finish_preload(paths,files,decoded,failure);
        } else if (key && !preloading) {
            const load = preloading = {key, controller:new AbortController()};
            preload(project,paths,validateMedia,load.controller.signal).then(batch=>{ load.batch = batch; });
        }
    }
    const lifecycle = [];
    // `report` shows a transfer on the page's own indicator, which is still visible.
    function advance(input, report) {
        const serialized = JSON.stringify(input);
        try {
            game.step(serialized);
        } catch (error) {
            // A panic leaves the game object unusable, also for its log.
            if (error instanceof WebAssembly.RuntimeError) throw error;
            if (verbose) forwardLog();
            if (!error.assetPaths?.length) throw error;
            pending = new AbortController();
            canvas.dataset.loading = "true";
            return transfer(game,project,serialized,error,validateMedia,pending,report).finally(()=>{
                pending = undefined;
                delete canvas.dataset.loading;
            });
        }
    }
    let saves, checkpointWritable = false, restoreError;
    function saveError(error) {
        console.warn("Browser save storage unavailable", error);
        canvas.dataset.save = "unavailable";
        let warning = document.querySelector("#storage-warning");
        if (!warning) {
            warning = document.createElement("output");
            warning.id = "storage-warning";
            warning.style.cssText = "position:fixed;bottom:0;right:0;padding:4px 8px;background:#211c31;color:white;font-size:12px;pointer-events:none";
            document.body.append(warning);
        }
        warning.textContent = "Progress or settings cannot be saved";
    }
    async function saveCheckpoint(payload) {
        if (!checkpointWritable || !payload) return;
        canvas.dataset.save = "pending";
        try {
            await saves.checkpoint(payload);
            canvas.dataset.save = "saved";
        } catch (error) { saveError(error); }
    }
    if (project.saveId) {
        try {
            saves = await openSaves(project.saveId);
        } catch (error) { saveError(error); }
    }
    if (saves) {
        if (project.localization) {
            try {
                // Only a language that the player selected has a tag. Versions 1 and 2 also
                // saved the default without a choice, so that one does not count.
                const preference = await saves.migrate("locale", LOCALE_VERSION, (version,payload) => {
                    if (version === 0) return {tag:null};
                    const tag = version === 1 ? payload : payload?.tag;
                    if (version <= 2) {
                        return {tag:typeof tag === "string" && project.localization.locales[tag]
                            && tag !== project.localization.default ? tag : null};
                    }
                    throw new Error("Unsupported locale save version " + version);
                });
                if (!queryLocale && project.localization.locales[preference.payload?.tag]) {
                    selectedLocale = preference.payload.tag;
                }
            } catch (error) { saveError(error); }
        }
        try {
            const payload = await saves.loadCheckpoint();
            if (payload !== undefined && await advance({saved:payload}) === false) {
                throw new Error("Checkpoint restore was cancelled");
            }
            checkpointWritable = true;
            if (payload !== undefined) {
                await saveCheckpoint(JSON.parse(game.snapshot()).checkpoint);
            }
        } catch (error) {
            saveError(error);
            // Storage may be denied, but a script that fails on a save is a defect.
            if (verbose && error.code) restoreError = error;
        }
    }
    if (launched) {
        // The tick was rolled back if it fails, so the game starts without its link.
        try {
            await advance({parameters}, phase);
        } catch (error) {
            if (error instanceof WebAssembly.RuntimeError) throw error;
            console.warn("The game rejected the parameters in the address", error);
            if (verbose && error.code) restoreError ??= error;
        }
    }
    canvas.dataset.backend = game.backend();
    delete status.dataset.state;
    status.hidden = true;

    const held = new Map();
    const drags = new Map();
    const touching = (...codes) => Number([...held.values()].some(code => codes.includes(code)));
    const serviceCallbacks = [];
    let pendingReward;
    let pendingReview;
    const sounds = soundMemory(() => game.audio_limit(), used => { if (!host.panic) game.track_audio(used); });
    const spatialSources = new Map();
    const controls = virtualControls(hud, action, activateAudio, playButtonSound);
    const feedback = buttonFeedback(hud);
    const pointers = [];
    const look = [0, 0];
    let viewport;
    let pixelViews;
    let hasPlayArea = false;
    let pixelRatio;
    // Areas that moved since the last tick, for its input.
    let cameraAreas = {};
    let audio;
    let lastSoundEvent;
    let music;
    let scene;
    if (project.localization) game.set_hud_locale(selectedLocale);
    let canvasHud = game.canvas_hud();
    let lastTime = performance.now();
    let accumulated = 0;
    let inputMenu;
    let padsConnected = 0;
    let mouseDown = 0;
    if (project.inputBindings) {
        const {inputSettings} = await import("./input-settings.js");
        inputMenu = await inputSettings(game, saves, clearInput);
    }

    function resize() {
        const ratio = devicePixelRatio || 1;
        pixelViews = game.has_pixel_views();
        const style = getComputedStyle(safeProbe);
        const safe = [style.paddingTop, style.paddingRight, style.paddingBottom, style.paddingLeft]
            .map(value => Math.max(0, Math.round(parseFloat(value) || 0)));
        if (safe[0] + safe[2] >= innerHeight) safe[0] = safe[2] = 0;
        if (safe[1] + safe[3] >= innerWidth) safe[1] = safe[3] = 0;
        controls.clear();
        canvas.removeAttribute("style");
        const size = (length, scale) => Math.max(1, Math.round(length * scale));
        if (pixelViews) {
            // One canvas pixel per device pixel keeps every texel the same size.
            const width = innerWidth;
            viewport = {width, height:innerHeight, insets:safe};
            canvas.width = size(width, ratio);
            canvas.height = size(innerHeight, ratio);
            Object.assign(canvas.style, {width:canvas.width / ratio + "px", height:canvas.height / ratio + "px",
                imageRendering:"pixelated"});
        } else {
            viewport = {width:canvas.clientWidth, height:canvas.clientHeight, insets:safe};
            canvas.width = size(canvas.clientWidth, Math.min(ratio, 2));
            canvas.height = size(canvas.clientHeight, Math.min(ratio, 2));
        }
        pixelRatio = ratio;
        const region = game.play_region(viewport.width, viewport.height, new Uint32Array(safe));
        hasPlayArea = !!region;
        const [, , hudWidth, hudHeight] = region ?? [0, 0, viewport.width, viewport.height];
        setUiScale(game.ui_scale(hudWidth, hudHeight), region);
        const hudScale = pixelViews ? ratio : canvas.width / Math.max(1, canvas.clientWidth);
        game.set_hud_insets(...safe.map(value => Math.round(value * hudScale)), hudScale);
    }
    resize();
    window.addEventListener("resize", resize);

    function action(name) {
        if (name === OPEN_CONTROLS) inputMenu?.show();
        else game.input_action(name);
    }
    function sampleGamepads() {
        let pads;
        try { pads = Array.from(navigator.getGamepads?.() ?? []); }
        catch { pads = []; }
        pads = pads.filter(pad => pad?.connected);
        if (!pads.length && !padsConnected) return;
        padsConnected = pads.length;
        game.input_gamepads(JSON.stringify(pads.map(pad => ({index:pad.index, id:String(pad.id),
            standard:pad.mapping === "standard",
            buttons:Array.from(pad.buttons).slice(0, 256).map(button => button.pressed ? Math.max(.5, button.value || 1) : button.value || 0),
            axes:Array.from(pad.axes).slice(0, 256).map(value => Number.isFinite(value) ? value : 0)}))));
    }
    // Several buttons of one mouse share a pointer, so compare the whole set.
    function mouseButtons(event) {
        const buttons = event.type === "pointercancel" ? 0 : event.buttons;
        const pressed = [];
        for (const [bit, button] of [[1,0], [4,1], [2,2], [8,3], [16,4]]) {
            const down = !!(buttons & bit);
            if (down === !!(mouseDown & bit)) continue;
            if (down) pressed.push(button);
            else game.input_mouse(button, false);
        }
        mouseDown = buttons;
        return pressed;
    }
    function activateAudio() {
        audio ??= new AudioContext();
        if (audio.state === "suspended") audio.resume().catch(error => {
            console.warn("Audio is unavailable", error);
            canvas.dataset.audio = "unavailable";
        });
    }
    let clickBuffer;
    function playButtonSound(id) {
        if (!id || id === "none") return;
        activateAudio();
        if (id !== "default") {
            playSound(id).catch(fail);
            return;
        }
        if (!clickBuffer) {
            clickBuffer = audio.createBuffer(1, 720, 24000);
            const samples = clickBuffer.getChannelData(0);
            for (let i = 0; i < samples.length; i++) {
                const p = i / samples.length;
                samples[i] = Math.sin(2 * Math.PI * (35 * p - 9 * p * p)) * (1 - p) ** 4 * (4800 / 32768);
            }
        }
        if (!holdSound(clickBuffer)) return;
        const source = audio.createBufferSource();
        source.buffer = clickBuffer;
        source.connect(audio.destination);
        source.onended = () => {
            source.disconnect();
            sounds.release(clickBuffer);
        };
        source.start();
    }
    function decodedSound(id, cache = true) {
        const bytes = game.payload(id);
        if (!bytes) throw Error("Missing audio payload "+id);
        const path = project.assets[id]?.path;
        const hash = project.files[path];
        const decode = () => audio.decodeAudioData(bytes.slice().buffer);
        return cache ? sounds.load(id, hash, decode) : {hash, buffer:decode()};
    }
    // A source holds its samples until it ends. A full mixer drops the sound.
    function holdSound(buffer) {
        if (!sounds.admit(buffer)) {
            game.audio_overflow();
            return false;
        }
        sounds.hold(buffer);
        return true;
    }
    async function playSound(id, playback) {
        if (!audio || !id) return;
        const decoded = decodedSound(id, !playback);
        const revision = project.revision;
        const buffer = await decoded.buffer;
        // A sound may outlive its cache entry, but not a change to its source.
        if (playback ? revision !== project.revision : project.files[project.assets[id]?.path] !== decoded.hash) return;
        if (!holdSound(buffer)) return;
        const source = audio.createBufferSource();
        source.buffer = buffer;
        if (playback) {
            source.playbackRate.value = playback.pitch;
            const gain = audio.createGain();
            gain.gain.value = playback.gain;
            source.connect(gain).connect(audio.destination);
        } else {
            source.connect(audio.destination);
        }
        source.onended = () => {
            source.disconnect();
            sounds.release(buffer);
        };
        source.start();
        canvas.dataset.audio = audio.state;
    }
    function disposeVoice(voice) {
        if (!voice.source) return;
        voice.source.onended = null;
        sounds.release(voice.source.buffer);
        voice.source.stop();
        voice.source.disconnect();
        voice.panner.disconnect();
        voice.gain.disconnect();
    }
    async function startSpatialVoice(voice) {
        const {asset, id} = voice.mix;
        const decoded = decodedSound(asset);
        const original = await decoded.buffer;
        if (spatialSources.get(id) !== voice || project.files[project.assets[asset]?.path] !== decoded.hash) return;
        if (!decoded.mono) {
            if (original.numberOfChannels === 1) {
                decoded.mono = original;
            } else {
                const mono = audio.createBuffer(1, original.length, original.sampleRate);
                const output = mono.getChannelData(0);
                const left = original.getChannelData(0);
                const right = original.getChannelData(1);
                for (let i = 0; i < output.length; i++) output[i] = (left[i] + right[i]) * .5;
                decoded.mono = mono;
                if (sounds.get(asset) === decoded && sounds.admit(mono)) sounds.keep(decoded, mono);
            }
        }
        if (!holdSound(decoded.mono)) return;
        const source = audio.createBufferSource();
        const panner = audio.createStereoPanner();
        const gain = audio.createGain();
        source.buffer = decoded.mono;
        panner.pan.value = voice.mix.pan;
        gain.gain.value = voice.mix.gain;
        source.connect(panner).connect(gain).connect(audio.destination);
        Object.assign(voice, {source, panner, gain});
        source.onended = () => {
            source.disconnect();
            panner.disconnect();
            gain.disconnect();
            sounds.release(source.buffer);
            voice.source = undefined;
        };
        source.start();
        canvas.dataset.audio = audio.state;
    }
    function syncSpatialAudio(frame) {
        const seen = new Set();
        const assets = new Set();
        for (const mix of frame.audio?.voices ?? []) {
            seen.add(mix.id);
            assets.add(mix.asset);
            const voice = spatialSources.get(mix.id);
            if (voice) {
                if (voice.source && mix.pan !== voice.mix.pan) {
                    voice.panner.pan.setTargetAtTime(mix.pan, audio.currentTime, .01);
                }
                if (voice.source && mix.gain !== voice.mix.gain) {
                    voice.gain.gain.setTargetAtTime(mix.gain, audio.currentTime, .01);
                }
                voice.mix = mix;
            } else if (audio && mix.id === frame.tick) {
                const voice = {mix};
                spatialSources.set(mix.id, voice);
                startSpatialVoice(voice).catch(fail);
            }
        }
        for (const [id, voice] of spatialSources) {
            if (seen.has(id)) continue;
            disposeVoice(voice);
            spatialSources.delete(id);
            if (!assets.has(voice.mix.asset)) sounds.drop(voice.mix.asset);
        }
    }
    function syncMusic(frame) {
        const track = frame.music;
        const hash = track && project.files[project.assets[track.asset]?.path];
        if (music && (music.asset !== track?.asset || music.hash !== hash)) {
            if (music.source) {
                music.source.stop();
                music.source.disconnect();
                sounds.release(music.source.buffer);
            }
            music.gain.disconnect();
            music = undefined;
        }
        if (!track || !audio) return;
        if (!music) {
            const started = music = {asset:track.asset, hash, gain:audio.createGain()};
            started.gain.connect(audio.destination);
            // The playing source owns the decoded track, so skip the shared cache.
            decodedSound(track.asset, false).buffer.then(buffer => {
                if (music !== started || !holdSound(buffer)) return;
                started.source = audio.createBufferSource();
                started.source.buffer = buffer;
                started.source.loop = true;
                started.source.playbackRate.value = Number(!started.paused);
                started.source.connect(started.gain);
                started.source.start();
                canvas.dataset.music = started.asset;
            }).catch(fail);
        }
        music.gain.gain.value = track.gain;
        music.paused = frame.suspended;
        // A zero rate holds the position until play resumes.
        if (music.source) music.source.playbackRate.value = Number(!music.paused);
    }
    window.addEventListener("keydown", event => {
        if (errors.open || host.stopped) return;
        if (inputMenu?.open) {
            inputMenu.keydown(event);
            return;
        }
        if (pending) {
            if (event.code==="Escape") pending.abort();
            return;
        }
        // Native HTML activation owns Enter and Space on a focused HUD button.
        if ((hud.contains(event.target) || canvasControls.contains(event.target)) &&
            event.target.closest?.("button") &&
            ["Enter", "NumpadEnter", "Space"].includes(event.code)) {
            if (!event.repeat) activateAudio();
            return;
        }
        const used = game.input_key(event.code, event.key, true, event.repeat);
        if (used && inputMenu) event.preventDefault();
        if (["Space","ArrowUp","ArrowDown","ArrowLeft","ArrowRight"].includes(event.code)) event.preventDefault();
        if (!event.repeat) activateAudio();
    });
    window.addEventListener("keyup", event => {
        if (!host.panic) game.input_key(event.code, event.key, false, false);
    });
    function clearInput() {
        held.clear();
        drags.clear();
        pointers.length = 0;
        controls.clear();
        feedback.clear();
        // A panic leaves the game object unusable.
        if (!host.panic) game.input_clear();
        mouseDown = 0;
        look.fill(0);
    }
    let touch = false;
    window.addEventListener("pointerdown", event => { touch = event.pointerType === "touch"; }, true);
    window.addEventListener("blur", clearInput);
    document.addEventListener("visibilitychange", () => {
        if (document.hidden) clearInput();
        lastTime = performance.now();
        const event = {
            lifecycle: document.hidden ? "suspend" : "resume",
            calendar: Math.floor(Date.now() / 1000)
        };
        if (host.stopped) return;
        if (pending || reloading || errors.open) lifecycle.push(event);
        else step(event)?.catch(fail);
    });
    hud.addEventListener("pointerdown", event => {
        const button = event.target.closest("[data-move]");
        if (!button) return;
        activateAudio();
        if (button.localName === "button") playButtonSound(button.dataset.buttonSound ?? "default");
        button.setPointerCapture(event.pointerId);
        held.set(event.pointerId, button.dataset.move);
    });
    for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) {
        hud.addEventListener(type, event => held.delete(event.pointerId));
    }
    function selectHudLocale(tag) {
        selectedLocale = tag;
        game.set_hud_locale(selectedLocale);
        localizeHud(hud, project.localization, selectedLocale);
        for (const button of canvasControls.querySelectorAll("[data-rgine-locale]")) {
            button.setAttribute("aria-pressed", String(button.dataset.rgineLocale === selectedLocale));
        }
        if (saves) saves.replace("locale", LOCALE_VERSION, {tag:selectedLocale}).catch(saveError);
    }
    const canvasControls = document.querySelector("#canvas-controls");
    canvasControls.addEventListener("click", event => {
        if (pending || errors.open || host.stopped) return;
        const button = event.target.closest("[data-rgine-canvas-button]");
        if (!button) return;
        if (event.detail > 0) button.blur();
        activateAudio();
        playButtonSound(game.hud_button_tap(button.dataset.rgineCanvasButton));
        if (button.dataset.rgineLocale) selectHudLocale(button.dataset.rgineLocale);
        else if ("rgineControls" in button.dataset) inputMenu?.show();
        else if (button.dataset.rgineAction) action(button.dataset.rgineAction);
    });
    hud.addEventListener("click", event => {
        // A button keeps the focus only when the keyboard pressed it. After a
        // click, Space and Enter belong to the game again.
        const feedbackButton = event.target.closest("button,[data-button]");
        if (event.detail > 0) feedbackButton?.blur();
        if (feedbackButton && !feedback.accepts(feedbackButton, event)) return;
        if (feedbackButton && !(event.detail > 0 &&
            feedbackButton.matches("[data-button],[data-move]"))) {
            if (event.detail === 0) feedback.tap(feedbackButton);
            playButtonSound(feedbackButton.dataset.buttonSound ?? "default");
        }
        const fakeReward = event.target.closest("button[data-fake-reward]");
        if (fakeReward) {
            if (pendingReward && serviceCallbacks.length < 16) {
                serviceCallbacks.push({capability:"rewarded_ads", attempt:pendingReward.attempt,
                    status:fakeReward.dataset.fakeReward});
            }
            return;
        }
        const fakeReview = event.target.closest("button[data-fake-review]");
        if (fakeReview) {
            if (pendingReview && serviceCallbacks.length < 16) {
                serviceCallbacks.push({capability:"review_prompts", attempt:pendingReview.attempt,
                    status:fakeReview.dataset.fakeReview});
            }
            return;
        }
        const locale = event.target.closest("[data-locale]");
        if (locale) {
            selectHudLocale(locale.dataset.locale);
            return;
        }
        if (event.target.closest("[data-controls]")) {
            inputMenu?.show();
            return;
        }
        const button = event.target.closest("[data-action]");
        if (!button) return;
        if (button.hasAttribute("data-button") && event.detail > 0) return;
        activateAudio();
        action(button.dataset.action);
        if (button.hasAttribute("data-capture") && event.pointerType === "mouse") {
            canvas.requestPointerLock?.()?.catch(error => console.warn(error));
        }
    });
    canvas.addEventListener("contextmenu", event => event.preventDefault());
    canvas.addEventListener("pointerleave", event => {
        if (canvasHud && event.pointerType === "mouse" && !host.stopped) {
            game.hud_pointer(JSON.stringify({
                phase:"move", id:event.pointerId >>> 0, x:-1, y:-1
            }), true);
        }
    });
    for (const phase of ["down", "move", "up", "cancel"]) {
        canvas.addEventListener("pointer" + phase, event => {
            const buttons = event.pointerType === "mouse" ? mouseButtons(event) : [];
            if (canvasHud) {
                const rect = canvas.getBoundingClientRect();
                // Safari may assign negative pointer IDs; the engine stores their bit pattern as u32.
                const pointer = {phase, id:event.pointerId >>> 0,
                    x:(event.clientX - rect.left) * canvas.width / rect.width,
                    y:(event.clientY - rect.top) * canvas.height / rect.height};
                const route = JSON.parse(game.hud_pointer(JSON.stringify(pointer), event.pointerType === "mouse"));
                if (route.consumed) {
                    if (phase === "down") {
                        activateAudio();
                        canvas.setPointerCapture(event.pointerId);
                    }
                    playButtonSound(route.sound);
                    if (route.locale) selectHudLocale(route.locale);
                    if (route.action === OPEN_CONTROLS) inputMenu?.show();
                    else if (route.action) action(route.action);
                    if (route.capture && event.pointerType === "mouse") {
                        canvas.requestPointerLock?.()?.catch(error => console.warn(error));
                    }
                    return;
                }
            }
            const aim = hud.querySelector("[data-look]:not([hidden])");
            if (event.pointerType === "touch" && (hud.querySelector("[data-move],[data-floating]") || aim)) {
                const id = event.pointerId;
                const last = drags.get(id);
                if (phase === "down") {
                    activateAudio();
                    canvas.setPointerCapture(id);
                } else if (phase === "move" && last) {
                    look[0] += (event.clientX - last.x) * .25;
                    look[1] -= (event.clientY - last.y) * .25;
                } else {
                    drags.delete(id);
                    return;
                }
                drags.set(id, {x:event.clientX, y:event.clientY});
                return;
            }
            if (phase === "down") {
                activateAudio();
                if (!game.free_mouse() && (aim || project.actions.includes("interact")) && document.pointerLockElement !== canvas && event.pointerType === "mouse") {
                    // A menu with a capture button waits for that button.
                    if (showsAny("[data-capture]") || game.hud_captures()) return;
                    canvas.requestPointerLock?.()?.catch(error => console.warn(error));
                    return;
                }
                if (aim) action(aim.dataset.look);
                else if (event.pointerType !== "mouse") action("interact");
                if (!document.pointerLockElement) canvas.setPointerCapture(event.pointerId);
            }
            // The aim surface has its own action for the first button.
            for (const button of buttons) if (!aim || button) game.input_mouse(button, true);
            if (phase === "move" && document.pointerLockElement === canvas) {
                look[0] += event.movementX * 0.14;
                look[1] -= event.movementY * 0.14;
                return;
            }
            const pointer = {phase, id:event.pointerId >>> 0, x:event.clientX, y:event.clientY};
            queuePointer(pointers, pointer);
        });
    }

    // Project images of a HUD that the browser draws. The addresses belong to
    // the loaded scene and revision.
    let imageAddresses = [];
    function showImages() {
        for (const address of imageAddresses) URL.revokeObjectURL(address);
        const current = imageAddresses = [];
        const nodes = new Map();
        for (const node of hud.querySelectorAll("[data-image]")) {
            const id = node.dataset.image;
            nodes.set(id, [...nodes.get(id) ?? [], node]);
        }
        for (const [id, targets] of nodes) {
            const bytes = game.hud_image(id);
            if (!bytes) throw Error(`HUD image ${id} is not a loaded PNG asset. List it in the scene's required`);
            const size = new DataView(bytes.buffer, bytes.byteOffset, 8);
            const surface = document.createElement("canvas");
            surface.width = size.getUint32(0, true);
            surface.height = size.getUint32(4, true);
            const pixels = new Uint8ClampedArray(bytes.buffer, bytes.byteOffset + 8, bytes.length - 8);
            surface.getContext("2d").putImageData(new ImageData(pixels, surface.width, surface.height), 0, 0);
            surface.toBlob(blob => {
                if (!blob || current !== imageAddresses) return;
                const address = URL.createObjectURL(blob);
                current.push(address);
                for (const node of targets) {
                    if (node.hasAttribute("data-image-fill")) {
                        node.style.setProperty("--rgine-fill-image", `url("${address}")`);
                    } else {
                        node.style.background = `url("${address}") 0 0 / 100% 100% no-repeat, ` +
                            getComputedStyle(node).backgroundColor;
                    }
                }
            });
        }
    }

    let freesMouse = false;
    const showsAny = selector => [...hud.querySelectorAll(selector)].some(element => !element.closest("[hidden]"));

    function updateCanvasButtons() {
        const serialized = game.take_hud_buttons();
        if (serialized === undefined || !canvasHud) return;
        const visible = JSON.parse(serialized);
        const buttons = new Map([...canvasControls.querySelectorAll("[data-rgine-canvas-button]")]
            .map(button => [button.dataset.rgineCanvasButton, button]));
        const sx = canvas.clientWidth / canvas.width;
        const sy = canvas.clientHeight / canvas.height;
        for (const [position, control] of visible.entries()) {
            const button = buttons.get(control.id) ?? document.createElement("button");
            buttons.delete(control.id);
            button.type = "button";
            button.dataset.rgineCanvasButton = control.id;
            button.setAttribute("aria-label", control.label);
            if (control.locale) {
                button.dataset.rgineLocale = control.locale;
                button.setAttribute("aria-pressed", String(control.locale === selectedLocale));
            } else {
                delete button.dataset.rgineLocale;
                button.removeAttribute("aria-pressed");
            }
            if (control.controls) {
                button.dataset.rgineControls = "";
                delete button.dataset.rgineAction;
            } else if (control.action) {
                button.dataset.rgineAction = control.action;
                delete button.dataset.rgineControls;
            } else {
                delete button.dataset.rgineAction;
                delete button.dataset.rgineControls;
            }
            const [x, y, w, h] = control.rect;
            Object.assign(button.style, {left:`${x * sx}px`, top:`${y * sy}px`,
                width:`${w * sx}px`, height:`${h * sy}px`});
            const existing = canvasControls.children[position] ?? null;
            if (existing !== button) canvasControls.insertBefore(button, existing);
        }
        for (const button of buttons.values()) button.remove();
    }

    function show(frame) {
        pendingReward = frame.services?.rewardedAds;
        pendingReview = frame.services?.reviewPrompts;
        const engineHud = game.canvas_hud();
        if (scene !== frame.scene || canvasHud !== engineHud) {
            controls.clear();
            feedback.clear();
            held.clear();
            drags.clear();
            if (scene !== frame.scene) {
                const owned = new Set(Object.values(frame.assets.owners).flat());
                for (const id of sounds.ids) if (!owned.has(id)) sounds.drop(id);
            }
            scene = frame.scene;
            cameraAreas = {};
            followOrientation(game.rotation_hint());
            canvasHud = engineHud;
            // The next scene can use another view style or play area.
            if (pixelViews !== game.has_pixel_views() || hasPlayArea || game.has_play_area()) resize();
            const layout = game.payload("ui-" + scene);
            hud.replaceChildren();
            if (!canvasHud) canvasControls.replaceChildren();
            if (layout && !canvasHud) {
                const content = parseHud(layout, project.actions, project.localization);
                if (content.querySelector("[data-opacity],[data-reference],[data-shift]")) {
                    throw Error(`The HUD of ${scene} uses data-opacity, data-reference or data-shift with markup or CSS the engine canvas does not support`);
                }
                if (hasPlayArea || game.ui_scale(1, 1) !== undefined) scaleHud(content);
                addTextIcons(content);
                hud.append(content);
            }
            showImages();
            localizeHud(hud, project.localization, selectedLocale);
            freesMouse = false;
        }
        // A key of the view state comes first, as in the native players.
        const hudValue = key => frame.viewState && key in frame.viewState ? frame.viewState[key] : frame.state[key];
        for (const node of hud.querySelectorAll("[data-image-fill]")) {
            const {imageFill, fillAmount = "1", fillAngle = "0", fillSweep} = node.dataset;
            const literal = /^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(fillAmount);
            const value = literal ? Number(fillAmount) : hudValue(fillAmount);
            const amount = typeof value === "number" ? Math.min(1, Math.max(0, value)) : 0;
            const clip = imageFillClip(imageFill, amount, Number(fillAngle), fillSweep === "counterclockwise");
            if (node.style.getPropertyValue("--rgine-fill-clip") !== clip) {
                node.style.setProperty("--rgine-fill-clip", clip);
            }
        }
        for (const element of hud.querySelectorAll("[data-visible]")) {
            element.hidden = !hudValue(element.dataset.visible);
        }
        // A menu needs the cursor back when it appears.
        const frees = showsAny("[data-capture],[data-release]") || game.hud_frees_mouse();
        if (frees && !freesMouse && document.pointerLockElement === canvas) document.exitPointerLock();
        freesMouse = frees;
        if (document.pointerLockElement === canvas && !project.actions.includes("interact") &&
            !hud.querySelector("[data-look]:not([hidden])")?.getClientRects().length) document.exitPointerLock();
        for (const element of hud.querySelectorAll("[data-bind]")) {
            setText(element, hudValue(element.dataset.bind));
        }
        const diagnostic = frame.services?.diagnostics?.lastCallback;
        for (const element of hud.querySelectorAll("[data-service-diagnostic]")) {
            const text = diagnostic ? `${diagnostic.capability}: ${diagnostic.status} (${diagnostic.outcome}${diagnostic.reason ? ": " + diagnostic.reason : ""})` : "";
            setText(element, text);
        }
        for (const element of hud.querySelectorAll("[data-prompt]")) {
            const text = game.input_prompt(Number(element.dataset.player ?? 1), element.dataset.prompt) ?? "";
            setText(element, text);
        }
        inputMenu?.follow(!!hud.querySelector("[data-controls]") || game.hud_opens_controls());
        for (const element of hud.querySelectorAll("[data-presentation]")) {
            const text = frame.presentationCue?.text ?? "";
            setText(element, text);
        }
    }

    // Fit the cameras to the HUD as it is now. An area that does not show keeps its place.
    function placeCameraAreas() {
        if (!game.fits_cameras()) return;
        const found = {};
        if (!canvasHud) {
            const page = canvas.getBoundingClientRect();
            for (const element of hud.querySelectorAll("[data-camera-area]")) {
                const {left, top, width, height} = element.getBoundingClientRect();
                if (!width || !height || found[element.dataset.cameraArea] ||
                    getComputedStyle(element).visibility === "hidden") continue;
                found[element.dataset.cameraArea] = [(left - page.left) / page.width, (top - page.top) / page.height,
                    width / page.width, height / page.height];
            }
        }
        Object.assign(cameraAreas, JSON.parse(game.place_camera_areas(JSON.stringify(found))));
    }

    function present() {
        const frame = JSON.parse(game.snapshot());
        show(frame);
        if (frame.audio || spatialSources.size) syncSpatialAudio(frame);
        if (frame.music || music) syncMusic(frame);
        if (frame.sound) {
            const key = project.revision + ":" + frame.tick + ":" + frame.sound;
            if (key !== lastSoundEvent) {
                lastSoundEvent = key;
                playSound(frame.sound, frame.soundPlayback).catch(fail);
            }
        } else {
            lastSoundEvent = undefined;
        }
        void saveCheckpoint(frame.checkpoint);
    }

    function step(input) {
        const started = performance.now();
        const loading = advance({...input, touch});
        if (loading) return loading.then(committed=>{
            lastTime += performance.now()-started;
            if (committed) present();
            else clearInput();
            // Ignore contacts made while loading, but let the game release held ones.
            game.check();
            pointers.splice(0, pointers.length, ...pointers.filter(({phase}) => phase === "up" || phase === "cancel"));
        });
        present();
        if (verbose) forwardLog();
        // The tick has committed, so its sound and save are kept.
        game.check();
    }

    host.pause = () => {
        clearInput();
        if (audio?.state === "running") audio.suspend();
        host.position = `Scene: ${scene}`;
    };
    // Play continues from the last committed tick with fresh input.
    host.resume = () => {
        clearInput();
        accumulated = 0;
        lastTime = performance.now();
        if (audio?.state === "suspended" && !document.hidden) activateAudio();
        resize();
        canvas.focus();
    };
    if (restoreError) fail(restoreError);

    let meter;
    async function draw(now) {
        if (host.stopped) {
            audio?.close();
            return;
        }
        try {
            if (pending || reloading || errors.open) {
                lastTime=now;
                requestAnimationFrame(draw);
                return;
            }
            while (lifecycle.length) await step(lifecycle.shift());
            meter?.begin();
            sampleGamepads();
            inputMenu?.sample();
            accumulated += Math.max(0,Math.min(0.25, (now - lastTime) / 1000));
            lastTime = now;
            while (accumulated >= 1 / 60) {
                const movement = [
                    touching("KeyD", "ArrowRight") - touching("KeyA", "ArrowLeft"),
                    touching("KeyW", "ArrowUp") - touching("KeyS", "ArrowDown")
                ];
                controls.sample(movement, look);
                const input = JSON.parse(game.input_take(new Float32Array(movement), new Float32Array(look)));
                if (input.held?.includes("jump") && !input.actions.includes("jump")
                    && hud.querySelector('[data-button="hold"][data-action="jump"]:not([hidden])')) input.actions.push("jump");
                if (hud.querySelector("[data-look]:not([hidden])")) {
                    input.look[0] += input.movement[0] * 1.5;
                    input.look[1] += input.movement[1] * 1.5;
                }
                const services = serviceCallbacks.length ? serviceCallbacks.splice(0) : undefined;
                const loading = step({...input, services,
                    pointers:pointers.splice(0, 256), viewport, pixel_ratio:viewport && pixelRatio, camera_areas:cameraAreas, calendar:Math.floor(Date.now()/1000)});
                viewport = undefined;
                cameraAreas = {};
                look.fill(0);
                accumulated -= 1 / 60;
                if (loading) await loading;
            }
            meter?.beforeRender(scene);
            advancePreload();
            streamSpriteTexture();
            // The display refreshes at its own rate, so show the time since the last tick.
            game.show_between(accumulated * 60);
            placeCameraAreas();
            game.draw(canvas.width, canvas.height);
            updateCanvasButtons();
            // The first frame can take long, so cover it until it is there.
            hidePageLoading();
            meter?.end(now);
        } catch (error) {
            fail(error);
        }
        requestAnimationFrame(draw);
    }
    requestAnimationFrame(draw);
    if (project.livePreview) {
        const {watch,frameMeter,sendLog} = await import("./preview.js");
        host.report = entry => sendLog(entry.details);
        forwardLog();
        meter = frameMeter(game,canvas);
        watch(project, status, errors, async candidate => {
            if (pending) return false;
            if (candidate.saveId !== project.saveId) throw Error("Refresh the page to switch save storage");
            if (JSON.stringify(candidate.inputBindings) !== JSON.stringify(project.inputBindings)) {
                throw Error("Refresh the page to change default controls");
            }
            const layout = doc => doc.files[doc.assets["ui-" + scene]?.path];
            const changed = layout(project) !== layout(candidate) ||
                JSON.stringify(project.localization) !== JSON.stringify(candidate.localization);
            const paths = candidate.stream.documents.filter(name=>candidate.files[name]!==project.files[name] ||
                !project.stream.documents.includes(name));
            const scaled = game.ui_scale(1, 1) !== undefined;
            preloading?.controller.abort();
            preloading = undefined;
            reloading=true;
            try {
                await prepare(candidate,paths,validateMedia,(changes,index,decoded)=>game.reload(changes,index,decoded));
            } finally { reloading=false; }
            resize();
            host.project = project = candidate;
            // Keep the page and engine on the same locale when an edit removes the selection.
            if (!project.localization?.locales[selectedLocale]) selectedLocale = project.localization?.default;
            if (project.localization) game.set_hud_locale(selectedLocale);
            for (const id of sounds.ids) {
                if (project.files[project.assets[id]?.path] !== sounds.get(id).hash) sounds.drop(id);
            }
            meter.reset();
            document.title = project.name;
            if (changed || scaled !== (game.ui_scale(1, 1) !== undefined)) scene = undefined;
            else showImages();
            const frame = JSON.parse(game.snapshot());
            show(frame);
            if (spatialSources.size) syncSpatialAudio(frame);
            return true;
        });
    }
}
if (window.location.protocol !== "file:") start().catch(fail);
