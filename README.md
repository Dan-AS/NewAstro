# NewAstro

A Vedic astrology app for desktop (Linux, Mac and Windows) and Android (phones and tablets). Written in Rust. Powered by the
[Swiss Ephemeris](https://www.astro.com/swisseph/) and checked against [Jagannatha Hora](https://vedicastrologer.org/jh/index.htm) for accuracy.

## Features

Everything you'd expect in an astrology program:

- Multiple Ayanamshas
	+ Support for mixed tropical/sidereal calculations
- Multiple dashas (currently, up to 28 of them)
	+ Your essentials: Vimshottari, Yogini, Ashtottari
	+ Jaimini ones: Chara (K.N. Rao version), Narayana, Mandooka, Padanadhamsha and others.
	+ Conditional dashas: Shodashtottari, Dwadashtottari, Panchottari, Satabdika, Chaturasiti Sama, Dwisapati Sama, Shastyhayani, Shattrimsa Sama
	+ and many other ones
- All the 16 divisional charts, plus a few variants like Jagannatha Drekkana and others.
- Shadbala
- Ashtakavarga
- PDF reports
- Yogas
- Transit search feature
	+ very fast, a 70 year search takes less than a few seconds.

Compatibility with Jagannatha Hora and Parashara's Light charts (jhd files and xml files) out of the box:

- Support for the chart format of both programs.
- Create, open, edit and save charts on NewAstro. Use them normally in these other programs.
- No need to convert charts or redo your entire database.

Universal and smart experience

- Every calculation available on desktop is available on a phone or tablet.
- On desktop, every feature you might need is a keyboard shortcut away.
- On phone, the layout adapts to the space limitations, while still allowing you to do everything you need.
- On a tablet, an actual tablet app, not a phone app stretched to a big screen.
- **Take the data, it's yours**. Almost every field can be copied and pasted somewhere else, as an image or text.
- Right click any point on a chart for more information, options and helpful visuals.
- Dark Mode to save your eyes.

Intelligent clipboard

- Go to [AstroDataBank](https://www.astro.com/astro-databank/Main_Page), copy the birth data of any chart, paste on the app (ctrl+shift+n) and the chart will be plotted automatically.
	+ No need for manual data entry.
	+ No more needless alt+tab sessions between a program and your browser.
- Found a transit (F9 or under the Time menu) and want a chart for it?
	+ Copy, paste (ctrl+shift+n) and the program will plot automatically, based on the current chart's location.
- Other finickier formats (like those found in books) can also work. Worst case scenario, you have to manually review the data before plotting, instead of getting an auto-plot.

Chart Browser and powerful filters

- Search and filter your database through criteria. Sign, House, Nakshatra, Divisional Chart, Aspects, Western Aspects, etc.
- Do you want a chart with the AK in the 10th of the D10? Search for it.
- Search is almost instant, on a phone, with 13k charts. So imagine on a computer.

Western module

- Not really the focus here, but a Western Astrology module is available as well.
- You can get a western chart, aspects, readings, asteroids and other basic features.
- Solar Returns and Secondary Progressions are also available.
- If you want to use NewAstro as a Western program, you can easily go on "Edit Pages..." on the top bar and set the Western page as the default.
	+ Also checking "Tropical Signs" on settings.

## Screenshots

![Desktop](assets/screenshots/01.webp)

![Phone](assets/screenshots/02.webp)

## Why?

I just wanted to open my charts on Linux. That's it. Shouldn't be that hard. But it was.

I dealt with years of stonewalling, patchwork solutions and condescending support teams.

So now I'm going for all of it! You can get the same experience (at times, slightly better) you'd get from those companies, but free and open source. Everything offline. No activation. No subscription. No annoyances.

## Other Comments

- Not an issue, just an observation. The Windows build is the least tested of all.
	+ Most of my testers were either Linux or Mac users.
	+ Windows was tested on a Windows 11 VM, stress-tested, and it works. It should work normally.
	+ But unlike the above two builds, it didn't get hours and hours of real usage, so some edges could be rough. Just a heads up, although I believe most things should work fine.
- **This is not a decompilation**. This app was built from scratch, based on books and data tests. The only thing decompiled was my patience.
- Android tablets were a happy surprise, they work really well and are very enjoyable for this.
- I tested the atlas with small cities and old dates (a dangerous combo for any atlas) and things seem to work. Can I guarantee that it will always work? No, but neither can anyone else. **Trust, but verify**.
- By default, the program comes with a "Match Jagannatha Hora" setting enabled.
	+ This matches older Swiss Ephemeris versions, from circa 2016, that will match Jhora and other software made around the time.
	+ The main reason for this was so that I could verify and match calculations while testing and implementing.
	+ I personally disable this setting, so that I can get the latest and greatest Swiss Ephemeris advancements. But if you want to "see the same number I'm used to seeing", keep it enabled.
	+ **tldr: if you want the latest and most accurate calculations, disable this setting**.
- Two Shadbala methods are provided, the default one is a classic method. The second one is more modern, considering more astronomical features, harder to follow by hand.
	+ "Which should I use?" That's up to you.
	+ They don't always disagree, but discrepancies are possible.
- Translations are welcome, with instructions provided in the `lang/` directory.
	+ Translations can be partial, focusing just on the interface.
	+ Or they can be full, translating readings, descriptions and other elements of the program. Making for a much lengthier process. 

## Building and Install

Requires a Rust toolchain (https://rustup.rs) and a C compiler.

```sh
cargo run --release -p newastro                 # opens the program
cargo run --release -p newastro -- a.jhd b.jhd  # open files, one tab each
cargo test --workspace                          # includes the JH regression test
```

On Linux, `packaging/linux/install.sh` adds NewAstro to the applications menu with its icon.

For Android, Mac and Windows building scripts are provided.

On Android, you will get the usual prompts and warnings for sideloading apps when installing.

On a Mac, you will need Xcode Command Line Tools and rustup to build. You can run `--native-only` to skip building Intel/ARM as needed, which makes building faster. To run on another Mac, you'd have to remove the quarantine with `xattr -dr com.apple.quarantine NewAstro.app` on a terminal.

On Windows, you can get a warning from SmartScreen upon first running. You can remove it either by clicking to "run anyway" or by going into properties and unblocking the program. To make shortcuts, just right click the program on the taskbar.

Ready made packages are also provided for each of the above.

## Layout

| Path | Contents |
|---|---|
| `crates/swisseph-sys` | Vendored Swiss Ephemeris 2.10.04 C sources and FFI |
| `crates/jyotish` | Calculations (no GUI). |
| `crates/places` | City search and historical time zones |
| `crates/app` | `egui`/`eframe` UI: the `newastro` desktop program and the Android library (`newastro_app`) |
| `data/` | Trimmed GeoNames city table (rebuild with `tools/build_places.py`) |
| `ephe/` | Swiss Ephemeris data files |
| `docs/VERIFICATION.md` | Comparison with Jagannatha Hora, known differences |

## License

Copyright (C) 2026 Dan-AS

NewAstro is free software: you can redistribute it and/or modify it under the
terms of the GNU Affero General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version. It is distributed WITHOUT ANY WARRANTY; see [`LICENSE`](LICENSE) for the
full text.

The Swiss Ephemeris is dual-licensed under the AGPL and a commercial license from
Astrodienst. This project is therefore AGPL-3.0-or-later unless a Swiss
Ephemeris professional license is purchased. Bundled fonts: Titillium Web (OFL)
and DejaVu Sans (see `assets/fonts`). City data: [GeoNames](https://www.geonames.org)
(CC BY 4.0), cities with 1000+ inhabitants. Time zones: the IANA tz database via
`chrono-tz`; zone history before about 1970 is less complete for some countries, so
check old births against a reliable source.