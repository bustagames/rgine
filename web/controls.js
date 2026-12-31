// Virtual controls emit the same normalized axes and actions as other devices.
export function validateControls(root, actions) {
    for (const el of root.querySelectorAll("[data-stick]")) {
        const zone = Number(el.dataset.deadzone ?? .14);
        if (!["move","look"].includes(el.dataset.stick) || !(zone >= 0 && zone < 1)) {
            throw Error("Expected data-stick move or look and data-deadzone in [0,1)");
        }
    }
    for (const el of root.querySelectorAll("[data-floating]")) {
        if (el.dataset.stick !== "move") throw Error("data-floating needs data-stick move");
    }
    for (const el of root.querySelectorAll("[data-button]")) {
        if (!["press","hold"].includes(el.dataset.button) || !actions.includes(el.dataset.action)) {
            throw Error("Virtual buttons need press or hold and a declared action");
        }
    }
}

import {uiScale} from "./ui-scale.js";

// Authored pixels from the anchor of a floating stick to its full strength.
const FLOATING_RADIUS = 44;

export function virtualControls(hud, action, activateAudio, buttonSound) {
    const contacts = new Map();
    function drag(contact, event) {
        const el = contact.el;
        const rect = el.getBoundingClientRect();
        const scale = uiScale();
        const place = [event.clientX - rect.left, event.clientY - rect.top];
        const floating = el.dataset.floating !== undefined;
        if (floating && !contact.anchor) {
            contact.anchor = place;
            el.style.setProperty("--anchor-x", place[0] / scale + "px");
            el.style.setProperty("--anchor-y", place[1] / scale + "px");
        }
        const middle = contact.anchor ?? [rect.width / 2, rect.height / 2];
        const radius = floating ? FLOATING_RADIUS * scale : Math.max(1, Math.min(rect.width, rect.height) * .32);
        const x = (place[0] - middle[0]) / radius;
        const y = (place[1] - middle[1]) / radius;
        const distance = Math.hypot(x,y);
        const zone = Number(el.dataset.deadzone ?? .14);
        const length = Math.min(1,distance);
        const dx = x / (distance || 1), dy = y / (distance || 1);
        const power = Math.max(0, length - zone) / (1 - zone);
        contact.x = power * dx;
        contact.y = -power * dy;
        el.style.setProperty("--stick-x", dx * length * radius / scale + "px");
        el.style.setProperty("--stick-y", dy * length * radius / scale + "px");
    }
    function release(id) {
        const contact = contacts.get(id);
        if (!contact) return;
        contacts.delete(id);
        const el = contact.el;
        el.removeAttribute("data-active");
        for (const name of ["--stick-x","--stick-y","--anchor-x","--anchor-y"]) el.style.removeProperty(name);
        if (el.hasPointerCapture(id)) el.releasePointerCapture(id);
    }
    hud.addEventListener("pointerdown", event => {
        const el = event.target.closest("[data-stick],[data-button]");
        if (!el || event.button !== 0) return;
        event.preventDefault();
        for (const active of contacts.values()) if (active.el === el) return;
        activateAudio();
        el.setPointerCapture(event.pointerId);
        const contact = {el, x:0, y:0};
        contacts.set(event.pointerId, contact);
        el.setAttribute("data-active","");
        if (el.dataset.stick) drag(contact,event);
        else {
            buttonSound(el.dataset.buttonSound ?? "default");
            action(el.dataset.action);
        }
    });
    hud.addEventListener("pointermove", event => {
        const contact = contacts.get(event.pointerId);
        if (contact?.el.dataset.stick) drag(contact,event);
    });
    for (const type of ["pointerup","pointercancel","lostpointercapture"]) {
        hud.addEventListener(type, event => release(event.pointerId));
    }
    hud.addEventListener("contextmenu", event => {
        if (event.target.closest("[data-stick],[data-button]")) event.preventDefault();
    });
    return {
        clear() {
            for (const id of contacts.keys()) release(id);
        },
        sample(movement, look) {
            for (const [id, {el,x,y}] of contacts) {
                if (!el.isConnected || el.closest("[hidden]")) {
                    release(id);
                } else if (el.dataset.stick === "move") {
                    movement[0] = Math.max(-1, Math.min(1, movement[0] + x));
                    movement[1] = Math.max(-1, Math.min(1, movement[1] + y));
                } else if (el.dataset.stick === "look") {
                    look[0] += x * 2.5;
                    look[1] += y * 2.5;
                } else if (el.dataset.button === "hold") {
                    action(el.dataset.action);
                }
            }
        }
    };
}

// The browser's rich HUD owns its own visual feedback. Keep its input and
// gameplay effects in the existing click and virtual-control handlers.
export function buttonFeedback(hud) {
    const selector = "button,[data-button]";
    const contacts = new Map();
    const states = new WeakMap();
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    function state(button) {
        if (!states.has(button)) states.set(button, {hover:false, animation:null});
        return states.get(button);
    }
    function animate(button, duration, pulse = false) {
        const effect = button.dataset.buttonFeedback ?? "scale";
        if (effect === "none" || reduced.matches) return;
        const current = state(button);
        const held = [...contacts.values()].some(contact => contact.button === button && contact.inside);
        const tone = held ? -1 : current.hover ? 1 : 0;
        const property = effect === "scale" ? "scale" : "filter";
        const from = getComputedStyle(button)[property];
        current.animation?.cancel();
        const authored = getComputedStyle(button)[property];
        const value = t => {
            if (effect === "tint") {
                return (authored === "none" ? "" : authored + " ")
                    + `brightness(${1 + t * (t < 0 ? .25 : .14)})`;
            }
            const factor = 1 + t * (t < 0 ? .08 : .04);
            return authored === "none" ? String(factor)
                : authored.split(" ").map(axis => Number(axis) * factor).join(" ");
        };
        const frames = [{[property]:from}];
        if (pulse) frames.push({[property]:value(-1), offset:1/3});
        frames.push({[property]:value(tone)});
        const animation = button.animate(frames, {duration, easing:"ease-out", fill:"forwards"});
        current.animation = animation;
        animation.onfinish = () => {
            if (tone === 0 && current.animation === animation) {
                animation.cancel();
                current.animation = null;
            }
        };
    }
    function inside(contact, {clientX, clientY}) {
        const {left, right, top, bottom} = contact.rect;
        return clientX >= left && clientX < right && clientY >= top && clientY < bottom;
    }
    function release(event) {
        const contact = contacts.get(event.pointerId);
        if (!contact) return;
        contacts.delete(event.pointerId);
        const quick = event.type === "pointerup" && inside(contact, event)
            && event.timeStamp - contact.start < 165;
        state(contact.button).rejected = event.type === "pointerup" && !inside(contact, event)
            ? event.timeStamp : undefined;
        animate(contact.button, quick ? 150 : 230, quick);
    }
    hud.addEventListener("pointerdown", event => {
        const button = event.target.closest(selector);
        if (!button || event.button !== 0 || button.disabled) return;
        const rect = button.getBoundingClientRect();
        // Reverse our visual scale to keep edge hit testing steady while held.
        const current = state(button);
        current.rejected = undefined;
        const scale = current.animation && button.dataset.buttonFeedback !== "tint"
            ? Number.parseFloat(getComputedStyle(button).scale) || 1 : 1;
        const dx = (rect.width - rect.width / scale) / 2;
        const dy = (rect.height - rect.height / scale) / 2;
        contacts.set(event.pointerId, {button, start:event.timeStamp, inside:true,
            rect:{left:rect.left+dx, right:rect.right-dx, top:rect.top+dy, bottom:rect.bottom-dy}});
        animate(button, 230);
    }, true);
    window.addEventListener("pointermove", event => {
        const contact = contacts.get(event.pointerId);
        if (!contact) return;
        const over = inside(contact, event);
        if (contact.inside !== over) {
            contact.inside = over;
            animate(contact.button, 230);
        }
    }, true);
    for (const type of ["pointerup","pointercancel","lostpointercapture"]) {
        window.addEventListener(type, release, true);
    }
    for (const type of ["pointerover","pointerout"]) {
        hud.addEventListener(type, event => {
            if (event.pointerType !== "mouse") return;
            const button = event.target.closest(selector);
            if (!button || button.disabled || button.contains(event.relatedTarget)) return;
            state(button).hover = type === "pointerover";
            animate(button, 130);
        });
    }
    return {
        tap(button) { animate(button, 150, true); },
        accepts(button, event) {
            const rejected = states.get(button)?.rejected;
            return event.detail === 0 || rejected === undefined || event.timeStamp - rejected > 500;
        },
        clear() {
            for (const {button} of contacts.values()) state(button).animation?.cancel();
            contacts.clear();
            for (const button of hud.querySelectorAll(selector)) {
                states.get(button)?.animation?.cancel();
                states.delete(button);
            }
        }
    };
}

// Keep only the latest position of each moving contact until the next tick.
export function queuePointer(pointers, pointer) {
    if (pointer.phase === "move") {
        const last = pointers.findLastIndex(({id}) => id === pointer.id);
        if (last >= 0 && pointers[last].phase === "move") {
            pointers[last] = pointer;
            return;
        }
    }
    pointers.push(pointer);
}
