import {hostBuild, openSample, launchChrome, patience} from "./browser-host.mjs";
import assert from "node:assert/strict";
import {mkdir,readFile} from "node:fs/promises";

const captures = "samples/gallery/.rgine/captures";
await mkdir(captures,{recursive:true});
// Use the authored opening of Sky Steps for its two-finger touch probe.
const replay=async (folder,name)=>JSON.parse(await readFile(`samples/gallery/game/${folder}/tests/${name}.json`)).steps.slice(1);
const replays={leap:await replay("sky-steps","leap")};
// What the keys and clicks do for a moment in each game, and what the counter must then say.
const visits={
    2:{keys:[["w",10],["d",10],["d",10],["a",10]],score:/^Crates \d\/\d +Moves [1-9]/},
    3:{keys:[["a",30],[" ",4],["d",50],[" ",4]],score:/^Prisms \d+ \/ \d+ · 0:01/},
    4:{clicks:[[103,367],[253,235]],keys:[["w",240]],score:/^Posts 2 : 1/},
    5:{keys:[["w",420]],score:/^Lap 1 \/ \d · \d\w\w · 0:0[2-6]/},
    6:{keys:[["a",150],[" ",20]],score:/^Gems \d+ · Strike 1/,scrolls:true},
    8:{keys:[["w",420]],score:/^Lap 1 \/ \d · \d\w\w · Coins \d+ · 0:0[2-6]/},
    9:{keys:[["d",32],[" ",12],[" ",12],[" ",30]],score:/^Level 1 · \d+% · HP \d/},
};
// How many screen pixels one texel covers in the first scene of each game.
const view={width:768,height:672};
const scenes=["cloudstep/scenes/jump","cargo-cove/scenes/push","prism-rush/scenes/aim","twin-posts/scenes/command",
    "pine-circuit/scenes/drive","foxglove/scenes/quest","sky-steps/scenes/leap","mesa-karts/scenes/kart","grove-quest/scenes/grove"];
const scales=await Promise.all(scenes.map(async scene=>{
    const {width,height}=JSON.parse(await readFile(`samples/gallery/game/${scene}.json`)).view_style;
    return Math.floor(Math.min(view.width/width,view.height/height));
}));
async function manualClock(page,maxTicks=1) {
    await page.addInitScript(maxTicks=>{
        let frame,now;
        window.requestAnimationFrame=callback=>{frame=callback;};
        window.frameReady=()=>typeof frame==="function";
        window.advance=async ticks=>{
            if(now===undefined){now=performance.now();performance.now=()=>now;}
            while(ticks>0){
                const count=Math.min(maxTicks,ticks);
                now+=count*16.667;
                await frame(now);
                await window.gpuIdle?.();
                ticks-=count;
            }
        };
    },maxTicks);
}
// The renderer selects a backend before controls and saved settings finish loading.
const waitForFrame=page=>page.waitForFunction(
    ()=>document.querySelector("canvas")?.dataset.backend && window.frameReady(),
    null,{polling:50,timeout:30000*patience});
const {server,base} = process.argv[2].startsWith("http:") ? {base:process.argv[2]} : await hostBuild(process.argv[2]);
let browser;
try {
    browser = await launchChrome();
    for (const mode of ["default","webgl2"]) {
        const page = await browser.newPage({viewport:view,hasTouch:true});
        page.setDefaultTimeout(6000 * patience);
        const errors=[];
        page.on("pageerror",error=>errors.push(String(error)));
        page.on("console",msg=>{if(msg.type()==="error" && !msg.text().includes("404")) errors.push(msg.text());});
        await page.addInitScript(()=>{
            navigator.getGamepads=()=>window.galleryPad ? [{
                connected:true,index:0,id:"Test controller",mapping:"standard",axes:[0,0,0,0],
                buttons:Array.from({length:17},(_,index)=>({pressed:window.galleryPad.includes(index)})),
            }] : [];
        });
        await manualClock(page,6);
        const step=n=>page.evaluate(n=>window.advance(n),n);
        const press=async key=>{await page.keyboard.press(key);await step(1);};
        // The menu loads its covers again, so it can take more than one frame.
        const waitForMenu=async()=>{
            for(let i=0;i<200&&!await page.locator(".grid").count();i++){await page.waitForTimeout(20);await step(1);}
            await page.locator(".grid").waitFor();
        };
        const menu=async()=>{
            await press("Escape");
            await waitForMenu();
        };
        const hold=async (key,n)=>{
            await page.keyboard.down(key);
            await step(n);
            await page.keyboard.up(key);
        };
        const shot=async label=>{
            await page.screenshot({path:captures+"/"+mode+"-"+label+".png"});
            if(typeof label!=="number")return;
            // The centre strip excludes the rest of the CSS HUD. Every whole block in it should be one texel.
            const png=await page.screenshot({style:".note,.cross{display:none!important}"});
            const stats=await page.evaluate(async ({png,label,scale})=>{
                const bitmap=await createImageBitmap(new Blob([png],{type:"image/png"}));
                const ctx=new OffscreenCanvas(bitmap.width,bitmap.height).getContext("2d");
                ctx.drawImage(bitmap,0,0);
                const data=new Uint32Array(ctx.getImageData(153,153,462,345).data.buffer);
                window.lastShot=data;
                let mixed=0;
                // The strip starts at pixel 153, which can be inside a texel.
                const first=(scale-153%scale)%scale,last=scale-1;
                for(let y=first;y+last<345;y+=scale)for(let x=first;x+last<462;x+=scale){
                    const i=y*462+x;
                    if(data[i]!==data[i+last]||data[i]!==data[i+last*462])mixed++;
                }
                const point={7:[370,395],8:[383,440],9:[385,312]}[label];
                return {mixed,colors:new Set(data).size,rgb:point&&[...ctx.getImageData(...point,1,1).data]};
            },{png:new Uint8Array(png),label,scale:scales[label-1]});
            assert(stats.colors>=6,"empty stage "+label);
            if(label!==3)assert.equal(stats.mixed,0,"pixel grid stage "+label);
            const color=stats.rgb;
            // The gray cat, whose fur is slightly blue, or her red kart.
            if(color)assert(label===8 ? color[0]>160 && color[2]<100 : color[0]<140 && color[2]>color[0],"cat or kart missing "+color);
        };
        // How much of the centre strip differs from the last numbered shot.
        const changed=async()=>page.evaluate(async png=>{
            const bitmap=await createImageBitmap(new Blob([png],{type:"image/png"}));
            const ctx=new OffscreenCanvas(bitmap.width,bitmap.height).getContext("2d");
            ctx.drawImage(bitmap,0,0);
            const data=new Uint32Array(ctx.getImageData(153,153,462,345).data.buffer);
            return data.filter((color,i)=>color!==window.lastShot[i]).length/data.length;
        },new Uint8Array(await page.screenshot({style:".note,.cross{display:none!important}"})));
        try {
            await page.goto(base+"/project.json");
            await page.evaluate(async()=>{
                const {openSaves}=await import("./saves.js");
                const saves=await openSaves("rgine.gallery");
                await saves.replace("checkpoint",1,{version:1,games:{arcade:{version:1,completed:["push","push"]}}});
                saves.close();
            });
            const loadProgress=()=>page.evaluate(async()=>{
                const {openSaves}=await import("./saves.js");
                const saves=await openSaves("rgine.gallery");
                try {
                    return await saves.load("checkpoint");
                } finally {
                    saves.close();
                }
            });
            await page.goto(base+"/?backend="+mode);
            await waitForFrame(page);
            await step(4);
            await page.locator('canvas[data-save="saved"]').waitFor();
            const migrated=await loadProgress();
            assert.equal(migrated.version,1);
            assert.equal(migrated.payload.version,1);
            assert.deepEqual(migrated.payload.games,{arcade:{version:2,completed:["push"]}},"the menu must commit the migrated record");
            assert.equal(migrated.payload.modules["gallery-menu"].version,1);
            const dimensions=()=>page.evaluate(()=>[document.querySelector("canvas").width,document.querySelector("canvas").height]);
            assert.deepEqual(await dimensions(),[768,672],"the canvas keeps the display resolution");
            assert.equal(await page.locator("canvas").getAttribute("data-backend"), mode==="webgl2"?"Gl":"BrowserWebGpu");
            const cards=()=>page.locator(".cards .card:visible").count();
            assert.equal(await cards(),19,"the gallery starts with every game in one grid");
            await page.locator('[data-action="filter_2d"]').click();await step(1);
            assert.equal(await cards(),6,"2D covers only the two-dimensional games");
            assert.equal(await page.locator('.cards [data-action="retro_1"]:visible').count(),1);
            assert.equal(await page.locator('.cards [data-action="retro_8"]:visible').count(),0);
            await page.locator('[data-action="filter_racing"]').click();await step(1);
            assert.equal(await cards(),3,"a new tag replaces the previous filter");
            assert.equal(await page.locator('.cards [data-action="retro_8"]:visible').count(),1);
            await page.locator('[data-action="filter_racing"]').click();await step(1);
            assert.equal(await cards(),19,"toggling the selected tag restores all games");
            await shot("menu");
            await page.locator("[data-controls]").click();
            const controls=page.locator("#rgine-input-settings");
            const bindings=await controls.locator('[data-capture="gamepad"]').evaluateAll(buttons=>
                Object.fromEntries(buttons.map(button=>[button.dataset.id,button.textContent])));
            assert.deepEqual(Object.keys(bindings).sort(),[
                "1","2","3","4","Escape","camera","interact","jump","look.stick","move.back",
                "move.forward","move.left","move.right","move.stick","pause","restart","start",
            ]);
            assert(Object.values(bindings).every(binding=>binding!=="Unassigned"));
            await controls.evaluate(dialog=>{
                window.controlsClosed=new Promise(resolve=>dialog.addEventListener("close",()=>resolve(),{once:true}));
            });
            await controls.locator("[data-close]").click();
            await page.evaluate(()=>window.controlsClosed);

            await press("6");
            await page.locator(".grid").waitFor({state:"detached"});
            assert.equal(await page.locator("#rgine-controls").isVisible(),false);
            await menu();
            await openSample(page,"racers",step);
            await press("j");
            assert.equal(await page.locator('[data-bind="key1"]').textContent(),"J");
            await page.evaluate(()=>{window.galleryPad=[];});
            await step(1);
            await page.evaluate(()=>{window.galleryPad=[1];});
            await step(1);
            await waitForMenu();
            await page.evaluate(()=>{window.galleryPad=null;});
            for(let i=1;i<=9;i++){
                await openSample(page,"retro_"+i,step);
                await step(1);
                await shot(i);
                // A `data-look` element would turn the view with the movement keys.
                assert.equal(await page.locator("[data-look]").count(),0);
                if(i===1){
                    await hold("d",84);await hold(" ",6);await step(18);
                    await page.waitForFunction(()=>document.querySelector("canvas").dataset.audio==="running",null,{polling:50});
                    assert(await changed()>.02,"Cloudstep movement and jump must draw a new frame");
                } else if(i===7){
                    await hold("w",180);await hold(" ",12);
                    assert(await changed()>.02,"Sky Steps movement and jump must draw a new frame");
                } else {
                    const before=await page.locator(".score").textContent();
                    for(const at of visits[i].clicks??[]){await page.mouse.click(...at);await step(2);}
                    for(const [key,ticks] of visits[i].keys)await hold(key,ticks);
                    const after=await page.locator(".score").textContent();
                    assert.match(after,visits[i].score,"stage "+i);
                    await shot("played-"+i);
                    if(visits[i].scrolls)assert(await changed()>.2,"stage "+i+" must follow the player");
                    else assert.notEqual(after,before,"stage "+i+" must go on");
                }
                if(i!==1&&i!==7)assert.equal(await page.locator(".win").isVisible(),false,"stage "+i);
                await press("r");
                assert.equal(await page.locator(".win").isVisible(),false);
                await menu();
                assert.equal(await page.locator("main h1").textContent(),"Rgine Gallery");
                assert.deepEqual((await loadProgress()).payload.games.arcade.completed,["push"],
                    "returning to the menu preserves migrated progress");
            }
            await page.evaluate(async()=>{
                const {openSaves}=await import("./saves.js");
                const saves=await openSaves("rgine.gallery");
                await saves.replace("checkpoint",1,{version:1,games:{arcade:{version:2,completed:["push","jump"],levels:{jump:2,leap:1},best:{"jump-0":100,"jump-1":90,"jump-2":80,"leap-0":70}}}});
                saves.close();
            });
            await page.reload({timeout:30000 * patience});
            await waitForFrame(page);
            await step(4);
            assert.deepEqual((await loadProgress()).payload.games.arcade.completed,["push","jump"]);
            // The game opens the furthest level, and the buttons go back to earlier ones.
            await openSample(page,"retro_7",step);await step(2);
            const level=page.locator('[data-bind="levelText"]');
            assert.equal(await level.textContent(),"2 / 3");
            assert.equal(await page.locator('[data-action="level_next"]').isVisible(),false);
            await page.locator('[data-action="level_prev"]').click();await step(3);
            assert.equal(await level.textContent(),"1 / 3");
            await page.locator('[data-action="level_next"]').click();await step(3);
            assert.equal(await level.textContent(),"2 / 3");
            await menu();
            await page.setViewportSize({width:390,height:844});
            await page.waitForFunction(()=>document.querySelector("canvas").width===390,null,{polling:50});
            await openSample(page,"retro_7",step);await step(2);
            await shot("portrait");
            const center=async selector=>{
                const box=await page.locator(selector).boundingBox();
                return {x:box.x+box.width/2,y:box.y+box.height/2};
            };
            const stick=await center("[data-stick]:not([data-floating])");
            const button=await center('[data-button="hold"]:visible');
            const session=await page.context().newCDPSession(page);
            const touch=(type,...touchPoints)=>session.send("Input.dispatchTouchEvent",{type,touchPoints});
            const right={...stick,id:1,x:stick.x+40};
            // One finger holds the stick while the other jumps up the tower.
            await page.locator('[data-action="level_prev"]').tap();await step(1);
            for(const {input,ticks} of replays.leap.slice(0,11)){
                await touch("touchStart",right);
                if(input.actions)await touch("touchStart",right,{...button,id:2});
                await step(ticks);
                // Lift both fingers and put the first one back before the next tick.
                if(input.actions)await touch("touchCancel");
            }
            await touch("touchCancel");
            await step(1);
            assert.equal(await page.locator("[data-active]").count(),0);
            const height=await page.locator(".score").textContent();
            assert(parseInt(height.split("·")[1])>8,"virtual stick + jump: "+height);
            await menu();
            await shot("portrait-menu");
            await page.locator('.grid [data-action="retro_8"]').tap();
            await step(2);
            await shot("portrait-kart");
            const turnHint = page.locator("rgine-turn-hint");
            await turnHint.tap();
            await turnHint.waitFor({state:"detached"});
            const steering = await center("[data-stick]:not([data-floating])");
            const gas=await center('[data-button="hold"]:visible');
            const middle={...steering,id:1};
            const pedal={...gas,id:2};
            const steer=async dir=>{
                await touch("touchMove",{...steering,x:steering.x+40*dir,id:1},pedal);
                await page.waitForFunction(direction=>{
                    const knob=parseFloat(document.querySelector("[data-stick]:not([data-floating])").style.getPropertyValue("--stick-x"));
                    return direction===0 ? Math.abs(knob)<1 : direction*knob>25;
                },dir,{polling:20});
            };
            await touch("touchStart",middle);
            await touch("touchStart",middle,pedal);
            await step(280);
            await steer(1);
            await step(12);await steer(0);await step(165);await touch("touchEnd");
            const race=await page.locator(".score").textContent();
            assert.match(race,/^Lap 1 \/ 3 · (1st|2nd|3rd) · Coins \d+ · 0:0[3-5]/,"gas and stick overtake a car");
            if(process.argv[2].startsWith("http:")){
                const meter=page.locator("#rgine-stats");
                await menu();await press("F3");
                const sample=async scene=>{
                    for(let i=0;i<32;i++){
                        await step(1);
                        // The simulated clock advances faster than GPU map callbacks.
                        if(i%4===3) await page.waitForTimeout(16);
                    }
                    const entry=JSON.parse(await meter.getAttribute("data-resources"));
                    const timing=JSON.parse(await meter.getAttribute("data-timings"));
                    assert.equal(timing.scene,scene);
                    assert(timing.fps>0 && timing.frameP95Ms>0);
                    if(mode==="webgl2") assert.equal(timing.gpu,null);
                    if(timing.gpu){
                        assert.equal(timing.gpu.invalid,0);
                        assert(timing.gpu.pending<=4);
                        assert(timing.gpu.positive+timing.gpu.zero>0);
                        if(timing.gpu.positive)assert(timing.gpu.p95Ms>0);
                        else assert.equal(timing.gpu.p95Ms,null);
                    }else assert.match(await meter.textContent(),/GPU timestamps unavailable/);
                    assert.equal(entry.scene,scene);
                    assert.equal(entry.transferBytes,0,"transfer bytes must be released after activation");
                    assert.equal(Object.values(entry.gpuAssets).reduce((a,b)=>a+b),entry.gpuAssetBytes);
                    return entry;
                };
                // Frame counters and peaks only grow. What the scenes hold must return.
                const stable=({gpuAssets,gpuAssetBytes,memory})=>({gpuAssets,gpuAssetBytes,cpu:memory.cpu.bytes});
                const idle=await sample("menu");
                assert.equal(idle.gpuAssets.spriteBytes,0);
                assert.equal(idle.gpuAssets.atlasBytes,0);
                assert.equal(idle.gpuAssets.geometryBytes,0);
                let previous;
                for(let cycle=0;cycle<4;cycle++){
                    await openSample(page,"retro_7",step);
                    const scene=await sample("leap-2");
                    assert.equal(scene.gpuAssets.atlasBytes,0);
                    assert.equal(scene.gpuAssets.spriteBytes,0);
                    assert(scene.gpuAssets.geometryBytes>0 && scene.gpuAssets.poseBytes>0);
                    if(previous)assert.deepEqual(stable(scene),stable(previous));
                    previous=scene;
                    await menu();
                    assert.deepEqual(stable(await sample("menu")),stable(idle));
                }
                console.log(mode,"stable menu and leap GPU asset bytes",idle.gpuAssetBytes,previous.gpuAssetBytes);
                await press("F3");
                assert(await meter.isHidden());
                assert.equal(await meter.getAttribute("data-timings"),null);
            }else{
                assert.equal(await page.locator("#rgine-stats").count(),0);
            }
            assert.deepEqual(errors,[]);
            console.log(mode,await page.locator("canvas").getAttribute("data-backend"),"nine games, restart, levels, menu, portrait and simultaneous touch passed");
        } catch(error) {
            console.error(errors,await page.locator("body").innerText());
            throw error;
        } finally {await page.close();}
    }
    for (const [tag,title,direction,platformer="Platformer"] of [
        ["ar","معرض Rgine","rtl"],
        ["ja","Rgine ギャラリー","ltr"],
        ["pt-BR","Galeria Rgine","ltr","Plataforma"],
        ["es","Galería Rgine","ltr","Plataformas"],
        ["de","Rgine-Galerie","ltr","Plattformer"],
        ["fr","Galerie Rgine","ltr","Plateforme"],
        ["it","Galleria Rgine","ltr","Piattaforme"],
        ["ru","Галерея Rgine","ltr","Платформер"],
        ["zh-Hans","Rgine 游戏库","ltr","平台跳跃"]
    ]) {
        const page=await browser.newPage({viewport:{width:768,height:672}});
        page.setDefaultTimeout(6000 * patience);
        await manualClock(page);
        await page.goto(base+"/?locale="+tag);
        await waitForFrame(page);
        await page.evaluate(()=>window.advance(2));
        assert.equal(await page.locator("html").getAttribute("lang"),tag);
        assert.equal(await page.locator("main").getAttribute("dir"),direction);
        assert.equal(await page.locator("main h1").textContent(),title);
        assert.equal(await page.locator('.filters [data-l10n="genre_platformer"]').textContent(),platformer,
            "missing locale key should use the configured fallback catalog");
        await page.close();
    }
    // The first start follows the browser. A default that version 2 saved was no choice.
    for (const [preferred,saved,expected] of [
        ["pt-PT",undefined,"pt-BR"],["zh-CN",undefined,"zh-Hans"],["fi-FI",undefined,"en"],
        ["de-DE","en","de"],["de-DE","ja","ja"]
    ]) {
        const context=await browser.newContext({locale:preferred,viewport:{width:768,height:672}});
        const page=await context.newPage();
        if(saved){
            await page.goto(base+"/project.json");
            await page.evaluate(async tag=>{
                const {openSaves}=await import("./saves.js");
                const saves=await openSaves("rgine.gallery");
                await saves.replace("locale",2,{tag});
                saves.close();
            },saved);
        }
        await page.goto(base+"/");
        await page.waitForFunction(()=>document.querySelector("canvas").dataset.backend,null,{timeout:30000*patience});
        await page.locator("main h1").waitFor({timeout:30000*patience});
        assert.equal(await page.locator("html").getAttribute("lang"),expected,`${preferred} with ${saved} saved`);
        await context.close();
    }
    const saveContext=await browser.newContext({viewport:{width:768,height:672}});
    const seedPage=await saveContext.newPage();
    await seedPage.goto(base+"/project.json");
    await seedPage.evaluate(async()=>{
        const {openSaves}=await import("./saves.js");
        const saves=await openSaves("rgine.gallery");
        await saves.replace("locale",1,"ja");
        saves.close();
    });
    await seedPage.close();
    const switchPage=await saveContext.newPage();
    switchPage.setDefaultTimeout(6000 * patience);
    await manualClock(switchPage);
    await switchPage.goto(base+"/");
    await waitForFrame(switchPage);
    const enter=async()=>{
        await switchPage.evaluate(()=>window.advance(2));
    };
    await enter();
    assert.equal(await switchPage.locator("main h1").textContent(),"Rgine ギャラリー",
        "legacy locale preference should migrate before the first HUD frame");
    assert.deepEqual(await switchPage.evaluate(async()=>{
        const {openSaves}=await import("./saves.js");
        const saves=await openSaves("rgine.gallery");
        const record=await saves.load("locale");saves.close();return record;
    }),{version:3,payload:{tag:"ja"}});
    await switchPage.locator('[data-action="settings"]').click();
    await enter();
    assert.equal(await switchPage.locator("main h1").textContent(),"設定");
    await switchPage.locator('[data-locale="ar"]').click();
    assert.equal(await switchPage.locator("main h1").textContent(),"الإعدادات");
    assert.equal(await switchPage.locator('[data-locale="ar"]').getAttribute("aria-pressed"),"true");
    await switchPage.waitForFunction(async()=>{
        const {openSaves}=await import("./saves.js");
        const saves=await openSaves("rgine.gallery");
        const record=await saves.load("locale");saves.close();
        return record?.version===3&&record.payload.tag==="ar";
    });
    await switchPage.locator('[data-action="Escape"]').click();
    await enter();
    assert.equal(await switchPage.locator("main h1").textContent(),"معرض Rgine");
    await switchPage.locator('.grid [data-action="retro_1"]').click();
    await switchPage.evaluate(()=>window.advance(2));
    await switchPage.locator(".top [data-action=Escape]").click();
    await switchPage.evaluate(()=>window.advance(2));
    assert.equal(await switchPage.locator("main h1").textContent(),"معرض Rgine",
        "the selected locale should survive scene changes");
    await switchPage.reload();
    await waitForFrame(switchPage);
    await enter();
    assert.equal(await switchPage.locator("main h1").textContent(),"معرض Rgine",
        "the selected locale should survive reloads");
    await saveContext.close();
    console.log("Arabic RTL, Japanese CJK and per-key fallback passed");
} finally {await browser?.close();server?.close();}
