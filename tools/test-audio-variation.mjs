// Play two streamed cue recordings through the shipped Web Audio host.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {cp, mkdir, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {hostBuild, launchChrome, patience} from "./browser-host.mjs";

const root = await mkdtemp(join(tmpdir(), "rgine-audio-variation-"));
const build = join(root, ".rgine/builds/web");
let browser, server, base;
try {
    await cp("fixtures/contracts/click.wav", join(root,"soft.wav"));
    await cp("fixtures/contracts/spatial.wav", join(root,"hard.wav"));
    await writeFile(join(root,"game.toml"), `version = 1
name = "Audio variation probe"
description = "Synthetic browser playback fixture"
entry = "stage"
actions = ["p"]
[scenes]
stage = "stage.json"
[assets.soft]
path = "soft.wav"
[assets.hard]
path = "hard.wav"
[audio_cues.step]
clips = ["soft", "hard"]
volume = [0.4, 0.8]
pitch = [0.9, 1.1]
[tests]
probe = "probe.json"
[[modules]]
id = "fixture-audio-variation"
crate = "gameplay"
interface = "v1"
state_version = 1
scenes = ["stage"]
capabilities = ["presentation"]
`);
    await writeFile(join(root,"stage.json"),JSON.stringify({version:1,id:"stage",
        gameplay:"fixture-audio-variation",streamed:["soft","hard"]}));
    await mkdir(join(root,"gameplay/src"),{recursive:true});
    await writeFile(join(root,"gameplay/Cargo.toml"),`[package]
name = "fixture-audio-variation"
version = "0.1.0"
edition = "2024"
publish = false
[dependencies]
rgine-module-api = "1"
[workspace]
`);
    await writeFile(join(root,"gameplay/src/lib.rs"),`use rgine_module_api::{CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1, TickOutputV1, export_module};
#[derive(Default)] struct Audio;
impl GameModuleV1 for Audio {
    fn update(&self, input:TickInputV1, state:StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut out = TickOutputV1::state(state.into_value());
        if input.phase == PhaseV1::Step && input.action("p") {
            out.request(CommandV1::Sound("step".into()))?;
        }
        Ok(out)
    }
}
export_module!("fixture-audio-variation", state_version = 1, Audio);
`);
    const cli = (...args) => JSON.parse(execFileSync("target/debug/rgine",
        ["--project",root,...args],{encoding:"utf8"}));
    await writeFile(join(root,"probe.json"),JSON.stringify({seed:42,steps:[{expect:{"/tick":1}}]}));
    cli("modules","build");
    const expected = [];
    for (let count=1;count<=8;count++) {
        const steps = Array.from({length:count},(_,i)=>({input:{actions:["p"]},
            expect:{"/tick":i+1}}));
        await writeFile(join(root,"probe.json"),JSON.stringify({seed:42,steps}));
        const {snapshot,assertions}=cli("test","--scenario","probe");
        assert.equal(assertions,count);
        assert(["soft","hard"].includes(snapshot.sound));
        expected.push({sound:snapshot.sound,...snapshot.soundPlayback});
    }
    assert.deepEqual(new Set(expected.map(event=>event.sound)),new Set(["soft","hard"]));
    cli("modules","build","--target","web");
    cli("export","--development","--output",build);
    const index=JSON.parse(await readFile(join(build,"project.json"),"utf8"));
    const hashes=Object.fromEntries(["soft","hard"].map(id=>[id,index.files[index.assets[id].path]]));
    ({server,base}=await hostBuild(build));
    browser=await launchChrome();

    for(const [mode,backend] of [["default","BrowserWebGpu"],["webgl2","Gl"]]) {
        const page=await browser.newPage();
        const errors=[];
        const requests=[];
        page.on("pageerror",error=>errors.push(String(error)));
        page.on("console",message=>{
            if(message.type()==="error"&&!message.text().includes("404")) errors.push(message.text());
        });
        page.on("request",request=>requests.push(request.url()));
        await page.addInitScript(()=>{
            let draw,now=0;
            window.requestAnimationFrame=callback=>{draw=callback;};
            performance.now=()=>now;
            window.advance=async ticks=>{
                while(ticks-->0){now+=17;await draw(now);}
            };
            window.redraw=async()=>draw(now);
            window.audioProbe={decoded:[],started:[]};
            const decode=AudioContext.prototype.decodeAudioData;
            AudioContext.prototype.decodeAudioData=function(...args){
                return decode.apply(this,args).then(buffer=>{
                    audioProbe.decoded.push(buffer.duration);
                    return buffer;
                });
            };
            const create=AudioContext.prototype.createBufferSource;
            AudioContext.prototype.createBufferSource=function(){
                const source=create.call(this);
                const connect=source.connect;
                source.connect=function(target,...rest){
                    if(target.gain) source.probeGain=target.gain;
                    return connect.call(this,target,...rest);
                };
                const start=source.start;
                source.start=function(...args){
                    audioProbe.started.push({duration:source.buffer.duration,
                        pitch:source.playbackRate.value,gain:source.probeGain?.value,
                        state:source.context.state});
                    return start.apply(this,args);
                };
                return source;
            };
        });
        await page.goto(base+"/?backend="+mode);
        await page.locator("canvas[data-backend]").waitFor();
        assert.equal(await page.locator("canvas").getAttribute("data-backend"),backend);
        assert(!requests.some(url=>Object.values(hashes).some(hash=>url.endsWith("/"+hash))),
            "streamed recordings should not be fetched before a cue");
        for(const [i,want] of expected.entries()) {
            await page.keyboard.press("p");
            await page.evaluate(()=>window.advance(1));
            try {
                await page.waitForFunction(count=>audioProbe.started.length>=count,i+1,{polling:30,timeout:10000 * patience});
            } catch(error) {
                console.error({mode,i,want,probe:await page.evaluate(()=>audioProbe),
                    body:await page.locator("body").innerText(),errors,requests});
                throw error;
            }
            const played=await page.evaluate(()=>audioProbe.started.at(-1));
            const duration=want.sound==="soft"?0.08:1;
            assert(Math.abs(played.duration-duration)<0.005,JSON.stringify({i,want,played}));
            assert(Math.abs(played.gain-want.gain)<1e-5,JSON.stringify({i,want,played}));
            assert(Math.abs(played.pitch-want.pitch)<1e-5,JSON.stringify({i,want,played}));
            assert.equal(played.state,"running","audio must start after the browser gesture");
        }
        await page.evaluate(async()=>{await window.redraw();await window.redraw();});
        const probe=await page.evaluate(()=>audioProbe);
        assert.equal(probe.started.length,8,"one playback per committed cue");
        assert.equal(probe.decoded.length,8,"each varied occurrence decodes its recording");
        for(const id of ["soft","hard"]) {
            assert(requests.some(url=>url.endsWith("/"+hashes[id])),id+" was never streamed");
        }
        assert.deepEqual(errors,[]);
        console.log(backend,"eight varied Web Audio starts, selected clips, gain and pitch passed");
        await page.close();
    }
} finally {
    await browser?.close();
    server?.close();
    await rm(root,{recursive:true,force:true});
}
