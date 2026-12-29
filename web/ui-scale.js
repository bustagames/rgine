// Draw the page's HUD at the project's scale and inside the scene's play area, as
// the engine canvas does. The HUD is laid out on a page that is smaller by the
// scale and then enlarged to fill the area.
const SKIPPED = String.raw`/\*[\s\S]*?\*/|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|url\([^)]*\)`;
const NUMBER = String.raw`(?<![\w#.-])[-+]?(?:\d+\.?\d*|\.\d+)`;
const SCREEN = new RegExp(`${SKIPPED}|(?<media>@media[^{]*)|` +
    String.raw`(?<screen>${NUMBER}[dsl]?v(?:w|h|min|max)\b|\benv\([^()]*\))`, "gi");
const LENGTH = new RegExp(String.raw`(${NUMBER})(px|r?em)\b`, "gi");
const VIEW_LENGTH = /^(.*?)[dsl]?(v(?:w|h|min|max))$/i;
const FEATURE = /\(\s*(?:(min-|max-)?(width|height|aspect-ratio)\s*:\s*([^()]+)|orientation\s*:\s*(portrait|landscape))\s*\)/gi;
// The authored text of each style element that this module changed.
const authored = new Map();
let scale = 1;
let area;

// Whether the play area passes one media feature about the size of the screen.
function passes(limit, feature, value, orientation) {
    const {width, height} = area;
    if (orientation) return (orientation.toLowerCase() === "portrait") === (height >= width);
    let actual, wanted;
    if (feature.toLowerCase() === "aspect-ratio") {
        const [across, down = 1] = value.split("/").map(Number);
        [actual, wanted] = [width / height, across / down];
    } else {
        const [, number, unit = "px"] = /^\s*([-+.\d]+)(px|r?em)?\s*$/i.exec(value) ?? [];
        actual = feature.toLowerCase() === "width" ? width : height;
        wanted = number * scale * (unit.toLowerCase() === "px" ? 1 : 16);
    }
    if (!limit) return Math.abs(actual - wanted) < 1e-6;
    return limit.toLowerCase() === "min-" ? actual >= wanted : actual <= wanted;
}

// Lengths of the screen keep their size, so they shrink before the enlargement.
// A media query compares the real page, so its lengths grow. In a play area, both
// measure that area instead.
function convert(css) {
    return css.replace(SCREEN, (text, ...rest) => {
        const {media, screen} = rest.at(-1);
        if (media && area) {
            return media.replace(FEATURE, (_, ...parts) => passes(...parts) ? "(min-width:0px)" : "(max-width:0px)");
        }
        if (media) return media.replace(LENGTH, (_, number, unit) => number * scale + unit);
        if (!screen) return text;
        if (!area) return `calc(${screen} / var(--rgine-ui-scale))`;
        const [, number, unit] = VIEW_LENGTH.exec(screen) ?? [];
        if (unit) return `calc(${number} * var(--rgine-${unit.toLowerCase()}))`;
        const inset = /safe-area-inset-(top|right|bottom|left)/i.exec(screen)?.[1].toLowerCase();
        return inset ? `calc(var(--rgine-safe-${inset}) / var(--rgine-ui-scale))` : screen;
    });
}

// Prepare a parsed HUD before it enters the page.
export function scaleHud(content) {
    authored.clear();
    for (const style of content.querySelectorAll("style")) {
        authored.set(style, style.textContent);
        style.textContent = convert(style.textContent);
    }
    for (const node of content.querySelectorAll("[style]")) {
        node.setAttribute("style", convert(node.getAttribute("style")));
    }
}

// Set the scale, or remove it with undefined. `region` holds the play area in CSS
// pixels as left, top, width, height and its insets, if the scene has one.
export function setUiScale(value, region) {
    const root = document.querySelector("rgine-ui");
    const factor = value ?? 1;
    const previous = area && [area.width, area.height].join();
    area = undefined;
    if (region) {
        const [left, top, width, height, ...insets] = region;
        area = {width, height};
        const units = {vw:width, vh:height, vmin:Math.min(width, height), vmax:Math.max(width, height)};
        root.style.cssText = `position:fixed;left:${left}px;top:${top}px;` +
            `width:${width / factor}px;height:${height / factor}px;pointer-events:none;` +
            `transform-origin:0 0;transform:scale(${factor});--rgine-ui-scale:${factor};` +
            ["top", "right", "bottom", "left"].map((side, at) => `--rgine-safe-${side}:${insets[at]}px;`).join("") +
            Object.entries(units).map(([unit, size]) => `--rgine-${unit}:${size / 100 / factor}px;`).join("");
    } else if (value === undefined) root.removeAttribute("style");
    else {
        const size = 100 / value + "%";
        root.style.cssText = `position:fixed;left:0;top:0;width:${size};height:${size};pointer-events:none;` +
            `transform-origin:0 0;transform:scale(${value});--rgine-ui-scale:${value}`;
    }
    if (scale === factor && previous === (area && [area.width, area.height].join())) return;
    scale = factor;
    for (const [style, css] of authored) style.textContent = convert(css);
}

// Visible CSS pixels in one authored pixel of the HUD.
export const uiScale = () => scale;
