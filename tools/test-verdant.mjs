import { hostBuild, openSample, launchChrome, patience, readPayload } from "./browser-host.mjs";
import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { resolve } from "node:path";

const directory = process.argv[2];
assert(directory, "usage: node tools/test-verdant.mjs EXPORTED_BUILD");
const project = JSON.parse(await readFile(resolve(directory,"project.json"),"utf8"));
assert.equal(project.assets.materials.path,"game/verdant-walk/assets/textures/materials.png","the scene exports its packed material atlas");
assert.deepEqual(project.stream.materialGrids.materials,[2048,1024],"the stream index declares material-atlas dimensions independently from sprite atlases");
const materialPng = await readPayload(directory,project,project.files["game/verdant-walk/assets/textures/materials.png"]);
assert.equal(materialPng.subarray(0,8).toString("hex"),"89504e470d0a1a0a","material atlas is a PNG");
assert.deepEqual([materialPng.readUInt32BE(16),materialPng.readUInt32BE(20)],[2048,1024]);
const leafMesh = await readPayload(directory,project,project.files["game/verdant-walk/assets/models/oak-leaves.rgm"]);
assert.equal(leafMesh.subarray(0,4).toString(),"RGM3","leaf sprays use the smooth mesh format");
const [leafSections,leafSection,leafTriangles]=[4,8,12].map(at=>leafMesh.readUInt32LE(at));
assert.deepEqual([leafSections,leafSection],[1,0],"leaves form one section that uses the atlas");
assert.equal(leafMesh.length,16+leafTriangles*180,"RGM3 contains complete triangles");
for(let offset=16;offset<leafMesh.length;offset+=60){
    const [u,v]=[leafMesh.readFloatLE(offset+24),leafMesh.readFloatLE(offset+28)];
    assert(u>=0 && u<=.5 && v>=0 && v<=1,"leaf UV selects the leaf half of the atlas");
}
const captures = "samples/gallery/.rgine/captures/verdant-walk";
await mkdir(captures,{recursive:true});
const {server,base} = await hostBuild(directory);
let browser;
try {
    // Exercise the Web Audio graph without depending on a physical sound device.
    browser = await launchChrome({args:["--disable-audio-output"]});
    for (const backend of ["webgpu","webgl2"]) {
        const page = await browser.newPage({viewport:{width:1280,height:720}});
        page.setDefaultTimeout(30000 * patience);
        const errors=[];
        page.on("pageerror",error=>errors.push(String(error)));
        // Observe the real mono clips and stereo nodes after the menu gesture.
        await page.addInitScript(()=>{
            window.spatialClips = [];
            const connect = AudioNode.prototype.connect;
            const start = AudioBufferSourceNode.prototype.start;
            const target = AudioParam.prototype.setTargetAtTime;
            const outputs = new WeakMap();
            const clipsByGain = new WeakMap();
            AudioParam.prototype.setTargetAtTime = function(value, ...args) {
                const result = target.call(this, value, ...args);
                const clip = clipsByGain.get(this);
                if (clip) clip.peak = Math.max(clip.peak, value);
                return result;
            };
            AudioNode.prototype.connect = function(to, ...args) {
                outputs.set(this, to);
                return connect.call(this, to, ...args);
            };
            AudioBufferSourceNode.prototype.start = function(...args) {
                const pan = outputs.get(this);
                if (pan instanceof StereoPannerNode) {
                    const gain = outputs.get(pan).gain;
                    const clip = {duration:this.buffer.duration, pan:pan.pan.value,
                        start:gain.value, peak:gain.value, channels:this.buffer.numberOfChannels};
                    clipsByGain.set(gain, clip);
                    spatialClips.push(clip);
                }
                return start.apply(this, args);
            };
        });
        await page.goto(base+"/?backend="+backend);
        await page.waitForFunction(()=>document.querySelector("canvas")?.dataset.backend, null, {timeout:15000 * patience});
        const durations = await page.evaluate(async ids => {
            const {fetchContent} = await import("./stream.js");
            const project = await (await fetch("./project.json")).json();
            const audio = new OfflineAudioContext(1, 1, 48000);
            return Promise.all(ids.map(async id => {
                const bytes = await fetchContent(project, project.files[project.assets[id].path]);
                return (await audio.decodeAudioData(bytes.slice().buffer)).duration;
            }));
        }, ["falls-loop", "bees-loop", "bird-wings"]);
        const canvas=page.locator("canvas");
        assert.equal(await canvas.getAttribute("data-backend"),backend==="webgpu"?"BrowserWebGpu":"Gl");
        await openSample(page,5);
        const size=await canvas.evaluate(e=>[e.width,e.height,e.clientWidth,e.clientHeight]);
        assert.deepEqual(size,[1280,720,1280,720],"default rendering follows the full-resolution canvas");
        await page.waitForTimeout(500);
        const screenshot=await page.screenshot({path:captures+"/browser-"+backend+".png"});
        const sky=await page.evaluate(async bytes=>{
            const bitmap=await createImageBitmap(new Blob([bytes],{type:"image/png"}));
            const ctx=new OffscreenCanvas(bitmap.width,bitmap.height).getContext("2d");
            ctx.drawImage(bitmap,0,0);
            return [[720,30],[720,90],[720,150]].map(([x,y])=>[...ctx.getImageData(x,y,1,1).data]);
        },new Uint8Array(screenshot));
        assert.notDeepEqual(sky[0],sky[1],"sky changes from zenith to horizon");
        assert.notDeepEqual(sky[1],sky[2],"sky gradient continues toward the horizon");
        const materialSamples=await page.evaluate(async bytes=>{
            const bitmap=await createImageBitmap(new Blob([bytes],{type:"image/png"}));
            const ctx=new OffscreenCanvas(bitmap.width,bitmap.height).getContext("2d");ctx.drawImage(bitmap,0,0);
            const sample=(x,y,w,h)=>{
                const data=ctx.getImageData(x,y,w,h).data;const colors=new Set();
                for(let i=0;i<data.length;i+=20) colors.add(`${data[i]},${data[i+1]},${data[i+2]}`);
                return colors.size;
            };
            // Compare patches at equal height to cancel the HUD vignette.
            const meanRed=(x,y)=>{
                const data=ctx.getImageData(x,y,16,10).data;
                let sum=0;
                for(let i=0;i<data.length;i+=4) sum+=data[i];
                return sum/160;
            };
            return {ground:sample(300,520,240,100),foliage:sample(180,135,130,75),
                trailContrast:meanRed(500,545)-meanRed(580,545),
                cloudContrast:meanRed(880,150)-meanRed(720,150)};
        },new Uint8Array(screenshot));
        assert(materialSamples.ground>12,"mapped ground materials have visible texture variation");
        assert(materialSamples.foliage>12,"foliage cards render textured canopy detail");
        assert(materialSamples.trailContrast>30,"a tree casts a shadow across the right side of the trail");
        assert(materialSamples.cloudContrast>25,"cloud bank stands out against clear sky");
        const waterPixels=bytes=>page.evaluate(async bytes=>{
            const bitmap=await createImageBitmap(new Blob([bytes],{type:"image/png"}));
            const ctx=new OffscreenCanvas(bitmap.width,bitmap.height).getContext("2d");ctx.drawImage(bitmap,0,0);
            return [[820,450],[860,450],[900,450],[940,450],[980,450],[1020,450]].map(([x,y])=>[...ctx.getImageData(x,y,1,1).data]);
        },new Uint8Array(bytes));
        const beforeWater=await waterPixels(screenshot);
        assert(beforeWater.some(c=>c[2]>c[0]+8),"the lake is tinted by its depth");
        await page.waitForTimeout(500);
        const afterWater=await waterPixels(await page.screenshot());
        assert(beforeWater.some((c,i)=>c.some((v,k)=>Math.abs(v-afterWater[i][k])>2)),"animated water changes rendered pixels");
        const loops = durations.slice(0, 2);
        await page.waitForFunction(seconds => seconds.every(duration =>
            spatialClips.some(clip => Math.abs(clip.duration - duration) < 0.002)), loops);
        const [falls, hive] = await page.evaluate(seconds => seconds.map(duration => {
            const {channels, start, pan} = spatialClips.find(clip => Math.abs(clip.duration - duration) < 0.002);
            return {channels, start, pan};
        }), loops);
        assert(falls.channels===1 && falls.pan>0 && falls.start>0, "waterfall on the right");
        assert(hive.channels===1 && hive.pan<0 && hive.start>0, "hive on the left");
        // Check the gain targets sent to the playing voice. A snapshot of the
        // smoothed gain can miss a peak between frames on a software GPU.
        await page.keyboard.down("KeyW");
        try {
            await page.waitForFunction(([falls, , wings]) =>
                spatialClips.some(clip => Math.abs(clip.duration - wings) < 0.002 && clip.start > 0)
                && (falling => falling.some(clip => clip.peak > falling[0].start * 1.05)
                    && falling.some(clip => clip.peak > clip.start * 1.001))(
                    spatialClips.filter(clip => Math.abs(clip.duration - falls) < 0.002)),
            durations, {polling:100});
        } catch (cause) {
            const audio = await page.evaluate(durations => ({
                state: document.querySelector("canvas")?.dataset.audio,
                clips: durations.map(duration => spatialClips
                    .filter(clip => Math.abs(clip.duration - duration) < 0.002)
                    .slice(-8))
            }), durations);
            throw Error(`${backend}: walking audio check timed out. ${JSON.stringify(audio)}`, {cause});
        } finally {
            await page.keyboard.up("KeyW");
        }
        await page.mouse.click(640,360);
        await page.mouse.move(700,360);
        await page.waitForTimeout(250);
        assert.equal(await page.locator(".reticle").count(),1);
        assert.equal(await page.locator(".title, .notice").count(), 0, "the meadow HUD has no banners");
        assert.deepEqual(errors,[]);
        console.log(backend,"1280x720, clouds, trail shadow, textured foliage, animated water, positioned water, hive and wing sounds and input passed");
        await page.close();
    }
} finally {
    await browser?.close();
    server.close();
}
