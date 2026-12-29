// Shows the home page in the visitor's language. The English texts are in index.html, and
// languages/TAG.json has the others by the same keys. A text without a translation stays
// in English.
const LANGUAGES = {
  en: "English", "pt-BR": "Português (Brasil)", es: "Español", de: "Deutsch", fr: "Français",
  it: "Italiano", ru: "Русский", ar: "العربية", ja: "日本語", "zh-Hans": "简体中文",
};
const CHOICE = "rgine.site.language";
const folder = new URL("languages/", document.currentScript.src);

// Another region of a language is better than the visitor's next language.
function preferredLanguage() {
  try {
    const chosen = localStorage.getItem(CHOICE);
    if (Object.hasOwn(LANGUAGES, chosen)) return chosen;
  } catch {} // The browser may deny storage. The page then asks it for the language each time.
  const language = tag => tag.toLowerCase().split("-")[0];
  for (const wanted of navigator.languages) {
    const tag = Object.keys(LANGUAGES).find(own => language(own) === language(wanted));
    if (tag) return tag;
  }
  return "en";
}

async function readTexts(tag) {
  if (tag === "en") return {};
  const response = await fetch(new URL(`${tag}.json`, folder));
  if (!response.ok) throw new Error(`Language request failed (${response.status})`);
  return response.json();
}

let selected = preferredLanguage();
let texts = readTexts(selected);
texts.catch(() => {}); // Handled once the page is ready.
// Do not show English first, but do not wait long for a slow connection either.
if (selected !== "en") {
  document.documentElement.classList.add("translating");
  setTimeout(() => document.documentElement.classList.remove("translating"), 1500);
}

document.addEventListener("DOMContentLoaded", () => {
  // Attributes that hold a key, and what the text of that key replaces.
  const places = {
    "data-l10n": "textContent", "data-l10n-alt": "alt",
    "data-l10n-label": "ariaLabel", "data-l10n-content": "content",
  };
  const english = {};
  const eachText = visit => {
    for (const [attribute, property] of Object.entries(places)) {
      for (const element of document.querySelectorAll(`[${attribute}]`)) {
        visit(element, property, element.getAttribute(attribute));
      }
    }
  };
  eachText((element, property, key) => { english[key] = element[property]; });

  const picker = document.querySelector(".language");
  const list = picker.querySelector("select");
  for (const [tag, name] of Object.entries(LANGUAGES)) {
    const option = new Option(name, tag);
    option.lang = tag;
    list.append(option);
  }
  picker.hidden = false;

  const show = async () => {
    const tag = selected;
    let translated;
    try {
      translated = await texts;
    } catch {
      translated = undefined; // The page stays in the language that it has.
    }
    if (tag !== selected) return;
    if (translated) {
      document.documentElement.lang = tag;
      document.documentElement.dir = tag === "ar" ? "rtl" : "ltr";
      eachText((element, property, key) => { element[property] = translated[key] ?? english[key]; });
    } else {
      selected = document.documentElement.lang;
    }
    list.value = selected;
    picker.querySelector("span").textContent = LANGUAGES[selected];
    document.documentElement.classList.remove("translating");
  };
  list.addEventListener("change", () => {
    selected = list.value;
    texts = readTexts(selected);
    try { localStorage.setItem(CHOICE, selected); } catch {}
    show();
  });
  show();
});
