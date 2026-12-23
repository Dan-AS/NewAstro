#!/usr/bin/env python3
"""Generate crates/jyotish/src/yogas/table.rs from the yoga tables: the Main
Yogas set (scripts/yogas/MainYogas.md), Saravali and Garga Hora
(scripts/yogas/Saravali and Garga/*.md).

Each "Definition" is read into the rule language of
crates/jyotish/src/yogas/rule.rs. A rule written by hand in
scripts/yoga_rules.txt takes the place of the definition's reading (or skips
the yoga); definitions read neither way (general principles, timing...) are
skipped and listed at the end of the generated file.

The rules this script writes use a part of the language: alternatives
separated by " | "; each alternative is clauses joined by " & "; a clause is
atoms separated by " / " (any of them):
  in P,Q H,H   every planet in one of the houses (1 = lagna)
  same P,Q     the planets in one sign
  sign P S,S   the planet in one of the signs (0 = Aries)
  from P N Q   P in the Nth house from Q
  asp P Q      P's sign aspected by Q (graha drishti)
  asph Q H     house H aspected by Q
  xchg P Q     P and Q in each other's signs
  hsign H S    sign S is house H
  own P        P in its own sign
  exalt P      P exalted
  nav P S,S    the planet's navamsa in one of the signs (in D-1 its navamsa,
               in D-9 its sign; never in other charts)
Malefics (mal) and benefics (ben), natural ones as the JH yogas read them:
  cin K H,H n      at least n of them together in one of the houses
  cfrom K N Q      one in the Nth house from Q
  casp K P         P aspected by one
  cfromasp K N Q K2  one in the Nth from Q, aspected by one of K2
  csame K n        at least n of them in one sign
  cwith K P        one (other than P) in P's sign
  cexalt K H,H     one exalted in one of the houses
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "scripts/yogas/Saravali and Garga"
MAIN = ROOT / "scripts/yogas/MainYogas.md"
HAND = ROOT / "scripts/yoga_rules.txt"
OUT = ROOT / "crates/jyotish/src/yogas/table.rs"

PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
ABBR = {"Sun": "Su", "Moon": "Mo", "Mars": "Ma", "Mercury": "Me", "Jupiter": "Ju", "Venus": "Ve",
        "Saturn": "Sa", "Rahu": "Ra", "Ketu": "Ke"}
SEVEN = PLANETS[:7]
SIGNS = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius",
         "Capricorn", "Aquarius", "Pisces"]
GROUPS = {"an angle": [1, 4, 7, 10], "any angle": [1, 4, 7, 10], "angles": [1, 4, 7, 10],
          "an angle or trine": [1, 4, 5, 7, 9, 10], "a trine": [1, 5, 9], "trines": [1, 5, 9]}

P = "(?:" + "|".join(PLANETS) + ")"
S = "(?:" + "|".join(SIGNS) + ")"
ORD = r"(?:\d+(?:st|nd|rd|th)|ascendant)"


def rows(path, source):
    """(source, chapter, title, number, name, definition, results): the
    chapter of the books ("## Chapter 21: Nabhasa yogas"), the Main Yogas'
    sections counted from 1."""
    chapter, title = 0, ""
    out = []
    for line in open(path, encoding="utf-8"):
        if line.startswith("## "):
            m = re.match(r"## Chapter (\d+):\s*(.*)", line)
            if m:
                chapter, title = int(m.group(1)), m.group(2).strip()
            else:
                chapter, title = chapter + 1, line[3:].strip()
        if line.startswith("| ") and not line.startswith("| #") and not line.startswith("| ---"):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 4:
                out.append((source, chapter, title, cells[0], cells[1], cells[2], cells[3]))
    return out


def hand_rules():
    """scripts/yoga_rules.txt: "Source chapter #number: rule" (or "skip"),
    with continuation lines indented."""
    out = {}
    key = None
    for line in HAND.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if line[0].isspace():
            out[key] += " " + line.strip()
            continue
        m = re.match(r"(Main|Saravali|Garga) (\d+) (#\S+):\s*(.*)", line)
        if not m:
            sys.exit(f"yoga_rules.txt: cannot read {line!r}")
        key = f"{m.group(1)} {m.group(2)} {m.group(3)}"
        if key in out:
            sys.exit(f"yoga_rules.txt: {key} twice")
        out[key] = m.group(4).strip()
    return out


def house(word):
    return 1 if word == "ascendant" else int(re.match(r"\d+", word).group())


class Tokens:
    """Planet, house and sign lists replaced by G0/H0/S0 tokens."""

    def __init__(self):
        self.g, self.h, self.s = [], [], []

    def planets(self, m):
        text = m.group(0)
        names = re.findall(P, text)
        self.g.append((names, " or " in text))
        return f"G{len(self.g) - 1}"

    def houses(self, m):
        text = m.group(0)
        for k, v in GROUPS.items():
            if text == k:
                self.h.append((v, True))
                return f"H{len(self.h) - 1}"
        hs = [house(w) for w in re.findall(ORD, text)]
        self.h.append((hs, " or " in text or len(hs) == 1))
        return f"H{len(self.h) - 1}"

    def signs(self, m):
        names = re.findall(S, m.group(0))
        self.s.append(([SIGNS.index(n) for n in names], True))
        return f"S{len(self.s) - 1}"


def normalize(d):
    # Mercury and Venus never aspect the Sun (nor each other): Saravali's
    # "aspect" of theirs is the conjunction.
    d = d.replace("aspected by (with)", "with")
    d = re.sub(r"\s*\([^)]*\)", "", d)
    d = d.replace("’", "'")
    # Houses are counted from the ascendant unless said otherwise.
    d = d.replace(" from the ascendant", "")
    # "Rahu rising in Aries" → "Rahu in the ascendant in Aries".
    d = re.sub(r"^(" + P + r") rising in ", r"\1 in the ascendant in ", d)
    d = re.sub(r"\bthe (" + P + r")\b", r"\1", d)
    # "Sun–Moon–Mars" → "Sun, Moon and Mars".
    def dashes(m):
        names = m.group(0).split("–")
        return ", ".join(names[:-1]) + " and " + names[-1]
    d = re.sub(P + "(?:–" + P + ")+", dashes, d)
    d = re.sub(r"\bin (\d+(?:st|nd|rd|th))\b", r"in the \1", d)
    d = re.sub(r"^all except", "All except", d)
    d = d.replace(", aspected by", " aspected by")
    # Natural malefics and benefics as MAL and BEN.
    d = re.sub(r"\b(?:[Aa] )?([Mm]alefic|[Bb]enefic)s?\b", lambda m: m.group(1)[:3].upper(), d)
    return d.strip().rstrip(".")


def tokenize(d, t):
    d = re.sub(P + r"(?:, " + P + r")*(?:,? (?:and|or) " + P + r")?", t.planets, d)
    angle = "|".join(sorted(map(re.escape, GROUPS), key=len, reverse=True))
    d = re.sub(r"(?:" + angle + r")|the " + ORD + r"(?:, (?:the )?" + ORD + r")*(?:,? (?:and|or) (?:the )?" + ORD + r")?",
               t.houses, d)
    d = re.sub(S + r"(?:, " + S + r")*(?:,? (?:and|or) " + S + r")?", t.signs, d)
    return d


def ab(names):
    return ",".join(ABBR[n] for n in names)


def clause(c, t):
    """One clause → list of alternative atoms (strings), or None."""
    g = lambda k: t.g[int(k)]
    hs = lambda k: ",".join(map(str, t.h[int(k)][0]))
    ss = lambda k: ",".join(map(str, t.s[int(k)][0]))

    def each(k, f):
        names, alt = g(k)
        if alt:
            return [f([n]) for n in names]
        return [f(names)]

    def all_of(k):
        names, alt = g(k)
        return None if alt else names

    num = {"Two": 2, "Three": 3}
    if m := re.fullmatch(r"(?:(Two|Three) )?(MAL|BEN)(?: planets)? (?:conjunct )?in (?:H(\d+)|one house)", c):
        k, n = m.group(2).lower(), num.get(m.group(1), 1)
        if m.group(3) is None:
            return [f"csame {k} {max(n, 2)}"]
        houses, alt = t.h[int(m.group(3))]
        if alt:
            return [f"cin {k} {hs(m.group(3))} {n}"]
        return [" & ".join(f"cin {k} {h} {n}" for h in houses)]
    if m := re.fullmatch(r"(MAL|BEN) in H(\d+) from G(\d+)(?: aspected by (MAL|BEN))?", c):
        base = all_of(m.group(3))
        houses = t.h[int(m.group(2))][0]
        if not base or len(base) != 1 or len(houses) != 1:
            return None
        k = m.group(1).lower()
        if m.group(4):
            return [f"cfromasp {k} {houses[0]} {ABBR[base[0]]} {m.group(4).lower()}"]
        return [f"cfrom {k} {houses[0]} {ABBR[base[0]]}"]
    if m := re.fullmatch(r"G(\d+) in H(\d+) aspected by (?:G(\d+) or other )?(MAL|BEN)", c):
        target = all_of(m.group(1))
        if not target or len(target) != 1:
            return None
        p = ABBR[target[0]]
        atoms = [f"casp {m.group(4).lower()} {p}"]
        if m.group(3) is not None:
            other = all_of(m.group(3))
            if not other or len(other) != 1:
                return None
            atoms.insert(0, f"asp {p} {ABBR[other[0]]}")
        # In the house, and aspected by the named planet or one of the class.
        return [f"in {p} {hs(m.group(2))} & " + " / ".join(atoms)]
    if m := re.fullmatch(r"G(\d+) with (MAL|BEN)", c):
        target = all_of(m.group(1))
        if not target or len(target) != 1:
            return None
        return [f"cwith {m.group(2).lower()} {ABBR[target[0]]}"]
    if m := re.fullmatch(r"(MAL|BEN) exalted in H(\d+)", c):
        return [f"cexalt {m.group(1).lower()} {hs(m.group(2))}"]
    if m := re.fullmatch(r"G(\d+) (?:together|conjunct) in (?:H(\d+)|one house)", c):
        names = all_of(m.group(1))
        if not names:
            return None
        atoms = [f"same {ab(names)}"] if len(names) > 1 else []
        if m.group(2) is not None:
            atoms.append(f"in {ab(names)} {hs(m.group(2))}")
        return [" & ".join(atoms)]
    if m := re.fullmatch(r"G(\d+) in H(\d+)", c):
        names, alt = g(m.group(1))
        houses = t.h[int(m.group(2))][0]
        # "in the 12th and 6th": which planet where is not said.
        if len(houses) > 1 and not t.h[int(m.group(2))][1]:
            return None
        if alt or len(names) == 1:
            return [f"in {ABBR[n]} {hs(m.group(2))}" for n in names]
        # Several planets each in one of several houses ("in trines"); only
        # "together" or "conjunct" puts them in one.
        return [f"in {ab(names)} {hs(m.group(2))}"]
    if m := re.fullmatch(r"G(\d+) (?:conjunct|with) G(\d+)(?: in (?:H(\d+)|S(\d+)))?", c):
        a, b = all_of(m.group(1)), all_of(m.group(2))
        if not a or not b:
            return None
        names = a + b
        atoms = [f"same {ab(names)}"]
        if m.group(3) is not None:
            atoms.append(f"in {ab(names)} {hs(m.group(3))}")
        if m.group(4) is not None:
            atoms.append(f"sign {ab(a)} {ss(m.group(4))}")
        return [" & ".join(atoms)]
    if m := re.fullmatch(r"G(\d+)(?: together| conjunct)?(?: in one house)?", c):
        names = all_of(m.group(1))
        if not names or len(names) < 2:
            return None
        return [f"same {ab(names)}"]
    if m := re.fullmatch(r"All except (?:the )?G(\d+) in (?:H(\d+)|one house)", c):
        names = all_of(m.group(1))
        if not names:
            return None
        others = [p for p in SEVEN if p not in names]
        if m.group(2) is None:
            return [f"same {ab(others)}"]
        return [f"in {ab(others)} {hs(m.group(2))}"]
    if m := re.fullmatch(r"All seven planets(?: together)? in H(\d+)", c):
        return [f"in {ab(SEVEN)} {hs(m.group(1))}"]
    if m := re.fullmatch(r"G(\d+) in H(\d+) from G(\d+)", c):
        houses = t.h[int(m.group(2))][0]
        base = all_of(m.group(3))
        if not base or len(base) != 1:
            return None
        names, alt = g(m.group(1))
        if alt:
            return [f"from {ABBR[n]} {h} {ABBR[base[0]]}" for n in names for h in houses]
        if len(houses) == 1:
            return [" & ".join(f"from {ABBR[n]} {houses[0]} {ABBR[base[0]]}" for n in names)]
        return None
    if m := re.fullmatch(r"G(\d+) in H(\d+) aspected by G(\d+)", c):
        target = all_of(m.group(1))
        if not target or len(target) != 1:
            return None
        names, alt = g(m.group(3))
        place = f"in {ABBR[target[0]]} {hs(m.group(2))}"
        if alt:
            return [f"{place} & asp {ABBR[target[0]]} {ABBR[n]}" for n in names]
        return [place + "".join(f" & asp {ABBR[target[0]]} {ABBR[n]}" for n in names)]
    if m := re.fullmatch(r"G(\d+) aspects H(\d+)", c):
        names = all_of(m.group(1))
        houses = t.h[int(m.group(2))][0]
        if not names or len(houses) != 1:
            return None
        return [" & ".join(f"asph {ABBR[n]} {houses[0]}" for n in names)]
    if m := re.fullmatch(r"G(\d+) in each other's signs", c):
        names = all_of(m.group(1))
        if not names or len(names) != 2:
            return None
        return [f"xchg {ABBR[names[0]]} {ABBR[names[1]]}"]
    if m := re.fullmatch(r"G(\d+) (?:in S(\d+)(?: (?:in|as) H(\d+))?|in H(\d+) in S(\d+))(?: with G(\d+))?", c):
        names = all_of(m.group(1))
        if not names:
            return None
        sgn, hse = m.group(2) or m.group(5), m.group(3) or m.group(4)
        atoms = [f"sign {ABBR[n]} {ss(sgn)}" for n in names]
        if len(names) > 1:
            atoms.append(f"same {ab(names)}")
        if hse is not None:
            atoms.append(f"in {ab(names)} {hs(hse)}")
        if m.group(6) is not None:
            other = all_of(m.group(6))
            if not other:
                return None
            atoms.append(f"same {ab(names + other)}")
        return [" & ".join(atoms)]
    if m := re.fullmatch(r"G(\d+) in (?:its |their )?own sign(?: in H(\d+))?(?: with G(\d+))?", c):
        names = all_of(m.group(1))
        if not names:
            return None
        atoms = [f"own {ABBR[n]}" for n in names]
        if m.group(2) is not None:
            atoms.append(f"in {ab(names)} {hs(m.group(2))}")
        if m.group(3) is not None:
            other = all_of(m.group(3))
            if not other:
                return None
            atoms.append(f"same {ab(names + other)}")
        return [" & ".join(atoms)]
    if m := re.fullmatch(r"(?:exalted G(\d+)|G(\d+) exalted)(?: in H(\d+))?", c):
        names = all_of(m.group(1) or m.group(2))
        if not names:
            return None
        atoms = [f"exalt {ABBR[n]}" for n in names]
        if m.group(3) is not None:
            atoms.append(f"in {ab(names)} {hs(m.group(3))}")
        return [" & ".join(atoms)]
    if m := re.fullmatch(r"G(\d+) in S(\d+)( navamsha)? aspected by G(\d+)", c):
        target, by = all_of(m.group(1)), all_of(m.group(4))
        if not target or len(target) != 1 or not by or len(by) != 1:
            return None
        kind = "nav" if m.group(3) else "sign"
        return [f"{kind} {ABBR[target[0]]} {ss(m.group(2))} & asp {ABBR[target[0]]} {ABBR[by[0]]}"]
    if m := re.fullmatch(r"S(\d+) (?:in H(\d+)|rising)", c):
        signs = t.s[int(m.group(1))][0]
        if len(signs) != 1:
            return None
        h = t.h[int(m.group(2))][0] if m.group(2) else [1]
        if len(h) != 1:
            return None
        return [f"hsign {h[0]} {signs[0]}"]
    return None


def parse(definition):
    d = normalize(definition)
    if re.search(r"\b(strong|weak|lord|aspecting|without|unaspected|between|"
                 r"debilitated|combust|eclipsed|enemy|friend|full|rays|retrograde|navamsa|"
                 r"birth|night|day|rising sign|printed|repeat|rule|chart|any yoga|general|nature|"
                 r"only|all other|occupied|planets other)\b", d, re.I):
        return None
    alternatives = re.split(r"; or |, or ", d)
    rules = []
    for alt in alternatives:
        t = Tokens()
        x = tokenize(alt, t)
        if re.search(r"\b(" + "|".join(PLANETS + SIGNS) + r")\b", x):
            return None
        parts = [p.strip() for p in x.split(", ") if p.strip()]
        conj = []
        for p in parts:
            p = re.sub(r"^and ", "", p)
            atoms = clause(p, t)
            # " / " binds tighter than " & ": alternatives of several
            # conditions cannot be written inside one clause.
            if atoms is None or len(atoms) > 1 and any(" & " in a for a in atoms):
                return None
            conj.append(atoms)
        # Distribute: clauses with several atoms become " / " inside one clause.
        rules.append(" & ".join(" / ".join(a) if len(a) > 1 else a[0] for a in conj))
    return " | ".join(rules)


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def main():
    saravali = rows(SRC / "Saravali_Yogas.md", "Saravali") + rows(SRC / "Saravali Ch. 11–12, 22–29 Yogas.md", "Saravali")
    # In the book's order (the files hold different chapters).
    saravali.sort(key=lambda e: e[1])
    entries = rows(MAIN, "Main") + saravali + rows(SRC / "Garga Hora Yogas.md", "Garga")
    hand = hand_rules()
    used = set()
    kept, skipped = [], []
    bare = re.compile(P + r"(?:, " + P + r")*(?:,? and " + P + r")?")
    for src, ch, title, num, name, definition, results in entries:
        key = f"{src} {ch} #{num}"
        if key in hand:
            used.add(key)
            rule = None if hand[key] == "skip" else hand[key]
        # A bare planet list ("Sun, Mars and Mercury", Saravali ch. 33) has
        # its placement in the name ("… in 10th from Moon").
        else:
            rule = parse(name) if bare.fullmatch(definition) else parse(definition)
        if rule is None:
            skipped.append((src, ch, num, name, definition))
        else:
            kept.append([src, ch, title, num, name, definition, results, rule])
    for key in hand.keys() - used:
        sys.exit(f"yoga_rules.txt: no yoga {key}")
    # "yoga #105" (the same chapter) or "yoga Garga 1 #74" → "ref <index>".
    index = {f"{e[0]} {e[1]} #{e[3]}": i for i, e in enumerate(kept)}
    for e in kept:
        def ref(m):
            key = m.group(1) or f"{e[0]} {e[1]} "
            key += m.group(2)
            if key not in index:
                sys.exit(f"{e[0]} {e[1]} #{e[3]}: no rule for {key}")
            return f"ref {index[key]}"
        e[7] = re.sub(r"yoga ((?:Main|Saravali|Garga) \d+ )?(#\S+)", ref, e[7])
    lines = [
        "//! Generated by `scripts/gen_yogas.py` from the yoga tables",
        "//! (`scripts/yogas/`) and `scripts/yoga_rules.txt`: do not edit.",
        "//!",
        f"//! {len(kept)} yogas read into rules; {len(skipped)} skipped (listed at the end).",
        "",
        "use super::YogaSource::{self, Garga, Main, Saravali};",
        "",
        "/// (source, chapter or section, its title, number in its table, name,",
        "/// definition, results, rule in the language of `rule.rs`).",
        "pub type Entry = (YogaSource, u32, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str);",
        "",
        f"pub static TABLE: [Entry; {len(kept)}] = [",
    ]
    for src, ch, title, num, name, definition, results, rule in kept:
        lines.append(f"    ({src}, {ch}, {rust_str(title)}, {rust_str(num)}, {rust_str(name)}, {rust_str(definition)}, "
                     f"{rust_str(results)}, {rust_str(rule)}),")
    lines.append("];")
    lines.append("")
    lines.append("// Skipped (not read exactly as a rule):")
    for src, ch, num, name, definition in skipped:
        lines.append(f"// {src} ch {ch} #{num} {name}: {definition}")
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(kept)} kept, {len(skipped)} skipped → {OUT.relative_to(ROOT)}")
    if "-v" in sys.argv:
        for s in skipped:
            print(" ", s)


if __name__ == "__main__":
    main()
