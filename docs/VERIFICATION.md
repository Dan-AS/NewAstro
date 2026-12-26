# Verification against Jagannatha Hora

`crates/jyotish/tests/blair_vs_jh.rs` asserts the Tony Blair values below.

## References

The screenshots and JH exports named here are kept outside the repository.

Tony Blair, 6 May 1953 06:10 BST (UT+1), Edinburgh 55N57 03W12, Lahiri:

- `Blair_D60.png` — JH D-60 longitudes to 0.01". Since 1" in D-60 is
  1/60" in D-1, these pin JH's D-1 longitudes down to ~0.0002".
- `ref_vim_1.png`, `ref_vim_2.png` — Vimshottari mahadasas and the
  Mercury antardasas.
- `ref_nara_1.png`, `ref_nara_2.png` — Narayana (D-1) mahadasas and
  the Sagittarius antardasas.

`AMerkel.jhd` (Angela Merkel, Hamburg 1954) with its JH Vimsopaka
table checks the Vimsopaka scheme on a second chart.

## How NewAstro reproduces JH

JH runs on a Swiss Ephemeris 2.00-era library. NewAstro bundles Swiss Ephemeris
2.10 and emulates the older behaviour:

| Behaviour | Effect if not emulated |
|---|---|
| `swe_set_astro_models("SE2.00")`: Delta T before 1955 from the Astronomical Almanac table | Moon 0.08" off in 1953 → Vimshottari ~10 min off |
| `SE_SIDBIT_NO_PREC_OFFSET`: no precession-model correction of the ayanamsa (added in Swiss Eph 2.05) | All bodies 0.13" off → Vimshottari ~20 min off |
| Lagna = tropical ascendant − *mean* ayanamsa (no nutation) | Lagna off by the nutation in longitude (Blair: 12.5") |
| A residual 0.0072" Lahiri calibration, measured on every body | Vimshottari ~45 s off |
| Dasa year = 365.256364 days (sidereal), for Vimshottari and Narayana | Dates drift by over a day across a lifetime with 365.2422 |
| Sunrise = disc centre without refraction ("Hindu rising") | Bhava/Hora/Ghati lagnas off by up to several degrees |
| Gulika at the start of Saturn's part, Maandi at its middle (the book has it the other way round; selectable in Settings) | Gulika and Maandi swapped |
| Dasa dates shown in birth local time including DST | Times off by the DST hour |
| Delta T from 2000 on as in Swiss Ephemeris 2.02.01: table to 2019 (2016–19 extrapolated), then Stephenson's parabola blended over a century | Future events (planet returns) ~12 s late in 2026, ~15 s in 2028; 2019 births off by up to 0.5 s |

## Results

| Item | Blair (1953) | Notes |
|---|---|---|
| Lagna, Sun … Saturn, Rahu/Ketu, Neptune | ≤ 0.002" | — |
| Uranus, Pluto | ≤ 0.05" (JH's older planetary file) | — |
| D-60 signs of all bodies and special points | all match | — |
| Somanatha drekkana D3-SN (`Sommanatha_Blair.png`): all 13 bodies | sign and degree within 0.1" | — |
| Jagannatha drekkana D3-JN (`JagannathaDrekkana_Blair1.png`): all 13 bodies | sign and degree within 0.1" | — |
| Sree Lagna | 0.001" | — |
| Bhava/Hora/Ghati Lagna, Gulika, Maandi | match to JH's sunrise being ~2 s earlier (Ghati Lagna ~2.5') | — |
| Vighati, Varnada, Pranapada Lagna (`SpecialLagnas_check.txt`: Blair, Merkel, Parton; `VighatiChecks.txt`: Jobs, Trump with the Sun fixed, Loveless, Russia Ancient with it dual; Varnada also TP 2001/2026 and Varshaphala 2026) | Vighati and Pranapada within 1.5" once JH's sunrise is taken out (they move 5° a minute: Blair 10' off as shown); Varnada exact | JH: Vighati = Sun at sunrise + 1 rasi per 15 vighatis, Pranapada = Sun at birth + the same + 240° (Sun fixed) or 120° (dual), no trikona for Vighati; Varnada = BPHS 5.10-13 as Raman/Rath read it, lagna's degree kept. Poddar's (ISJ Book 16) Vighati (1 rasi per vighati), sunrise-Sun Pranapada and longitude Varnada do not match |
| Kaala, Mrityu, Artha Prahara, Yama Ghantaka, Gulika, Maandi (`SpecialLagnas_check.txt`: Blair, Merkel, Parton; `VighatiChecks.txt`: Jobs, Trump, Loveless, Russia Ancient): four day and three night births | within 40" as shown; within 0.01 s of time once JH's sunrise and sunset (up to 2 s off ours) are taken out | the first four at the middle of their part, as in the book |
| Vimshottari (9 MDs + 9 ADs) | within 5 s | — |
| Narayana (24 MDs + 12 ADs) | within 2 s | — |
| Tithi Pravesha 2026 (`BlairTP2026.txt`): TP moment, TP chart, Tithi Ashtottari (9 MDs) and Narayana D-1 (24 MDs) compressed into the year | moment within 1 s, lagna 0.09"; dasas within 2 s | — |
| Tithi Pravesha 2001 (`BlairTP2001.txt`, a 13-month TP year): Tithi Ashtottari, Narayana, Vimshottari, Yogini | dasas within 2 s on JH's TP moment; JH's moment is 0.93 s after the exact tithi return (its search stops 0.47" short), which moves back-dated TP dasas by up to ~1 min | — |
| Birth panchanga (`BirthPanchanga_sample*.txt`, Blair and Trump): year, month, tithi/nakshatra/yoga/karana with lords and % left, weekday, hora lord, sidereal time, ayanamsa | all match (ayanamsa within 0.01"); sunrise/sunset/ghatis differ by JH's 1-2 s sunrise | — |
| Tithi Ashtottari (9 MDs + Mercury MD's 8 ADs, `TithiAshtottari_Blair*.png`); ADs from the next lord, unlike JH's Ashtottari | ~5 s early throughout (0.0005" of Moon-Sun elongation) | — |
| Conditional dasas (Rath ch. 8-15): Shodasottari, Dwadasottari, Panchottari, Satabdika, Chaturasiti, Dwisaptati, Shastihayani (28-star arcs with Abhijit), Shattrimsa (`*Check1/2.png`): MDs and one MD's ADs each; applicability (Shodasottari and Dwisaptati apply) | within 2 s | — |
| Dasha compression into 4 years (`compression_blair_4y.txt`): Vimshottari, Narayana and Yogini mahadasas; JH counts the target years as tropical years (365.24219 days) | within 2 s | — |
| Chart deities (`deities_*.txt`, Blair and Merkel): part, index and name of lagna, 12 planets, 5 special lagnas and 11 upagrahas in all 15 charts with deities (870 values) | all match, but Blair's ghati lagna in D-45 (0.006° from a part boundary); Vighati and Pranapada left out (JH's sunrise moves them across parts) | names JH did not show (some of D-20, D-27, D-60) from BPHS |
| Nakshatra Table (`nadi_nakshatras.txt`, Blair and Merkel, from the Moon and the lagna): all nine taras' lords and nakshatras; special taras where the book and JH agree (JH counts its special taras over 28 nakshatras with Abhijit, Vainasika 22nd and Abhisheka 28th; the book counts 27, Vinasha 23rd and Abhishekha 27th) | match | Book's scheme kept |
| Mandooka dasa, K.N. Rao (`Mandooka_check.txt`, Blair and Merkel): 12 MDs and one MD's ADs, natal and TP 2026 (one cycle of the chart's own years); applies to neither | within 2 s | — |
| Chara dasa, K.N. Rao (`CharaDasha_Blair*.png`): 12 MDs + 2nd-cycle Taurus, Gemini and Taurus MD antardasas | within 2 s | — |
| Chara (K.N. Rao) TP 2026 (`CharaCompressed*.png`): 12 MDs and Pisces MD antardasas, 120-year cycle | within 2 s | — |
| Yogini (24 MDs + Sun MD's 8 ADs, `Yogini_blair_check*.png`) | within 2 s | — |
| Ashtottari (8 MDs + Moon MD's 8 ADs, `Ashtottari_blair*.png`); JH starts ADs from the MD lord (the book from the next lord) | within 2 s | — |
| Narayana of D-3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 60, D3-SN and D3-JN (`Narayana_Blair_Checks_*.png`, `Sommanatha_Blair_narayana_*.png`, `JagannathaDrekkana_Blair*.png`): signs and start years of all 24 MDs; D-9 Vi, D3-SN Ar and D3-JN Sg MD antardasas | all match (ADs within 2 s) | — |
| D-5, D-6, D-8 and D-11 (`D5_D6_D8_D11__check.txt`, Blair, Merkel and Parton): lagna and 12 planets | all signs; degrees within 0.005" in D-1 terms (Uranus, Neptune, Pluto 0.08") | — |
| Arudha padas with both rules (Rahu and Ketu as lords, the 1st/7th exception) off and on (`padas_off/BothOff_*.png`, `BothOn_*.png`, Blair, Merkel and Parton): AL … UL in D-1, D-3, D-9 and D-10 | all 288 match | — |
| Table columns (nakshatra … "In") | all match the mockup, but the functional nature | Functional nature follows `functional_nature_planets.txt` (a table by lagna, mostly BPHS), not JH: for Blair, Venus is neutral and Ketu malefic. Rahu and Ketu take the nature most planets with them have (neutral if all are), else, or if benefics and malefics balance, their sign lord's |
| Sign Change: Mars and Jupiter entering Taurus and Gemini | 3 of 4 to the second, Mars→Gemini 1 s (JH's crossing ~0.8 s later); Jupiter→Gemini given as 05:12:22, ours 05:15:22 (likely typo) | — |
| Planet Return: Blair's Mars, 05/07/2026 03:47:08 and 14/06/2028 02:56:06 | both to the second | — |
| Ashtakavarga: SAV, lagna BAV and 7 planet BAVs (`Ashtakavarga_ref_blair.png`) | all 108 values | — |
| Ashtakavarga of the 2026 TP and Varshaphala charts, D-1 (`TP_Varsha_Check/Blair2026_*.png`) | all 216 values | — |
| Ashtakavarga in North Indian charts, natal, TP and Varshaphala 2026 (`TP_Varsha_Check/northAsh_*.png`) | same houses, values and highlights | — |

## Open items

1. **Sunrise differs by ~1–2 s** from JH (sign varies by location), probably the
   older Swiss Ephemeris rise/set iteration. This only shows up in the fast
   special lagnas (Ghati Lagna moves 1.25° per minute, Vighati and Pranapada 5°).
2. *(resolved)* **Kaala, Mrityu, Artha Prahara, Yama Ghantaka** match JH in
   seven charts (see Results): the middle of the part, as in the book.
3. **Varga lagna time window** (e.g. "D9 Navamsha (06:05:36 06:14:38)"): JH
   appears to extrapolate linearly from the lagna's speed; NewAstro solves for
   the exact sign change. Not yet compared with accurate JH output.
4. *(resolved)* **Shadbala matches JH** for all planets and components
   (`Shadbala_corrected_*.png`, JH set to the Parashara hora; the
   earlier `shadbala_blair*.png` used the Uma-Shambhu hora variant): totals and
   chesta within 0.06 virupas, everything else within 0.02. Notable conventions:
   - Saptavargaja: BPHS points, D-1 compound relationships, moolatrikona in
     D-1 only. Dig: from lagna + 90° / + 270°. Natonnata: the Sun's distance from
     lagna + 90°. Paksha/Drik: Mercury malefic when joined by more malefics, Moon
     benefic 90°–270° from the Sun, Moon's paksha doubled. Abda/Masa: Kali day
     count + 1. Ayana: classical kranti table on sidereal longitude + whole-degree
     ayanamsa. Drik: tapered special aspects, sum / 4.
   - Chesta (B.V. Raman, *Graha and Bhava Balas* ch. VI): mean longitudes and
     seeghrochchas from Raman's 1900 Ujjain epoch tables; kendra = seeghrochcha −
     (mean + true)/2 with a plain arithmetic average; the Sun's kendra is its
     sayana longitude + 90° (whole-degree ayanamsa); the Moon's its elongation.
   - The total leaves out the Sun's and Moon's chesta. Required strength for the
     Sun is 5 rupas (BPHS: 6.5).
   - Mercury's chesta is 0.06 high, consistent with ~1 hour difference in the
     elapsed time from Raman's epoch. The whole-degree ayanamsa (23° here) could
     also be a fixed 23°; a chart from another era would tell.
   Outer planets and nodes take no part in Shadbala.
   **Method 2** (Settings ▸ Shadbala, `shadbala2.rs`) is fitted to another
   program's tables (`ShadBala/*.pdf`: Blair, Merkel, Parton and Blair's
   time and place on fifteen later dates; `tests/shadbala_method2.rs`). All
   but chesta is within rounding (nata 0.02). Against method 1:
   - Dig from the real MC/IC. Nata by clock from the midpoint of sunrise and
     sunset; midnight half a *sidereal* day before it (fitted, unexplained).
   - Paksha: Moon a benefic and not doubled. Mercury a malefic with any
     malefic in its sign, nodes included, but not the Moon even waning (`AB*.pdf`).
   - Masa: the 30-day count starts 7 days later.
   - Ayana: 24° × sin(sayana longitude), exact ayanamsa; Sun not doubled.
   - Yuddha: difference of the totals to the more northerly planet, shown but
     not added (two wars seen); "Consider Yuddha" in the Shadbala window,
     offered when there is a war, adds it to kala bala and the total.
   - Chesta: Sun = ayana, Moon = paksha, both added to the total. The others:
     the share of the path along the zodiac (direct + retrograde) between
     conjunction (0) and opposition or inferior conjunction (60). Mean error
     0.4 virupas, at most 0.7 (Mercury 1.7, once 3.0 within days of conjunction): the program's turning points are
     displaced by up to a few days from the true ones, by a rule not found
     (not the mean Sun, right ascension, or extremes of speed or distance).
   - Drik: a quarter of each aspect but the whole of Mercury's and Jupiter's;
     special aspects by BPHS ch. 26; the waning Moon a malefic.
   - Required: Sun 6.5 rupas. Ishta = mean of uchcha and chesta (the Sun's
     chesta there from sayana + 90°), kashta = 60 − ishta.
   - Not followed: no saptavargaja points for the rasi with the Moon at 0°-3°
     Taurus (we give the relationship's).
   **Bhava bala** (`bhavabala.rs`, `tests/bhava_bala.rs`) from the same tables
   (those 18 charts and 3 more, whole numbers): the total Shadbala of the sign's lord; dig
   bala by the kind of sign, 10 a house from its strongest kendra;
   the aspects on the cusp (the lagna's degree) as in method 2's drik; +60 for
   Mercury and Jupiter in the sign, −60 for the Sun, Mars and Saturn; 15 for
   sirshodaya signs by day, prishtodaya by night, Pisces at twilight.
   Twilight follows sunrise (60 minutes after is twilight, 85 is day) and
   sunset (30 after is twilight, 221 night); 22 before sunrise is night and 30
   before sunset day. Its length is taken as 72 minutes (3 ghatikas).
5. *(resolved)* **Vimsopaka bala matches JH** within 0.006 for all nine
   grahas in all four groups, for Blair and Angela Merkel
   (`AMerkel*.{jhd,png}`, Parashara hora). JH's scheme: 20 points in
   an own sign, otherwise the compound relationship with the sign lord with the
   temporary relationship taken *within the varga* (18 / 15 / 10 / 7 / 5);
   exaltation and moolatrikona earn nothing extra. Rahu and Ketu have no own
   signs and share one relationship table (friends Venus and Saturn, neutral to
   Mercury and Jupiter, enemies of Sun, Moon and Mars). Saptavarga weights are
   JH's: D-1 5, D-2 2, D-3 3, D-7 1, D-9 2.5, D-12 4.5, D-30 2 (BPHS differs).
6. **Unverified:**
   - Degrees in some of the Shodasavarga's vargas, whose signs are covered
     only through the Vimsopaka match.
