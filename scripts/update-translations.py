#!/usr/bin/env python3
"""Collect the program's texts for translators.

    scripts/update-translations.py            write lang/template.pot, report each language
    scripts/update-translations.py --update   also add the missing texts to every lang/*/ui.po
                                              (untranslated) and drop those the program lost
    scripts/update-translations.py --check    write nothing; fail if the template is out of date

The texts are the literals of `tr("…")` and `trf!("…", …)`, the titles given to
`widgets::window`, and every literal of an item under an `// i18n` comment
(tables whose texts are translated where they are shown; "i18n: the second text
of each row" takes only that one). The yogas' texts go to a file of their own:
lang/yogas.pot and lang/*/yogas.po.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LANG = ROOT / "lang"
TOKEN = re.compile(
    r"""//[^\n]*|/\*.*?\*/|r(?P<h>\#*)".*?"(?P=h)|'(?:\\[^']+|[^'\\])'|"(?P<text>(?:[^"\\]|\\.)*)\"""",
    re.S,
)
CALL = re.compile(r"(?:\btr\(|\btrf!\(|\b(?:info_)?window\(\s*(?:&?ctx|ui\.ctx\(\)),)\s*$")
ROW = re.compile(r'"(?:[^"\\]|\\.)*",\s*$')
YOGA = re.compile(r'^    \(\w+, \d+, '+ ", ".join([r'"((?:[^"\\]|\\.)*)"'] * 6) + r"\),$", re.M)
CFG = re.compile(r"\b(?:target_os|feature) = $")
# "Ctrl+N", in the list of keyboard shortcuts.
KEYS = re.compile(r"(?:Ctrl|Shift|Alt)\+|Page Down / |Home / |(?:Esc|F\d+)$")


def text_of(literal):
    """The literal as Rust reads it across `\\` line ends, still escaped."""
    return re.sub(r"\\\n\s*", "", literal)


def item_end(src, start):
    """The end of the item starting at `start`: a function's closing brace, else its `;`."""
    depth, at = 0, start
    function = re.match(r"(?:\s*///[^\n]*\n)*\s*(?:pub(?:\([^)]*\))? )?fn ", src[start:])
    while at < len(src):
        m = TOKEN.match(src, at)
        if m:
            at = m.end()
            continue
        c = src[at]
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
            if depth == 0 and c == "}" and function:
                return at
        elif c == ";" and depth == 0:
            return at
        at += 1
    return at


def texts(path):
    """(text, line) of the file's translatable literals, in order."""
    src = path.read_text(encoding="utf-8")
    # Test modules hold no texts of the program.
    src = re.sub(
        r"\n#\[cfg\(test\)\]\nmod \w+ \{.*?\n\}\n", lambda m: "\n" * m[0].count("\n"), src, flags=re.S
    )
    tables = [
        (m.end(), item_end(src, m.end()), "the second text" in m[0]) for m in re.finditer(r"// i18n\b[^\n]*\n", src)
    ]
    for m in TOKEN.finditer(src):
        if m["text"] is None:
            continue
        # Only what stands before the literal, without comments.
        before = src[max(0, m.start() - 80) : m.start()]
        if not CFG.search(before) and (CALL.search(before) or any(
            a <= m.start() < b and (not second or ROW.search(before)) for a, b, second in tables
        )):
            text = text_of(m["text"])
            if KEYS.match(text) and not CALL.search(before):
                continue
            words = re.search(r"[^\W\d_]", re.sub(r"\{\w*\}", "", text))
            if words or CALL.search(before):
                yield text, src.count("\n", 0, m.start()) + 1


def collect():
    """The texts of `ui.po` and of `yogas.po`: {text: [where]}."""
    found, yogas = {}, {}
    table = "jyotish/src/yogas/table.rs"
    for _, _, name, definition, results, _ in YOGA.findall((ROOT / "crates" / table).read_text(encoding="utf-8")):
        for text in (name, definition, results):
            if text:
                yogas.setdefault(text, []).append(table)
    for crate in ("app", "jyotish"):
        for path in sorted((ROOT / "crates" / crate / "src").rglob("*.rs")):
            for text, line in texts(path):
                found.setdefault(text, []).append(f"{path.relative_to(ROOT / 'crates').as_posix()}")
    return {"ui": found, "yogas": {t: f for t, f in yogas.items() if t not in found}}


def entry(text, files, translation="", notes=""):
    refs = " ".join(dict.fromkeys(files))
    return f'{notes}#: {refs}\nmsgid "{text}"\nmsgstr "{translation}"\n'


HEADER = '''msgid ""
msgstr ""
"Language: \\n"
"MIME-Version: 1.0\\n"
"Content-Type: text/plain; charset=UTF-8\\n"
"Content-Transfer-Encoding: 8bit\\n"
"X-Language-Name: \\n"
'''


def read_po(path):
    """The file's head (up to its first text) and {text: (translation, notes)}: the notes are the
    translator's comments and flags, as "fuzzy"."""
    blocks = re.split(r"\n[ \t]*\n", path.read_text(encoding="utf-8").strip())
    done = {}
    for block in blocks[1:]:
        lines = block.splitlines()
        if all(l.startswith("#") for l in lines):
            continue
        if any(l.startswith(("msgctxt", "msgid_plural")) for l in lines):
            sys.exit(f"{path}: contexts and plurals are not supported:\n{block}")
        m = re.search(r'^msgid ((?:"(?:[^"\\]|\\.)*"\s*)+)^msgstr ((?:"(?:[^"\\]|\\.)*"\s*)+)', block + "\n", re.M)
        if not m:
            sys.exit(f"{path}: cannot read this entry:\n{block}")
        text, translation = ("".join(re.findall(r'"((?:[^"\\]|\\.)*)"', part)) for part in m.groups())
        notes = "".join(l + "\n" for l in lines if l.startswith("#") and not l.startswith(("#:", "#~", "#|")))
        done[text] = (translation, notes)
    return blocks[0], done


def documents(lang):
    """How much of each long text the language has translated."""
    for folder in (ROOT / "crates/app/descriptions", ROOT / "assets/readings"):
        for english in sorted(folder.glob("*.md")):
            entries = headed(english)
            own = headed(lang / english.name) if (lang / english.name).exists() else {}
            done = sum(1 for h, body in own.items() if entries.get(h, body) != body)
            print(f"  {english.name}: {done} of {len(entries)} entries")
            for h in own:
                if h not in entries:
                    print(f"    unknown heading: {h}")


def headed(path):
    """{heading: body} of the entries: the deepest headings that have a text."""
    parts = re.split(r"^(##+ .*)$", path.read_text(encoding="utf-8"), flags=re.M)[1:]
    found = {h.strip(): b.strip(" \n-") for h, b in zip(parts[::2], parts[1::2])}
    # The nakshatras share one "### " heading, inside each entry.
    deepest = "### " if sum(h.startswith("### ") for h in found) > 1 else "## "
    return {h: b for h, b in found.items() if h.startswith(deepest) and b}


def main():
    args = set(sys.argv[1:])
    if args - {"--update", "--check"}:
        sys.exit(__doc__)
    for kind, found in collect().items():
        pot = LANG / ("template.pot" if kind == "ui" else f"{kind}.pot")
        template = "# The texts of NewAstro, for a new translation. See README.md.\n" + HEADER
        template += "".join("\n" + entry(t, f) for t, f in found.items())
        stale = not pot.exists() or pot.read_text(encoding="utf-8") != template
        if "--check" in args:
            if stale:
                sys.exit(f"lang/{pot.name} is out of date: run scripts/update-translations.py")
        elif stale:
            pot.write_text(template, encoding="utf-8")
        print(f"{pot.name}: {len(found)} texts")
        for lang in sorted(p.parent for p in LANG.glob("*/ui.po")):
            report(lang / f"{kind}.po", found, "--update" in args)
    for lang in sorted(p.parent for p in LANG.glob("*/ui.po")):
        print(f"{lang.name}, the long texts:")
        documents(lang)


def report(po, found, update):
    """What the language lacks; with `update`, add it to its file."""
    name = f"{po.parent.name}/{po.name}"
    if not po.exists():
        return print(f"  {name}: not started")
    head, done = read_po(po)
    missing = [t for t in found if not done.get(t, ("", ""))[0] or "fuzzy" in done[t][1]]
    lost = [t for t in done if t not in found]
    print(f"  {name}: {len(found) - len(missing)} translated, {len(missing)} missing, {len(lost)} no longer used")
    if update:
        body = "".join("\n" + entry(t, f, *done.get(t, ("", ""))) for t, f in found.items())
        po.write_text(head + "\n" + body, encoding="utf-8")
    else:
        for text in missing:
            print(f"    missing: {text}")
        for text in lost:
            print(f"    not used: {text}")


main()
