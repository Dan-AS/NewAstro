# Translations

One folder per language, named by its code (`pt-BR`, `es`, `de`). A
translation may be partial: whatever is missing is shown in English.

- `ui.po`: the interface, a gettext file that Poedit, Weblate or a text editor
  can edit.
- `yogas.po`: the names, definitions and results of the yogas, in the same
  format. It has some 7200 short texts, so it is apart from the interface.
- The long texts, each a translated copy of an English file of the same name
  (all optional):
  - from `crates/app/descriptions/`: `signs.md`, `houses.md`,
    `lords_in_houses.md`, `planets_in_signs.md`, `planets_in_houses.md`,
    `nakshatras.md`;
  - from `assets/readings/`: `natal_aspects.md`, `transit_aspects.md`,
    `house_transits.md`.

The names of the dashas and ayanamsas are not translated.

`template.pot` holds every text of the interface and `yogas.pot` those of the
yogas. To start a language, copy the first to `<code>/ui.po` and fill in the
header's `Language` and `X-Language-Name`; for the yogas, copy the second to
`<code>/yogas.po`.

## Rules

- `msgid` is the English text and must not be changed; write in `msgstr`.
- Keep `{named}` parts as they are; they may move within the sentence. A text
  that changes them is ignored. Entries marked `fuzzy` are ignored too.
- Planets, signs and other names with an everyday word are translated (Sun,
  Taurus). Sanskrit terms (Arudha, Varnada, Dasha, Nakshatra, Shadbala) are
  kept, as are abbreviations (Su, Mo, AL).
- Each top-bar menu opens with Alt and the first letter of its name that no
  earlier menu has taken; there is nothing to mark.
- The header needs `X-Language-Name:`, the language's name in the language
  itself, shown in Settings.

## The long texts

- Keep the headings (`## …`, `### …`) in English: the program finds an entry by
  its heading. To show another title, add a line under it:

      ### Sun Conjunct Moon

      **Title:** Sol em conjunção com Lua

  Files whose headings are not shown (planets in signs and houses, lords in
  houses) need none.
- Keep the markers `**Strengths:**` and `**Challenges:**` of the placement and
  lord files, `**Keywords:**` and `**How to read it:**` in English. Every other
  bold label, and the first column of the nakshatra tables (but `Nama`), is
  translated.
- In `signs.md`, call the Strengths and Challenges paragraphs as `ui.po` does:
  that is how they get their colors.
- Leave out the entries you have not translated; they are shown in English.
  Within an entry of the other files, translate all of it.

## Trying a translation

Put the folder in `lang` inside the app's data folder
(`~/.local/share/newastro/lang/<code>/ui.po` on Linux) and choose the language
in Settings. Texts there also replace those of a built-in language. After a
change, switch to another language and back.

## Adding it to the program

Put the folder here and add it, with its documents, to `BUILT_IN` in
`crates/app/src/i18n.rs`.
`cargo test -p newastro` checks the files.

## When the program's texts change

`scripts/update-translations.py` rewrites `template.pot` and `yogas.pot`
and lists what each language lacks, and how much of each long text it has; with
`--update` it also adds the missing texts, empty, to every `ui.po` and
`yogas.po` and drops the ones no longer used. It finds the texts written as
`tr("…")` or `trf!("… {name} …", name = value)`, window titles, and tables under
an `// i18n: translated where shown.` comment (`// i18n: the second text of each
row, translated where shown.` when the first is a Sanskrit name).
