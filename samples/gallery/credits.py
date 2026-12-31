#!/usr/bin/env python3
"""Build the credits screen of the gallery from the credits.toml of each game.

Run it without arguments after changing a credits.toml. --check only reports
whether the screen is up to date. The format is described in README.md.
"""
from html import escape
from pathlib import Path
import sys
import tomllib

ROOT = Path(__file__).resolve().parent
SCREEN = Path("game/menu/ui/credits.html")
CC = "https://creativecommons.org/"
# Name, address, and whether the licence asks for credit. Review a licence before adding it.
LICENSES = {
    "CC0-1.0": ("CC0 1.0", CC + "publicdomain/zero/1.0/", False),
    "CC-BY-3.0": ("Creative Commons: By Attribution 3.0", CC + "licenses/by/3.0/", True),
    "CC-BY-4.0": ("Creative Commons: By Attribution 4.0", CC + "licenses/by/4.0/", True),
}
REQUIRED = {"kind", "author", "source", "url", "license", "works"}
OPTIONAL = {"changes"}

STYLE = """<style>
main{background:radial-gradient(ellipse at top,#34406e,#141830 72%);color:#f6f3ff;font:500 15px/1.4 system-ui,sans-serif}
.page{display:flex;flex-direction:column;align-items:center;gap:18px;padding:18px 4% 30px}
.bar{display:flex;flex:none;align-items:center;justify-content:space-between;width:100%}
h1{margin:0;font:800 24px/1 system-ui}
.brand{display:flex;align-items:center;gap:12px;min-width:0}
.logo{flex:none;width:48px;height:48px}
.studio{margin-top:5px;font:600 13px/1.2 system-ui;color:#ffd27a}
.about{display:flex;align-items:center;gap:18px;margin:0 0 18px;padding:14px 18px;border:1px solid #6f7bb0;border-radius:10px;background:#2b3560}
.about .cat{flex:none;width:66px;height:110px}
.about p{margin:4px 0 0}
.about .games{flex:none;width:121px;height:90px;margin-inline-start:auto}
.back{padding:6px 14px;border:1px solid #6f7bb0;border-radius:8px;background:#232a4c;color:#f6f3ff;font:600 13px system-ui;cursor:pointer}
.credits{min-height:0;width:100%;max-width:760px;overflow-y:auto;pointer-events:auto}
.credits>p{margin:0 0 14px;color:#d5daf2}
.entries{direction:ltr;text-align:left}
.entry{margin:0 0 12px;padding:14px 18px;border-radius:10px;background:#232a4c}
.entry p{margin:4px 0 0}
h2{margin:0;font:700 17px/1.3 system-ui}
.kind{color:#ffe08a;font:600 12px/1.3 system-ui}
.link{color:#a4c8ff;font-size:13px}
.used{color:#b7bfe6;font-size:13px}
button:focus-visible{outline:3px solid #fff2c9;outline-offset:3px}
@media(max-height:520px){.page{gap:10px;padding:10px 4%}}
@media(max-aspect-ratio:1/1){.about{gap:12px;padding:14px}.about .games{width:78px;height:58px}}
</style>
"""


# Folders that are not a game, as the "Used in" line names them.
SHARED = {"menu": "the menu", "shared": "several games"}


def fail(path, message):
    raise SystemExit(f"{path.relative_to(ROOT).as_posix()}: {message}")


def add(items, value):
    if value not in items:
        items.append(value)


def read(path):
    """Yield the checked [[credit]] tables of one game."""
    try:
        data = tomllib.loads(path.read_text(encoding="utf8"))
    except tomllib.TOMLDecodeError as error:
        fail(path, error)
    credits = data.pop("credit", None)
    if data or not isinstance(credits, list) or not credits:
        fail(path, "expected only [[credit]] tables")
    for credit in credits:
        if missing := REQUIRED - credit.keys():
            fail(path, f"a credit lacks {', '.join(sorted(missing))}")
        if unknown := credit.keys() - REQUIRED - OPTIONAL:
            fail(path, f"unknown key {', '.join(sorted(unknown))}")
        works = [{"title": work} if isinstance(work, str) else work
                 for work in (credit["works"] if isinstance(credit["works"], list) else [])]
        if not works or not all(isinstance(work, dict) and work.get("title")
                                and work.keys() <= {"title", "url"} for work in works):
            fail(path, 'works needs a list of titles or {title = "", url = ""} tables')
        texts = [value for key, value in credit.items() if key != "works"]
        texts += [value for work in works for value in work.values()]
        if not all(isinstance(text, str) and text.strip() for text in texts):
            fail(path, "every value must be a text that is not empty")
        if credit["license"] not in LICENSES:
            fail(path, f"license {credit['license']} is not one of {', '.join(LICENSES)}")
        if LICENSES[credit["license"]][2] and "changes" not in credit:
            fail(path, f'{credit["license"]} needs changes, for example "Cut to a loop" or "None"')
        yield {**credit, "works": works}


def collect():
    """Join the credits of all games that share a source and a licence."""
    entries = {}
    for path in sorted(ROOT.glob("game/*/credits.toml")):
        game = SHARED.get(path.parent.name)
        if not game:
            readme = path.parent / "README.md"
            if not readme.is_file():
                fail(path, "the game needs a README.md, whose heading is its title")
            game = readme.read_text(encoding="utf8").splitlines()[0].lstrip("# ").strip()
        for credit in read(path):
            entry = entries.setdefault((credit["source"], credit["license"]), {
                "url": credit["url"], "kinds": [], "authors": {}, "changes": {}, "games": []})
            if entry["url"] != credit["url"]:
                fail(path, f'{credit["source"]} has the url {entry["url"]} in another credit')
            add(entry["kinds"], credit["kind"])
            add(entry["games"], game)
            works = entry["authors"].setdefault(credit["author"], [])
            for work in credit["works"]:
                add(works, work)
            if (changes := credit.get("changes", "None")) != "None":
                add(entry["changes"].setdefault(changes, []), game)
    # Sources that ask for credit come first.
    return sorted(entries.items(), key=lambda item: (not LICENSES[item[0][1]][2], item[0][0].lower()))


def entry_html(source, license_id, entry):
    name, address, credit_required = LICENSES[license_id]
    authors = entry["authors"]
    alone = len(authors) == 1
    lines = []

    def line(text, style=""):
        lines.append(f'<p class="{style}">{escape(text)}</p>' if style else f"<p>{escape(text)}</p>")

    if credit_required:
        title = f"{next(iter(authors))} ({source})" if alone else source
        for author, works in authors.items():
            linked = [work for work in works if "url" in work]
            plain = ", ".join(f'"{work["title"]}"' for work in works if "url" not in work)
            suffix = "" if alone else f" by {author}"
            if plain:
                line(plain + suffix)
            for work in linked:
                line(f'"{work["title"]}"{suffix}')
                line(work["url"], "link")
    else:
        title = source
        # CC0 asks for nothing, so the authors are enough. The game's files list each work.
        if names := [author for author in authors if author != source]:
            line("By " + ", ".join(names))
    line(entry["url"], "link")
    line(f"Licensed under {name}")
    line(address, "link")
    if entry["changes"]:
        # Name the games only when the change does not cover the whole entry.
        line("Changes: " + "; ".join(
            changes if games == entry["games"] else f"{changes} ({', '.join(games)})"
            for changes, games in entry["changes"].items()))
    line("Used in " + ", ".join(entry["games"]), "used")
    kinds = escape(", ".join(entry["kinds"]))
    return (f'<div class="entry"><div class="kind">{kinds}</div><h2>{escape(title)}</h2>\n'
            + "\n".join(lines) + "\n</div>\n")


def screen():
    entries = "".join(entry_html(*key, entry) for key, entry in collect())
    return (STYLE + '<div class="page" data-safe-area>\n'
            '<div class="bar"><div class="brand"><div class="logo" data-image="brand-logo"></div>'
            '<div><h1 data-l10n="credits">Credits</h1>'
            '<div class="studio">Busta Games</div></div></div>'
            '<button class="back" data-action="Escape" data-l10n="back">Back</button></div>\n'
            '<div class="credits">\n'
            '<div class="about"><div class="cat" data-image="brand-cat"></div>'
            '<div><h2 data-l10n="made_with">Made with Rgine</h2>'
            '<p data-l10n="about">Rgine and its sample games are made by Busta Games.</p>'
            '<p class="link">busta.games/rgine</p></div>'
            '<div class="games" data-image="brand-studio"></div></div>\n'
            '<p data-l10n="credits_intro">These games use work by other people. Thank you!</p>\n'
            f'<div class="entries" data-selectable>\n{entries}</div>\n</div>\n</div>\n')


def main():
    if sys.argv[1:] not in ([], ["--check"]):
        raise SystemExit("usage: credits.py [--check]")
    path, content = ROOT / SCREEN, screen()
    if not sys.argv[1:]:
        path.write_text(content, encoding="utf8", newline="\n")
    elif not path.is_file() or path.read_text(encoding="utf8") != content:
        raise SystemExit(f"{SCREEN.as_posix()} is out of date. Run python3 samples/gallery/credits.py")


if __name__ == "__main__":
    main()
