// A display that refreshes twice in each tick must show a new image each time, in order.
import {launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {execFileSync, spawn} from "node:child_process";
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createInterface} from "node:readline";

const project=mkdtempSync(join(tmpdir(),"rgine-motion-"));
writeFileSync(join(project,"game.toml"),`version = 1
name = "Motion"
description = "A camera that passes a wall"
entry = "room"
actions = ["stop"]
[scenes]
room = "room.json"
[[modules]]
id = "fixture-motion"
crate = "gameplay"
interface = "v1"
state_version = 1
scenes = ["room"]
capabilities = ["presentation"]
`);
writeFileSync(join(project,"room.json"),JSON.stringify({version:1,id:"room",gameplay:"fixture-motion",ambient:[0,0,0],
    lighting:{ambient:[1,1,1],sunlight:[0,0,0]},
    entities:[{id:"wall",position:[0,0,-6],components:{bounds:[2,20,1],color:[255,255,255]}}]}));
mkdirSync(join(project,"gameplay/src"),{recursive:true});
writeFileSync(join(project,"gameplay/Cargo.toml"),`[package]
name = "fixture-motion"
version = "0.1.0"
edition = "2024"
publish = false
[dependencies]
rgine-module-api = "1"
[workspace]
`);
writeFileSync(join(project,"gameplay/src/lib.rs"),`use rgine_module_api::{CommandV1, GameModuleV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1, TickOutputV1, export_module, json};
#[derive(Default)] struct Motion;
impl GameModuleV1 for Motion {
    fn update(&self, input:TickInputV1, state:StateV1) -> Result<TickOutputV1, ModuleErrorV1> {
        let mut state = if input.phase == PhaseV1::Enter {json!({"at":-1.0,"on":true})} else {state.into_value()};
        if input.action("stop") {state["on"] = json!(false);}
        if state["on"] == true && input.phase == PhaseV1::Step {
            state["at"] = json!(state["at"].as_f64().unwrap_or(-1.0) + 0.05);
        }
        let at = state["at"].as_f64().unwrap_or(-1.0);
        let mut out = TickOutputV1::state(state);
        out.request(CommandV1::Camera([at,0.0,0.0,0.0,0.0]))?;
        Ok(out)
    }
}
export_module!("fixture-motion", state_version = 1, Motion);
`);
execFileSync("target/debug/rgine",["--project",project,"modules","build","--target","web"]);
const server=spawn("target/debug/rgine",["--project",project,"preview"],{stdio:["ignore","pipe","inherit"]});
let browser;
try{
    const first=await createInterface({input:server.stdout})[Symbol.asyncIterator]().next();
    assert(!first.done,"preview host failed to start");
    browser=await launchChrome();
    for(const mode of ["default","webgl2"]){
        const page=await browser.newPage({viewport:{width:640,height:360}});
        page.setDefaultTimeout(30000 * patience);
        const errors=[];
        page.on("pageerror",error=>errors.push(String(error)));
        await page.addInitScript(()=>{
            let frame,now;
            window.requestAnimationFrame=callback=>{frame=callback;};
            window.advance=async(images,time)=>{
                if(now===undefined){now=performance.now();performance.now=()=>now;}
                while(images-->0){now+=time;await frame(now);await window.gpuIdle?.();}
            };
        });
        await page.goto(first.value.trim()+"?backend="+mode);
        await page.waitForFunction(()=>document.querySelector("canvas")?.dataset.backend,null,{polling:50});
        const advance=(images,time)=>page.evaluate(([n,t])=>window.advance(n,t),[images,time]);
        const image=async time=>{
            await advance(1,time);
            const png=await page.screenshot();
            const left=await page.evaluate(async png=>{
                const bitmap=await createImageBitmap(new Blob([new Uint8Array(png)],{type:"image/png"}));
                const ctx=new OffscreenCanvas(bitmap.width,1).getContext("2d");
                ctx.drawImage(bitmap,0,-Math.floor(bitmap.height/2));
                const row=ctx.getImageData(0,0,bitmap.width,1).data;
                for(let x=0;x<bitmap.width;x++)if(row[x*4]>100)return x;
                return -1;
            },[...png]);
            return {left,hash:createHash("sha256").update(png).digest("hex")};
        };
        await advance(8,16.667);
        const images=[];
        for(let i=0;i<10;i++)images.push(await image(8.3335));
        const steps=images.slice(1).map(({left},i)=>images[i].left-left);
        // The wall moves by about 2.6 pixels in each image, and never twice as far.
        assert(images.every(({left})=>left>0),"the wall must be visible");
        assert(steps.every(step=>step>=1&&step<=4),mode+" moved unevenly: "+steps);
        // Nothing of an earlier image may stay behind.
        const still=await image(0);
        assert.equal(still.hash,images.at(-1).hash,"an image must not depend on the one before");
        assert.deepEqual(errors,[]);
        await page.close();
    }
    console.log("Motion between ticks passed on both backends");
}finally{
    await browser?.close();
    server.kill();
    rmSync(project,{recursive:true,force:true});
}
