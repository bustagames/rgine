// Ask the player of a phone to turn it when a scene opens that needs the other
// orientation. Native players draw the same picture in crates/host/src/turn_hint.rs.
const SHOWN = 4000;
const PICTURE = `<style>
:host{all:initial;position:fixed;inset:0;z-index:9000;display:grid;place-items:center;background:#0d0f1fd1;touch-action:none}
svg{width:min(200px,80vmin);height:min(200px,80vmin);overflow:visible}
.phone{animation:turn 1.8s ease-in-out infinite}
@keyframes turn{0%,20%{transform:rotate(var(--from))}70%,100%{transform:rotate(var(--to))}}
</style>
<svg viewBox="-100 -100 200 200" aria-hidden="true">
<g fill="none" stroke="#ffd12e" stroke-width="9"><path d="M0-83.5A83.5 83.5 0 0 0-83.5 0"/><path d="M0 83.5A83.5 83.5 0 0 0 83.5 0"/></g>
<path fill="#ffd12e" d="M-100.5 0h34l-17 17zM100.5 0h-34l17-17z"/>
<g class="phone"><rect x="-28.5" y="-53.5" width="57" height="107" rx="9" fill="#242b4d" stroke="#fff" stroke-width="5"/>
<rect x="-9" y="43" width="18" height="3" rx="1.5" fill="#fff"/></g></svg>`;

let wanted, hint, timer;

// Desktop pages can have any shape, so only a device used by touch counts.
const heldWrong = () => matchMedia("(pointer:coarse)").matches &&
    (wanted === "landscape" ? innerWidth < innerHeight : innerWidth > innerHeight);

function dismiss() {
    clearTimeout(timer);
    hint?.remove();
    hint = undefined;
}

// `orientation` is what the new scene needs: landscape, portrait or nothing.
export function followOrientation(orientation) {
    if (orientation === wanted) return;
    wanted = orientation;
    dismiss();
    if (!wanted || !heldWrong()) return;
    hint = document.createElement("rgine-turn-hint");
    hint.setAttribute("role", "img");
    hint.setAttribute("aria-label", "Turn your device");
    hint.style.setProperty("--from", wanted === "landscape" ? "0deg" : "90deg");
    hint.style.setProperty("--to", wanted === "landscape" ? "-90deg" : "0deg");
    hint.attachShadow({mode:"open"}).innerHTML = PICTURE;
    // The buttons below it do not get this touch.
    hint.addEventListener("click", dismiss);
    document.body.append(hint);
    timer = setTimeout(dismiss, SHOWN);
}

addEventListener("resize", () => {
    if (hint && !heldWrong()) dismiss();
});
