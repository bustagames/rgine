// Network fetches happen outside the simulation. Only content hashes are URLs.
// WebAssembly verifies each digest before an input or a reload can commit.
import {decoder_module, decode_media} from "./rgine_render.js";
import {copyLoading, counter, phases} from "./loading.js";

let workersAvailable = typeof Worker !== "undefined";
const mediaKeys = new WeakMap();
const digestPattern = /^[0-9a-f]{64}$/;

export function plaintextAddress(project, hash) {
    return project.mediaEncryption?.plaintext?.[hash] ?? hash;
}

export async function openMedia(project, hash, bytes) {
    const media = project.mediaEncryption;
    const plaintext = plaintextAddress(project, hash);
    if (!media?.plaintext || !Object.hasOwn(media.plaintext,hash)) return bytes;
    if (media.format !== "aes-256-gcm-v1" || !digestPattern.test(media.key) ||
        !digestPattern.test(plaintext) || bytes.length < 28) {
        throw Error("Invalid encrypted media metadata");
    }
    if (!globalThis.crypto?.subtle) {
        throw Error("Encrypted media requires Web Crypto on HTTPS or localhost");
    }
    let key = mediaKeys.get(media);
    if (!key) {
        const raw = Uint8Array.from(media.key.match(/../g), hex=>parseInt(hex,16));
        key = crypto.subtle.importKey("raw",raw,"AES-GCM",false,["decrypt"]);
        mediaKeys.set(media,key);
    }
    const decoded = await crypto.subtle.decrypt({
        name:"AES-GCM",
        iv:bytes.subarray(0,12),
        additionalData:new TextEncoder().encode(plaintext),
        tagLength:128
    },await key,bytes.subarray(12));
    return new Uint8Array(decoded);
}

async function decodeBatch(paths, sources, signal, report) {
    signal?.throwIfAborted();
    const entries = paths.map(path=>{
        const bytes = sources.get(path);
        if (!bytes) throw Error("Missing verified source for "+path);
        return [path,bytes];
    });
    if (workersAvailable && entries.length) {
        const controller = new AbortController();
        const stop = () => controller.abort(signal?.reason);
        signal?.addEventListener("abort",stop,{once:true});
        const count = Math.min(entries.length,navigator.hardwareConcurrency || 2);
        const partitions = Array.from({length:count},()=>[]);
        entries.forEach((entry,index)=>partitions[index%count].push(entry));
        let decoded = 0;
        const decodePart = async part => {
            let worker, cancelled;
            try {
                controller.signal.throwIfAborted();
                return await new Promise((resolve,reject)=>{
                    worker = new Worker(new URL("./decode.js",import.meta.url),{type:"module",name:"rgine-decode"});
                    cancelled = () => reject(controller.signal.reason);
                    controller.signal.addEventListener("abort",cancelled,{once:true});
                    worker.onmessage = ({data})=>{
                        if (data.decoded) report?.(++decoded/entries.length);
                        else if (data.error) reject(Object.assign(Error(data.error),{mediaError:true}));
                        else resolve(data.batch);
                    };
                    worker.onerror = event=>{
                        event.preventDefault();
                        reject(Error(event.message || "Worker startup failed"));
                    };
                    worker.onmessageerror = ()=>{
                        reject(Error("Worker message failed"));
                    };
                    // Preserve the verified inputs for startup/reload retries.
                    worker.postMessage({module:decoder_module(),entries:part});
                });
            } finally {
                if (cancelled) controller.signal.removeEventListener("abort",cancelled);
                worker?.terminate();
            }
        };
        try {
            const batches = await Promise.all(partitions.map(decodePart));
            signal?.throwIfAborted();
            const results = new Map(batches.flatMap(batch=>Array.from(batch)));
            return new Map(paths.map(path=>[path,results.get(path)]));
        } catch (error) {
            stop();
            signal?.throwIfAborted();
            if (error.mediaError) throw error;
            workersAvailable = false;
            console.warn("Decoder worker unavailable, using local Wasm",error);
        } finally {
            signal?.removeEventListener("abort",stop);
        }
    }
    return new Map(entries.map(([path,bytes])=>[path,decode_media(path,bytes)]));
}

export function bundleFormat(project) {
    const format = project.bundleFormat === undefined ? 1 : project.bundleFormat;
    if (format !== 1 && format !== 2) {
        throw Error(`Unsupported package bundleFormat ${String(format)}. This player reads 1 and 2. Re-export the game with its pinned engine.`);
    }
    return format;
}

export function indexFor(project) {
    const files = project.mediaEncryption ?
        Object.fromEntries(Object.entries(project.files).map(([path,hash])=>[path,plaintextAddress(project,hash)])) :
        project.files;
    return JSON.stringify({bundleFormat:bundleFormat(project), files, grids:project.stream.grids,
        materialGrids:project.stream.materialGrids ?? {}});
}

// Read a whole response and tell `received` the size of each piece. Without
// `keep` the pieces are only counted.
export async function readBody(response, received, keep = true) {
    if (!received || !response.body) return new Uint8Array(await response.arrayBuffer());
    const pieces = [];
    let size = 0;
    const reader = response.body.getReader();
    for (;;) {
        const {done, value} = await reader.read();
        if (done) break;
        if (keep) pieces.push(value);
        size += value.length;
        received(value.length);
    }
    if (!keep) return;
    const bytes = new Uint8Array(size);
    let offset = 0;
    for (const piece of pieces) {
        bytes.set(piece,offset);
        offset += piece.length;
    }
    return bytes;
}

function packSlice(project, hash) {
    if (!Object.hasOwn(project.packs ?? {}, hash)) return;
    const {file, offset, length, size, encoding, decodedLength} = project.packs[hash];
    if (!/^[a-z0-9_-]{1,48}-[a-f0-9]{64}\.rgpack$/.test(file) ||
        ![offset,length,size].every(Number.isSafeInteger) ||
        offset < 0 || length <= 0 || length > size - offset ||
        (encoding === undefined ? decodedLength !== undefined :
            !["zlib","zlib-pcm16"].includes(encoding) || !Number.isSafeInteger(decodedLength) || decodedLength <= length)) {
        throw Error("Invalid asset pack range for "+hash);
    }
    return {file,offset,end:offset+length,size,encoding,decodedLength};
}

async function unpack({encoding, decodedLength}, bytes) {
    if (decodedLength === undefined) return bytes;
    const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate")).getReader();
    const decoded = new Uint8Array(decodedLength);
    let offset = 0;
    for (;;) {
        const {done, value} = await reader.read().catch(cause=>{
            throw Error("Damaged asset pack payload",{cause});
        });
        if (done) break;
        if (value.length > decodedLength - offset) {
            await reader.cancel().catch(()=>{});
            throw Error("Invalid decoded asset pack length");
        }
        decoded.set(value,offset);
        offset += value.length;
    }
    if (offset !== decodedLength) throw Error("Invalid decoded asset pack length");
    return encoding === "zlib-pcm16" ? joinSamples(decoded) : decoded;
}

// Undo split_samples in crates/runtime/src/pack_codec.rs, which explains it.
function joinSamples(split) {
    const view = new DataView(split.buffer);
    let at = 12, channels = 0;
    while (view.getUint32(at) !== 0x64617461) { // "data"
        if (view.getUint32(at) === 0x666d7420) channels = view.getUint16(at+10,true); // "fmt "
        const size = view.getUint32(at+4,true);
        at += 8 + size + size%2;
    }
    const start = at+8;
    const frame = channels*2;
    const count = Math.floor(Math.min(view.getUint32(at+4,true),split.length-start)/frame);
    const bytes = split.slice();
    for (let channel=0;channel<channels;channel++) {
        const low = start + channel*count*2;
        const high = low + count;
        let last = 0, before = 0;
        for (let i=0,to=start+channel*2;i<count;i++,to+=frame) {
            const folded = split[low+i] | split[high+i]<<8;
            const sample = (folded>>1 ^ -(folded&1)) + 2*last - before;
            bytes[to] = sample;
            bytes[to+1] = sample>>8;
            before = last;
            last = sample<<16>>16;
        }
    }
    return bytes;
}

// A host that ignores Range sends the pack once per batch. Copy only the
// requested slices and stop reading after the last one.
async function readPack(response, offset, limit, entries, consume, received) {
    if (!response.body) throw Error("Missing asset pack response body");
    const reader = response.body.getReader();
    let index = 0;
    let bytes;
    try {
        while (index < entries.length) {
            const {done,value} = await reader.read();
            if (done || value.length > limit - offset) throw Error("Invalid asset pack response length");
            const next = offset + value.length;
            while (index < entries.length && entries[index].slice.offset < next) {
                const {hash, slice} = entries[index];
                bytes ??= new Uint8Array(slice.end - slice.offset);
                const from = Math.max(slice.offset,offset);
                const through = Math.min(slice.end,next);
                bytes.set(value.subarray(from-offset,through-offset),from-slice.offset);
                received?.(through-from);
                if (through < slice.end) break;
                await consume(hash,await unpack(slice,bytes));
                bytes = undefined;
                index++;
            }
            offset = next;
        }
    } finally {
        await reader.cancel().catch(()=>{});
    }
}

async function fetchPack(entries, signal, consume, received) {
    entries.sort((a,b)=>a.slice.offset-b.slice.offset);
    const {file,size} = entries[0].slice;
    for (let i=0;i<entries.length;i++) {
        if (entries[i].slice.size !== size || (i && entries[i-1].slice.end > entries[i].slice.offset)) {
            throw Error("Inconsistent asset pack ranges for "+file);
        }
    }
    for (let i=0;i<entries.length;) {
        const {offset} = entries[i].slice;
        let end = entries[i].slice.end;
        let j = i+1;
        while (j<entries.length && entries[j].slice.offset === end) {
            end = entries[j++].slice.end;
        }
        const response = await fetch("./"+file,{signal,headers:{Range:`bytes=${offset}-${end-1}`}});
        const range = response.headers.get("Content-Range");
        if (response.status === 200 && !range) {
            return readPack(response,0,size,entries.slice(i),consume,received);
        }
        if (response.status !== 206 || range !== `bytes ${offset}-${end-1}/${size}`) {
            await response.body?.cancel().catch(()=>{});
            throw Error("Could not read asset pack "+file+" (HTTP "+response.status+")");
        }
        await readPack(response,offset,end,entries.slice(i,j),consume,received);
        i = j;
    }
}

// An error shows `name`, because the address of a file says nothing to a person.
async function fetchLoose(hash,name,signal,received) {
    const response = await fetch("./"+hash,{signal});
    if (!response.ok) throw Error("Could not load "+name+" (HTTP "+response.status+")");
    return readBody(response,received);
}

export async function fetchContent(project, hash, signal) {
    if (!digestPattern.test(hash)) throw Error("Invalid content address");
    const slice = packSlice(project,hash);
    let bytes;
    if (slice) {
        await fetchPack([{hash,slice}],signal,(_,payload)=>{ bytes = payload; });
    } else {
        bytes = await fetchLoose(hash,hash,signal);
    }
    return openMedia(project,hash,bytes);
}

// `received` counts requested bytes, including when the server sends an entire pack.
export async function fetchBatch(project, paths, signal, validate, received) {
    const addresses = new Map();
    for (const name of paths) {
        const hash = project.files[name];
        if (!digestPattern.test(hash)) throw Error("Invalid content address for "+name);
        if (!addresses.has(hash)) addresses.set(hash, []);
        addresses.get(hash).push(name);
    }
    const groups = new Map();
    for (const hash of addresses.keys()) {
        const slice = packSlice(project,hash);
        const group = slice?.file ?? hash;
        if (!groups.has(group)) groups.set(group,[]);
        groups.get(group).push({hash,slice});
    }
    const work = groups.values();
    const data = new Map();
    const controller = new AbortController();
    const stop = () => controller.abort();
    signal?.addEventListener("abort",stop,{once:true});
    async function consume(hash,payload) {
        const bytes = await openMedia(project,hash,payload);
        controller.signal.throwIfAborted();
        for (const name of addresses.get(hash)) {
            validate(project,name,bytes);
            data.set(name,bytes);
        }
    }
    async function worker() {
        for (const entries of work) {
            const {hash,slice} = entries[0];
            if (slice) await fetchPack(entries,controller.signal,consume,received);
            else await consume(hash,await fetchLoose(hash,addresses.get(hash)[0],controller.signal,received));
        }
    }
    try {
        signal?.throwIfAborted();
        await Promise.all(Array.from({length:Math.min(4,groups.size)},worker));
        signal?.throwIfAborted();
        return data;
    } finally {
        stop();
        signal?.removeEventListener("abort",stop);
    }
}

// Startup and reload may need extra payloads requested by an enter/reload script.
// Never keep a second copy of the payloads once the player accepts the revision.
export async function prepare(project, initial, validate, apply, progress) {
    const batch = await fetchBatch(project, initial, undefined, validate, progress?.received);
    const index = indexFor(project);
    // Without worker support the runtime can decode directly into its own heap.
    const decoded = workersAvailable ? new Map() : undefined;
    for (;;) {
        try {
            return await apply(batch,index,decoded);
        } catch (error) {
            if (decoded && error.decodePaths?.length) {
                if (error.decodePaths.some(path=>decoded.has(path))) throw error;
                const media = await decodeBatch(error.decodePaths,batch,undefined,progress?.phase(.7));
                for (const [path,result] of media) decoded.set(path,result);
                continue;
            }
            const paths = error.assetPaths;
            if (!paths?.length || paths.some(name=>batch.has(name))) throw error;
            const extra = await fetchBatch(project, paths, undefined, validate);
            for (const [path,bytes] of extra) batch.set(path,bytes);
        }
    }
}

// Load assets for a likely next scene while the current one plays. Report a
// failure to the runtime, which then leaves the asset to the next scene.
export async function preload(project, paths, validate, signal) {
    try {
        const files = await fetchBatch(project,paths,signal,validate);
        const media = paths.filter(path=>/\.(png|rgm)$/.test(path));
        return {files, decoded:media.length ? await decodeBatch(media,files,signal) : new Map()};
    } catch (error) {
        return {files:new Map(), decoded:new Map(), failure:error?.message ?? String(error)};
    }
}

// Equal files share one address and arrive once.
function batchBytes(project, paths) {
    const sizes = new Map(paths.map(path=>[project.files[path],project.sizes?.[path] ?? 0]));
    return [...sizes.values()].reduce((sum,size)=>sum+size,0);
}

// One pending input owns the transfer. Escape aborts all its requests. A failed
// batch keeps the last rendered frame available and retries the original input.
// `report` replaces the panel's indicator while the page still shows its own.
export async function transfer(game, project, input, request, validate, controller, report) {
    const {signal} = controller;
    const panel = document.createElement("aside");
    panel.id = "asset-transfer";
    panel.setAttribute("role","status");
    panel.style.cssText = "position:fixed;inset:0;z-index:10000;background:#090d1f66;display:grid;place-items:center";
    const card = document.createElement("section");
    card.style.cssText = "text-align:center;max-width:80vw;background:#14172a;color:white;padding:16px;border-radius:10px;overflow-wrap:anywhere";
    const message = document.createElement("p");
    const retry = document.createElement("button");
    retry.textContent = "Retry";
    const cancel = document.createElement("button");
    cancel.textContent = "Cancel";
    cancel.onclick = () => controller.abort();
    for (const button of [retry,cancel]) button.style.cssText = "font:inherit;margin:4px;padding:8px 14px;border-radius:6px;cursor:pointer";
    const indicator = copyLoading();
    if (indicator) card.append(indicator);
    const phase = report ?? phases(indicator);
    card.append(message,retry,cancel);
    panel.append(card);
    const show = () => {
        if (!panel.isConnected) {
            if (document.pointerLockElement) document.exitPointerLock();
            document.body.append(panel);
        }
    };
    const timer = report ? undefined : setTimeout(show,180);
    const sources = new Map();
    const stop = () => controller.abort();
    window.addEventListener("pagehide",stop);
    try {
        while (!signal.aborted) {
            message.textContent = "Loading assets…";
            retry.hidden = true;
            if (indicator) indicator.hidden = false;
            try {
                if (request.decodePaths?.length) {
                    const media = await decodeBatch(request.decodePaths,sources,signal,phase(.9));
                    signal.throwIfAborted();
                    game.supply_decoded(media);
                    for (const path of request.decodePaths) sources.delete(path);
                } else {
                    const received = counter(batchBytes(project,request.assetPaths),phase(.7));
                    const loaded = await fetchBatch(project,request.assetPaths,signal,validate,received);
                    signal.throwIfAborted();
                    game.supply(loaded);
                    for (const [path,bytes] of loaded) sources.set(path,bytes);
                }
                game.step(input);
                return true;
            } catch (error) {
                if (signal.aborted) break;
                if (error.assetPaths?.length || error.decodePaths?.length) {
                    request = error;
                    continue;
                }
                // The content arrived and the tick itself failed.
                if (error.code) throw error;
                sources.clear();
                game.cancel_transfers();
                show();
                if (indicator) indicator.hidden = true;
                message.textContent = String(error);
                await new Promise(resolve => {
                    retry.hidden = false;
                    retry.onclick = () => {
                        signal.removeEventListener("abort",resolve);
                        resolve();
                    };
                    signal.addEventListener("abort",resolve,{once:true});
                });
                if (signal.aborted) break;
                // Begin a retry from the unmodified session even on a later batch.
                try {
                    game.step(input);
                    return true;
                } catch (next) {
                    if (!next.assetPaths?.length) throw next;
                    request = next;
                }
            }
        }
        return false;
    } finally {
        clearTimeout(timer);
        window.removeEventListener("pagehide",stop);
        panel.remove();
        game.cancel_transfers();
    }
}
