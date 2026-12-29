// Draws the textures of Monster Match and its cover from vector shapes.
// Run from the engine checkout with Chrome and the browser tests' Playwright:
//   node samples/gallery/game/monster-match/source/art.mjs
import {chromium} from "../../../../../.toolchain/node_modules/playwright-core/index.mjs";
import {fileURLToPath} from "node:url";

const textures = fileURLToPath(new URL("../assets/textures/", import.meta.url));
const covers = fileURLToPath(new URL("../../menu/assets/textures/", import.meta.url));

const INK = "#2a1838";

// Eyes and mouths. A pose is idle, blink or happy.
const eye = (x, y, r, pose, look = [0, 1]) => pose === "idle"
    ? `<circle cx="${x}" cy="${y}" r="${r}" fill="#fff"/>
       <circle cx="${x + look[0]}" cy="${y + look[1]}" r="${r * .62}" fill="${INK}"/>
       <circle cx="${x + look[0] - r * .22}" cy="${y + look[1] - r * .26}" r="${r * .24}" fill="#fff"/>
       <circle cx="${x + look[0] + r * .24}" cy="${y + look[1] + r * .24}" r="${r * .12}" fill="#fff"/>`
    : pose === "blink"
        ? `<path d="M${x - r * .8} ${y} q${r * .8} ${r * .7} ${r * 1.6} 0" ${line(5)}/>`
        : `<path d="M${x - r * .8} ${y + r * .3} q${r * .8} ${-r * 1.2} ${r * 1.6} 0" ${line(5.5)}/>`;
const line = (width, color = INK) => `fill="none" stroke="${color}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"`;
const smile = (x, y, w, pose, tongue = "#ff7d8f") => pose === "happy"
    ? `<path d="M${x - w} ${y - 2} h${2 * w} q-1 ${w * 1.35} ${-w} ${w * 1.35} q${-w + 1} 0 ${-w} ${-w * 1.35}z" fill="${INK}" stroke="${INK}" stroke-width="3" stroke-linejoin="round"/>
       <ellipse cx="${x}" cy="${y + w * .92}" rx="${w * .5}" ry="${w * .3}" fill="${tongue}"/>`
    : `<path d="M${x - w} ${y} q${w} ${w * .95} ${2 * w} 0" ${line(4.5)}/>`;
const blush = (x, y, gap, color) => `<ellipse cx="${x - gap}" cy="${y}" rx="7" ry="4.5" fill="${color}"/><ellipse cx="${x + gap}" cy="${y}" rx="7" ry="4.5" fill="${color}"/>`;
const shine = (d, opacity = .45) => `<path d="${d}" fill="#fff" opacity="${opacity}"/>`;
const body = (d, id, dark) => `<path d="${d}" fill="url(#${id})" stroke="${dark}" stroke-width="5" stroke-linejoin="round"/>`;
const shade = (id, light, base) => `<radialGradient id="${id}" cx=".4" cy=".25" r=".85"><stop offset="0" stop-color="${light}"/><stop offset="1" stop-color="${base}"/></radialGradient>`;

// A round body whose fur hangs down in tufts on both sides.
function fur() {
    const right = [[92, 25], [106, 34], [104, 37], [117, 49], [113, 51], [124, 65], [118, 66], [126, 81], [119, 81],
        [123, 96], [115, 94], [115, 109], [106, 105], [101, 118], [92, 113], [84, 124], [76, 117], [64, 125]];
    const corners = [...right, ...right.slice(0, -1).reverse().map(([x, y]) => [128 - x, y])];
    // Tips and notches take turns. Curve out to each tip and straight back in.
    return "M64 20 Q80 19 92 25" + corners.slice(1).map(([x, y], at) => {
        const [px, py] = corners[at];
        const [mx, my] = [(px + x) / 2, (py + y) / 2];
        return ` Q${(mx + (mx - 64) * .06).toFixed(1)} ${(my + (my - 66) * .06).toFixed(1)} ${x} ${y}`;
    }).join("") + " Q48 19 64 20z";
}

const MONSTERS = [
    // Red: a baby dragon.
    pose => `<defs>${shade("red", "#ff8b72", "#e5344a")}</defs>
        <path d="M14 70 q-12 -22 2 -32 q2 10 12 12z M114 70 q12 -22 -2 -32 q-2 10 -12 12z" fill="#ffb04d" stroke="#96162f" stroke-width="4.5" stroke-linejoin="round"/>
        <path d="M30 28 q-6 -16 2 -23 q12 4 18 16z M98 28 q6 -16 -2 -23 q-12 4 -18 16z" fill="#ffe1a0" stroke="#96162f" stroke-width="4.5" stroke-linejoin="round"/>
        ${body("M64 16 C104 16 114 34 114 68 C114 104 102 118 64 118 C26 118 14 104 14 68 C14 34 24 16 64 16z", "red", "#96162f")}
        <path d="M56 17 l8 -10 l8 10 q-8 6 -16 0z" fill="#ffb04d" stroke="#96162f" stroke-width="4" stroke-linejoin="round"/>
        <ellipse cx="64" cy="90" rx="37" ry="23" fill="#ffd9a8"/>
        <ellipse cx="53" cy="79" rx="3.6" ry="4.6" fill="#b04a3a"/><ellipse cx="75" cy="79" rx="3.6" ry="4.6" fill="#b04a3a"/>
        ${eye(41, 55, 13.5, pose, [2, 1])}${eye(87, 55, 13.5, pose, [-2, 1])}
        ${blush(64, 74, 44, "#ff9aa0")}
        ${smile(64, 91, 13, pose)}
        ${pose === "happy" ? "" : `<path d="M53 95 l4 8 l4 -5z" fill="#fff" stroke="${INK}" stroke-width="1.5" stroke-linejoin="round"/>`}
        ${shine("M28 40 q6 -14 22 -16 q-12 8 -16 20 q-6 4 -6 -4z")}`,
    // Green: a slime with one eye.
    pose => `<defs>${shade("green", "#b8f56a", "#3fb83c")}</defs>
        ${body("M64 10 C98 10 112 34 113 66 C114 84 118 96 118 106 C118 118 104 120 98 112 C93 106 88 108 85 114 C81 121 70 121 66 113 C63 108 58 108 55 113 C50 121 40 120 37 113 C34 107 30 107 26 113 C21 121 10 117 10 106 C10 96 14 84 15 66 C16 34 30 10 64 10z", "green", "#1c6b2c")}
        <circle cx="30" cy="84" r="5" fill="#e6ffb0" opacity=".7"/><circle cx="98" cy="40" r="4" fill="#e6ffb0" opacity=".7"/><circle cx="102" cy="86" r="6" fill="#e6ffb0" opacity=".55"/>
        ${pose === "idle" ? `<circle cx="64" cy="52" r="26" fill="#fff" stroke="#1c6b2c" stroke-width="4"/><circle cx="64" cy="54" r="16.5" fill="#2f8f8a"/><circle cx="64" cy="54" r="10" fill="${INK}"/><circle cx="58" cy="46" r="6" fill="#fff"/><circle cx="71" cy="60" r="3" fill="#fff"/>`
        : pose === "blink" ? `<circle cx="64" cy="52" r="26" fill="#6fd24a" stroke="#1c6b2c" stroke-width="4"/><path d="M41 55 q23 15 46 0" ${line(5.5)}/>`
        : `<circle cx="64" cy="52" r="26" fill="#6fd24a" stroke="#1c6b2c" stroke-width="4"/><path d="M44 60 q20 -26 40 0" ${line(6)}/>`}
        ${smile(64, 88, 13, pose)}
        ${shine("M27 46 q5 -20 21 -26 q-10 12 -13 28 q-7 6 -8 -2z", .55)}`,
    // Orange: a round ball of fur with horns, heavy brows and a toothy grin.
    pose => `<defs>${shade("orange", "#ffb950", "#f97f1a")}</defs>
        <path d="M52 24 Q50 12 44 8 M58 22 Q58 10 54 5 M64 22 Q65 9 66 4 M70 22 Q71 10 76 6 M76 24 Q79 13 85 10" ${line(7, "#9a4208")}/><path d="M52 24 Q50 12 44 8 M58 22 Q58 10 54 5 M64 22 Q65 9 66 4 M70 22 Q71 10 76 6 M76 24 Q79 13 85 10" ${line(2.6, "#ff9a30")}/>
        ${[1, -1].map(side => `<g transform="translate(64 0) scale(${side} 1)"><path d="M22 34 Q42 26 41 4 Q60 18 54 46z" fill="#ffe9a6" stroke="#8a3d08" stroke-width="3.5" stroke-linejoin="round"/><path d="M43 15 q5 2 9 1 M38 24 q8 5 17 5" ${line(3.5, "#e8a13a")}/></g>`).join("")}
        ${body(fur(), "orange", "#9a4208")}
        <path d="M29 40 l-2 7 M99 40 l2 7 M20 62 l-1 7 M108 62 l1 7 M40 105 l1 7 M52 109 l0 7 M76 109 l0 7 M88 105 l-1 7 M24 94 l3 6 M104 94 l-3 6 M61 28 l0 5 M68 29 l0 5" ${line(3.5, "#b9520c")}/>
        ${[43, 85].map((x, at) => pose === "idle"
            ? `<circle cx="${x}" cy="57" r="16.5" fill="#ffe14d" stroke="#7d3306" stroke-width="4"/><circle cx="${x + (at ? -3 : 3)}" cy="58" r="8" fill="${INK}"/><circle cx="${x + (at ? -6 : 0)}" cy="54.500" r="3" fill="#fff"/>`
            : `<circle cx="${x}" cy="57" r="16.5" fill="#ffcf85" stroke="#7d3306" stroke-width="4"/>` + (pose === "blink"
                ? `<path d="M${x - 11} 58 q11 9 22 0" ${line(5)}/>`
                : `<path d="M${x - 10} 61 q10 -15 20 0" ${line(5.5)}/>`)).join("")}
        <g transform="translate(0 ${pose === "happy" ? -4 : 0})"><path d="M27 41 Q38 29 55 33 M101 41 Q90 29 73 33" ${line(8.5, "#7a3208")}/></g>
        <path d="M59 69 h10 l-5 6z" fill="#5e2405" stroke="#5e2405" stroke-width="3" stroke-linejoin="round"/>
        ${pose === "happy"
            ? `<path d="M23 76 Q64 90 105 76 Q100 113 64 113 Q28 113 23 76z" fill="${INK}" stroke="#5e2405" stroke-width="4.500" stroke-linejoin="round"/>
               <ellipse cx="64" cy="105" rx="17" ry="6.500" fill="#ff7d8f"/>
               <path d="M29 80 L36 92 L44 84 L53 96 L64 86 L75 96 L84 84 L92 92 L99 80 Q64 90 29 80z" fill="#fff8dc"/>`
            : `<path d="M22 76 Q64 90 106 76 Q98 105 64 105 Q30 105 22 76z" fill="#fff8dc" stroke="#5e2405" stroke-width="4.500" stroke-linejoin="round"/>
               <path d="M31 82 L38 94 L46 85 L55 101 L64 87 L73 101 L82 85 L90 94 L97 82" ${line(3.2, "#5e2405")}/>`}`,
    // Blue: a water monster with ear fins.
    pose => `<defs>${shade("blue", "#7fe0ff", "#2277e6")}</defs>
        <path d="M22 44 L3 30 Q9 48 4 60 Q12 66 6 82 L24 80z M106 44 L125 30 Q119 48 124 60 Q116 66 122 82 L104 80z" fill="#66f0e0" stroke="#123f94" stroke-width="4.5" stroke-linejoin="round"/>
        <path d="M44 22 Q44 6 56 12 Q62 2 70 12 Q84 6 84 22z" fill="#66f0e0" stroke="#123f94" stroke-width="4.5" stroke-linejoin="round"/>
        ${body("M36 18 H92 Q110 18 110 38 V94 Q110 118 88 118 H40 Q18 118 18 94 V38 Q18 18 36 18z", "blue", "#123f94")}
        <path d="M28 82 Q64 70 100 82 V92 Q100 109 84 109 H44 Q28 109 28 92z" fill="#d6f8ff"/>
        ${eye(43, 52, 14, pose, [1, 2])}${eye(85, 52, 14, pose, [-1, 2])}
        ${blush(64, 72, 38, "#8fb2ff")}
        ${pose === "happy" ? smile(64, 82, 17, pose)
        : `<path d="M42 84 Q64 98 86 84" ${line(4.5)}/><path d="M50 88 l3 8 l5 -5z M70 91 l5 5 l3 -8z" fill="#fff" stroke="${INK}" stroke-width="1.5" stroke-linejoin="round"/>`}
        ${shine("M28 44 q0 -16 16 -18 q-8 8 -9 20 q-6 6 -7 -2z", .55)}`,
    // Purple: a small octopus.
    pose => `<defs>${shade("purple", "#dba0ff", "#8a3ad8")}</defs>
        ${body("M64 9 C102 9 114 34 110 64 C109 74 112 80 117 88 C124 100 112 110 104 102 C103 116 88 122 82 109 C78 122 68 122 64 110 C60 122 50 122 46 109 C40 122 25 116 24 102 C16 110 4 100 11 88 C16 80 19 74 18 64 C14 34 26 9 64 9z", "purple", "#4c1690")}
        <circle cx="26" cy="96" r="3.6" fill="#f3d2ff"/><circle cx="46" cy="101" r="3.6" fill="#f3d2ff"/><circle cx="64" cy="102" r="3.6" fill="#f3d2ff"/><circle cx="82" cy="101" r="3.6" fill="#f3d2ff"/><circle cx="102" cy="96" r="3.6" fill="#f3d2ff"/>
        <circle cx="84" cy="24" r="5" fill="#b866f0"/><circle cx="95" cy="34" r="3.4" fill="#b866f0"/>
        ${eye(44, 53, 15, pose, [2, 0])}${eye(84, 53, 15, pose, [-2, 0])}
        ${blush(64, 74, 38, "#ff9fe0")}
        ${pose === "happy" ? smile(64, 73, 12, pose) : `<ellipse cx="64" cy="77" rx="6.5" ry="7.5" fill="${INK}"/><ellipse cx="64" cy="81" rx="3.6" ry="3" fill="#ff7d8f"/>`}
        ${shine("M28 40 q5 -18 22 -22 q-11 10 -15 24 q-6 5 -7 -2z", .5)}`,
    // Yellow: a spiky one with three eyes.
    pose => `<defs>${shade("yellow", "#fff38a", "#f7b500")}</defs>
        <path d="M46 20 Q40 6 30 6 M82 20 Q88 6 98 6" ${line(5, "#8f6200")}/>
        <circle cx="29" cy="8" r="6.5" fill="#ff7d5c" stroke="#8f6200" stroke-width="3.5"/><circle cx="99" cy="8" r="6.5" fill="#ff7d5c" stroke="#8f6200" stroke-width="3.5"/>
        ${body("M64 14 Q74 14 80 22 Q94 18 99 29 Q112 32 109 46 Q121 54 114 66 Q121 79 109 87 Q111 101 98 104 Q93 116 79 112 Q72 121 64 119 Q56 121 49 112 Q35 116 30 104 Q17 101 19 87 Q7 79 14 66 Q7 54 19 46 Q16 32 29 29 Q34 18 48 22 Q54 14 64 14z", "yellow", "#8f6200")}
        ${eye(64, 40, 12, pose, [0, 1])}${eye(40, 62, 12, pose, [2, 0])}${eye(88, 62, 12, pose, [-2, 0])}
        ${blush(64, 80, 36, "#ffb066")}
        ${smile(64, 81, 15, pose)}
        ${shine("M26 48 q2 -12 14 -14 q-6 7 -7 15 q-5 5 -7 -1z", .7)}`,
];

const cell = (x, y, content, size = 128, box = 128) => `<svg x="${x}" y="${y}" width="${size}" height="${size}" viewBox="0 0 ${box} ${box}">${content}</svg>`;
// Gradient names must differ between copies on one page.
let copies = 0;
const monster = (index, pose, x, y, size = 128) => {
    const mark = "m" + copies++;
    return cell(x, y, MONSTERS[index](pose).replace(/id="(\w+)"/g, `id="${mark}$1"`).replace(/url\(#(\w+)\)/g, `url(#${mark}$1)`), size);
};

const HAND = `<g transform="rotate(-14 64 64)">
    <path d="M52 58 V18 q0 -10 9 -10 q9 0 9 10 V48 q3 -6 10 -5 q8 1 8 8 q3 -4 9 -2 q7 2 7 10 q3 -2 7 0 q5 3 5 10 V88 q0 30 -28 32 H76 q-14 0 -23 -14 L32 78 q-6 -9 0 -14 q6 -5 13 1z"
        fill="#fff" stroke="${INK}" stroke-width="5.5" stroke-linejoin="round"/>
    <path d="M70 48 V64 M88 52 V66 M104 60 V70" ${line(4, "#c9bcd8")}/></g>`;
const star = (cx, cy, outer, inner, fill, stroke = "none", width = 0) => {
    const points = Array.from({length:10}, (_, i) => {
        const [r, a] = [i % 2 ? inner : outer, i * Math.PI / 5 - Math.PI / 2];
        return `${(cx + r * Math.cos(a)).toFixed(1)},${(cy + r * Math.sin(a)).toFixed(1)}`;
    });
    return `<polygon points="${points.join(" ")}" fill="${fill}" stroke="${stroke}" stroke-width="${width}" stroke-linejoin="round"/>`;
};

// Every sprite that is not a monster. The game's `art` module has the same rectangles.
const PARTS = [
    cell(768, 0, `<rect x="2" y="2" width="124" height="124" rx="26" fill="#fff"/>`),
    cell(896, 0, `<rect x="8" y="8" width="112" height="112" rx="28" fill="none" stroke="#fff" stroke-width="11"/>`),
    cell(768, 128, `<defs><radialGradient id="glow"><stop offset="0" stop-color="#fff"/><stop offset=".45" stop-color="#fff" stop-opacity=".55"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient></defs><circle cx="64" cy="64" r="63" fill="url(#glow)"/>`),
    cell(896, 128, HAND),
    cell(768, 256, `<circle cx="32" cy="32" r="28" fill="#fff"/>`, 64, 64),
    cell(832, 256, star(32, 33, 29, 14, "#fff"), 64, 64),
    cell(896, 256, `<circle cx="32" cy="32" r="27" fill="#43c463" stroke="#fff" stroke-width="5"/><path d="M19 33 l9 9 l17 -19" ${line(7, "#fff")}/>`, 64, 64),
    cell(960, 256, `<rect width="64" height="64" fill="#fff"/>`, 64, 64),
    // The board for goals and moves, 344 by 92 units at two pixels each.
    `<svg x="0" y="384" width="688" height="184" viewBox="0 0 344 92">
        <rect x="2" y="6" width="340" height="84" rx="24" fill="#3a1d63" opacity=".55"/>
        <rect x="2" y="2" width="340" height="82" rx="24" fill="#fff4e2" stroke="#6b3fa8" stroke-width="4"/>
        <rect x="10" y="10" width="82" height="66" rx="17" fill="#7a4bc0"/>
        <rect x="10" y="10" width="82" height="30" rx="17" fill="#8f60d6"/>
    </svg>`,
];

const hills = (y, color, seed, height) => {
    let d = `M-20 1200 V${y}`;
    for (let i = 0; i < 5; i++) d += ` q${70} ${-height * (1 + ((seed * (i + 3)) % 5) / 5)} 140 0`;
    return `<path d="${d} V1200z" fill="${color}"/>`;
};
const BACKDROP = `<svg xmlns="http://www.w3.org/2000/svg" width="540" height="1200" viewBox="0 0 540 1200">
    <defs><linearGradient id="sky" x2="0" y2="1"><stop offset="0" stop-color="#3b2a86"/><stop offset=".45" stop-color="#8a4bbf"/><stop offset=".8" stop-color="#f58bb0"/><stop offset="1" stop-color="#ffc48a"/></linearGradient>
    <radialGradient id="halo"><stop offset="0" stop-color="#fff3c9" stop-opacity=".7"/><stop offset="1" stop-color="#fff3c9" stop-opacity="0"/></radialGradient></defs>
    <rect width="540" height="1200" fill="url(#sky)"/>
    <circle cx="430" cy="190" r="150" fill="url(#halo)"/><circle cx="430" cy="190" r="52" fill="#fff0c4"/><circle cx="414" cy="176" r="10" fill="#f2dba0"/><circle cx="446" cy="206" r="7" fill="#f2dba0"/>
    ${Array.from({length:46}, (_, i) => `<circle cx="${(i * 197 + 31) % 540}" cy="${(i * 131 + 17) % 640}" r="${1 + i % 3 * .7}" fill="#fff" opacity="${.35 + (i % 4) * .15}"/>`).join("")}
    ${[[70, 330, 1], [400, 420, .8], [180, 560, .6]].map(([x, y, s]) => `<g transform="translate(${x} ${y}) scale(${s})" fill="#fff" opacity=".2"><circle r="34"/><circle cx="40" cy="-14" r="44"/><circle cx="88" cy="2" r="34"/><rect x="-10" y="4" width="110" height="32" rx="16"/></g>`).join("")}
    ${hills(960, "#a5539f", 2, 90)}${hills(1040, "#7d3f9b", 3, 80)}${hills(1110, "#54307f", 4, 60)}
    ${[[70, 1040], [300, 1075], [470, 1030]].map(([x, y], i) => `<g transform="translate(${x} ${y})"><rect x="-9" y="0" width="18" height="60" rx="9" fill="#ffe3c4"/><path d="M-44 8 q4 -50 44 -50 q40 0 44 50z" fill="${["#ff6f8f", "#5fc9e8", "#ffb545"][i]}"/><circle cx="-18" cy="-12" r="7" fill="#fff" opacity=".85"/><circle cx="12" cy="-22" r="9" fill="#fff" opacity=".85"/></g>`).join("")}
</svg>`;

// One seamless tile for the space beside the game on wide screens.
const doodle = (x, y, turn, content) => `<g transform="translate(${x} ${y}) rotate(${turn})">${content}</g>`;
const ghost = `<path d="M-30 30 V-6 Q-30 -34 0 -34 Q30 -34 30 -6 V30 q-7.500 -10 -15 0 q-7.500 10 -15 0 q-7.500 -10 -15 0 q-7.500 10 -15 0z"/><g fill="#45298a"><circle cx="-10" cy="-6" r="6"/><circle cx="12" cy="-6" r="6"/></g>`;
const cyclops = `<path d="M-24 -26 l-6 -14 l16 7z M24 -26 l6 -14 l-16 7z"/><rect x="-32" y="-32" width="64" height="62" rx="24"/><circle cy="-4" r="15" fill="#45298a"/><circle cx="-4" cy="-9" r="5"/>`;
const tooth = `<circle r="27"/><g fill="#45298a"><circle cx="-10" cy="-7" r="4.500"/><circle cx="10" cy="-7" r="4.500"/><path d="M-13 5 h26 q-3 13 -13 13 q-10 0 -13 -13z"/></g>`;
const PATTERN = `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256"><rect width="256" height="256" fill="#45298a"/>
    <g fill="#5a3aa6">${doodle(64, 62, -10, ghost)}${doodle(192, 190, 10, cyclops)}${doodle(192, 58, 8, tooth)}${doodle(64, 194, -8, `<g transform="scale(.95)">${star(0, 0, 36, 19, "#5a3aa6")}<g fill="#45298a"><circle cx="-7" cy="-2" r="4"/><circle cx="7" cy="-2" r="4"/></g></g>`)}
    <circle cx="128" cy="126" r="7"/><circle cx="128" cy="6" r="5"/><circle cx="6" cy="126" r="5"/><circle cx="128" cy="250" r="5"/><circle cx="250" cy="126" r="5"/></g></svg>`;

const COVER = size => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 384 384">
    <svg width="384" height="384" viewBox="0 640 540 540">${BACKDROP.replace(/id="(sky|halo)"/g, 'id="c$1"').replace(/url\(#(sky|halo)\)/g, "url(#c$1)")}</svg>
    ${[[0, "idle"], [5, "happy"], [3, "idle"], [1, "idle"], [0, "happy"], [2, "idle"], [4, "idle"], [0, "idle"], [1, "happy"]].map(([index, pose], at) =>
        `<rect x="${24 + at % 3 * 114}" y="${24 + Math.floor(at / 3) * 114}" width="108" height="108" rx="24" fill="${at % 3 === 1 && at !== 1 && at !== 7 ? "#ffe89a" : "#2c1a55"}" opacity="${at === 4 ? .95 : .6}"/>`
        + monster(index, pose, 28 + at % 3 * 114, 28 + Math.floor(at / 3) * 114, 100)).join("")}</svg>`;

const sheet = () => `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="576" viewBox="0 0 1024 576">
    ${["idle", "blink", "happy"].flatMap((pose, row) => MONSTERS.map((_, index) => monster(index, pose, index * 128, row * 128))).join("")}
    ${PARTS.join("")}</svg>`;

const browser = await chromium.launch({channel:"chrome", headless:true});
const page = await browser.newPage();
async function draw(path, width, height, svg) {
    await page.setViewportSize({width, height});
    await page.setContent(`<style>body{margin:0}svg{display:block}</style>${svg}`);
    await page.screenshot({path, omitBackground:true, clip:{x:0, y:0, width, height}});
}
await draw(textures + "monsters.png", 1024, 576, sheet());
await draw(textures + "backdrop.png", 540, 1200, BACKDROP);
await draw(textures + "pattern.png", 256, 256, PATTERN);
await draw(covers + "cover-monster-match.png", 512, 512, COVER(512));
await browser.close();
