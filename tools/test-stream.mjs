// Exercise actual browser requests, cancellation and digest verification on a cooked gallery.
import {hostBuild, openSample, launchChrome, patience, readPayload} from "./browser-host.mjs";
import {readFile,stat} from "node:fs/promises";
import {join} from "node:path";
import assert from "node:assert/strict";

const directory=process.argv[2];
assert(directory,"usage: node tools/test-stream.mjs GALLERY_DIRECTORY");
const models="game/mesa-karts/assets/models/";
const track="ridge-0.rgm";
const art="game/cargo-cove/assets/textures/push.png";
const index=JSON.parse(await readFile(join(directory,"project.json")));
const expected=new Set(index.stream.bootstrap.map(path=>index.files[path]));
const all=new Set(Object.values(index.files));
const packs=new Map();
for (const [hash,slice] of Object.entries(index.packs ?? {})) {
    if (!packs.has(slice.file)) packs.set(slice.file,[]);
    packs.get(slice.file).push([hash,slice]);
}
function requested(request) {
    const file=new URL(request.url()).pathname.slice(1);
    if(all.has(file)) return [file];
    const range=/^bytes=(\d+)-(\d+)$/.exec(request.headers().range);
    return range ? (packs.get(file) ?? []).filter(([hash,slice])=>
        all.has(hash) && slice.offset>=Number(range[1]) &&
        slice.offset+slice.length-1<=Number(range[2])).map(([hash])=>hash) : [];
}
const bytes=async hashes=>(await Promise.all([...hashes].map(async hash=>
    index.packs?.[hash]?.length ?? (await stat(join(directory,hash))).size))).reduce((a,b)=>a+b,0);
const total=await bytes(all);
const cargoAtlas=await readPayload(directory,index,index.files[art]);
const cargoRgbaBytes=cargoAtlas.readUInt32BE(16)*cargoAtlas.readUInt32BE(20)*4;
const {server,base}=await hostBuild(directory,"/",{ranges:true});
let browser;
try {
    browser=await launchChrome();
    for(const backend of ["default","webgl2"]) {
        const page=await browser.newPage();
        page.setDefaultTimeout(6500 * patience);
        await page.addInitScript(()=>{
            window.decoding={active:0,hold:false,held:false,results:[]};
            window.Worker=class extends Worker {
                constructor(...args){
                    super(...args);
                    decoding.active++;
                    this.addEventListener("message",event=>{
                        if(!event.data.batch)return;
                        for(const [path,[hash,data]] of event.data.batch){
                            decoding.results.push([path,hash,data.constructor.name,data.byteLength]);
                        }
                        // Hold delivery after the real decoder completed, so that
                        // cancellation can reliably race the scene handoff.
                        if(decoding.hold){
                            decoding.held=true;
                            event.stopImmediatePropagation();
                        }
                    });
                }
                terminate(){decoding.active--;super.terminate();}
            };
        });
        const requests=[], errors=[];
        page.on("pageerror",e=>errors.push(String(e)));
        page.on("request",request=>requests.push(...requested(request)));
        // Simulate a delayed track and then a damaged response for the same URL.
        let attempts=0,resume,begin;
        const gate=new Promise(resolve=>{resume=resolve;});
        const begun=new Promise(resolve=>{begin=resolve;});
        const course=index.files[models+track];
        const slice=index.packs?.[course];
        await page.route(base+"/"+(slice?.file ?? course),async route=>{
            if (!requested(route.request()).includes(course)) return route.continue();
            const attempt=++attempts;
            if(attempt===1) {
                begin();
                await gate;
                await route.fulfill({body:Buffer.from("obsolete response")}).catch(()=>{});
            } else if(attempt===2) {
                const response=await route.fetch();
                const body=await response.body();
                const start=Number(/^bytes=(\d+)/.exec(route.request().headers().range)?.[1] ?? 0);
                body[(slice?.offset ?? 0)-start]^=1;
                await route.fulfill({response,body});
            } else await route.continue();
        });
        try {
            await page.goto(base+"/?backend="+backend);
            const menu=page.getByRole("heading",{name:"Rgine Gallery"});
            const panel=page.locator("#asset-transfer");
            const title=page.locator('[data-bind="title"]');
            await page.locator(".grid").waitFor();
            assert.equal(await page.locator("canvas").getAttribute("data-backend"),backend==="webgl2"?"Gl":"BrowserWebGpu");
            const startupDecode=await page.evaluate(()=>decoding);
            assert.equal(startupDecode.active,0);
            const menuAudio=["menu-back","menu-tick","music-menu"].map(id=>index.assets[id].path);
            assert(startupDecode.results.every(([path])=>path.startsWith("game/menu/assets/textures/cover-") ||
                menuAudio.includes(path)),"only menu art and audio may decode at startup");
            assert.deepEqual(index.stream.bootstrap.filter(path=>path.endsWith(".wav")).sort(),menuAudio.sort());
            assert.deepEqual(new Set(requests),expected);
            assert.equal(requests.length,expected.size,"duplicate startup fetches");
            for(const path of [models+track,models+"racer-0-0.rgm",art,"game/cloudstep/assets/textures/jump.png",
                "game/shared/ui/play.html","game/shared/assets/audio/pop.wav","game/shared/assets/audio/clear.wav"]){
                assert(!requests.includes(index.files[path]),"eager fetch of "+path);
            }
            const startup=await bytes(requests);
            assert.equal(index.stream.bootstrapBytes,startup);
            assert.equal(index.stream.bootstrapFiles,requests.length);
            assert(startup<total/4);
            const play=n=>page.locator(`.grid [data-action="retro_${n}"]`).click();
            await openSample(page,"retro_2");
            await page.getByText("Cargo Cove",{exact:true}).waitFor();
            await page.locator('canvas[data-music="music-push"]').waitFor();
            assert.deepEqual(await page.evaluate(()=>decoding.results.filter(([path])=>!path.includes("/cover-"))),[[art,index.files[art],"Uint8Array",cargoRgbaBytes]]);
            await page.keyboard.press("Escape");
            await menu.waitFor();
            await page.locator('canvas[data-music="music-menu"]').waitFor();
            await page.evaluate(()=>{decoding.hold=true;});
            await play(1);
            await page.waitForFunction(()=>decoding.held);
            await panel.waitFor();
            assert(await menu.isVisible());
            await page.keyboard.press("Escape");
            await panel.waitFor({state:"detached"});
            assert.equal(await page.evaluate(()=>decoding.active),0,"cancel releases worker");
            assert(await menu.isVisible());
            await page.evaluate(()=>{decoding.hold=false;});
            await play(8);
            await panel.waitFor();
            assert(await menu.isVisible(),"old scene must be present until commit");
            // A slow machine shows the panel first. Cancel a request that the server has seen.
            await begun;
            await page.keyboard.press("Escape");
            await panel.waitFor({state:"detached"});
            await menu.waitFor();
            // A different destination may complete even when the first server response is delayed.
            await play(7);
            await page.getByText("Sky Steps",{exact:true}).waitFor();
            resume();
            await page.keyboard.press("Escape");
            await menu.waitFor();
            await play(8);
            // A compressed payload fails before there is content to hash.
            await panel.getByText(slice?.encoding ? /Damaged asset pack payload/ :
                /content hash mismatch for \S*ridge-0.rgm/).waitFor();
            assert(await menu.isVisible());
            await panel.getByRole("button",{name:"Retry"}).click();
            await page.getByText("Mesa Karts",{exact:true}).waitFor();
            assert.equal(attempts,3);
            assert.equal(await title.textContent(),"Mesa Karts");
            const count=hash=>requests.filter(v=>v===hash).length;
            const car=index.files[models+"racer-0-0.rgm"];
            const previous=count(car);
            await page.keyboard.down("w");
            await page.waitForFunction(()=>document.querySelector(".score").innerText.includes("0:01"));
            await page.keyboard.up("w");
            await page.keyboard.press("r");
            await page.waitForFunction(()=>document.querySelector(".score").innerText.includes("0:00"));
            assert.equal(count(car),previous,"retry should reuse live assets");
            await page.keyboard.press("Escape");
            await menu.waitFor();
            await play(8);
            await page.getByText("Mesa Karts",{exact:true}).waitFor();
            assert.equal(count(car),previous+1,"re-entry must request the evicted car");
            assert.equal(attempts,4);
            const done=await page.evaluate(()=>decoding);
            assert.equal(done.active,0);
            const meshes=done.results.filter(([path])=>path===models+track);
            assert.equal(meshes.length,2,"corrupt and cancelled downloads never reach the decoder");
            const source=await readPayload(directory,index,course);
            const stride=source.subarray(0,4).toString()==="RGM1"?24:32;
            for (const result of meshes) assert.deepEqual(result,
                [models+track,course,"Float32Array",(source.length-4)/stride*32]);
            assert.deepEqual(errors,[]);
            console.log(backend, startup,"of",total,"content bytes at startup, worker PNG and mesh decode, cancellation, retry, eviction and re-entry passed");
        } catch(error) {
            console.error(errors,await page.locator("body").innerText());
            throw error;
        } finally {resume();await page.close();}
    }
} finally {await browser?.close();server.close();}
