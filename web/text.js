// Text of the page's HUD with the project's icons and coloured parts, as the
// native players draw them in crates/host/src/text_icons.rs.
let icons = {};
let pattern;
// The last value of each element, because its text lacks the icons.
const shown = new WeakMap();

export function setTextIcons(declared = {}) {
    icons = {};
    for (const [name, icon] of Object.entries(declared)) {
        icons[`:${name}:`] = {name, ...icon};
        if (icon.character) icons[icon.character] = {name, ...icon};
    }
    // A name has no characters with a meaning in a pattern, and neither has a symbol.
    pattern = Object.keys(icons).length &&
        new RegExp(`(${Object.keys(icons).join("|")})\uFE0F?`, "u");
}

function image({name, src, height, raise, before, after, label, pixelated}) {
    const element = document.createElement("img");
    element.src = src;
    element.alt = label ?? name;
    element.draggable = false;
    element.style.cssText = `all:unset;display:inline;height:${height}em;width:auto;vertical-align:${raise}em;` +
        `margin-inline:${before}em ${after}em;pointer-events:none;user-select:none;` +
        (pixelated ? "image-rendering:pixelated" : "");
    return element;
}

// Text without a class, which the styles of the HUD cannot select.
function part(name, ...content) {
    const element = document.createElement(name);
    element.append(...content);
    return element;
}

// Scripts that break between any two characters, as in ui_flow.rs.
const WORDS = /([\s\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uffef])/u;

function withIcons(text) {
    if (!pattern || !pattern.test(text)) return [text];
    const output = [];
    let word = [];
    const finish = () => {
        // An icon stays on the line of the word that it touches.
        if (word.length > 1) {
            const kept = part("rgine-word", ...word);
            kept.style.whiteSpace = "nowrap";
            output.push(kept);
        } else output.push(...word);
        word = [];
    };
    // Every second item is an icon, and then every second one a space or a letter.
    for (const [index, piece] of text.split(pattern).entries()) {
        if (index % 2) {
            word.push(image(icons[piece]));
            continue;
        }
        for (const [at, item] of piece.split(WORDS).entries()) {
            if (at % 2) {
                finish();
                output.push(item);
            } else if (item) word.push(item);
        }
    }
    finish();
    return output;
}

// Show a text, or a list of `{text, color}`. One element holds a text with icons,
// so that a flex container keeps it together.
export function setText(element, value) {
    const runs = Array.isArray(value) && value.length && value.every(run => typeof run?.text === "string") && value;
    const key = runs ? JSON.stringify(runs) : String(value ?? "");
    if (shown.get(element) === key) return;
    shown.set(element, key);
    if (!runs) {
        const content = withIcons(key);
        if (content.length === 1 && content[0] === key) element.textContent = key;
        else element.replaceChildren(part("rgine-text", ...content));
        return;
    }
    element.replaceChildren(part("rgine-text", ...runs.map(({text, color}) => {
        const run = part("rgine-run", ...withIcons(text));
        run.style.color = color;
        return run;
    })));
}

// Show the icons in the authored text of a parsed HUD.
export function addTextIcons(content) {
    if (!pattern) return;
    const walker = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
    const texts = [];
    while (walker.nextNode()) {
        const node = walker.currentNode;
        if (node.parentNode.localName !== "style" && pattern.test(node.data)) texts.push(node);
    }
    for (const node of texts) node.replaceWith(part("rgine-text", ...withIcons(node.data)));
}
