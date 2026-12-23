//! Yogas: the combinations of the Main Yogas set, Saravali and Garga Hora
//! (`scripts/yogas/`), checked in any divisional chart.
//!
//! `scripts/gen_yogas.py` reads each table's "Definition" into a rule (see
//! [`rule`] for the language; the definitions it cannot read are written by
//! hand in `scripts/yoga_rules.txt`) and writes them to `table.rs`.
//!
//! Conventions: planets are the grahas named; benefics and malefics are the
//! natural ones (Jupiter, Venus, Mercury, and the Moon from Shukla to Krishna
//! Ashtami, are benefics; the nodes are malefics). Aspects are graha drishti.
//! Two planets are associated by conjunction, mutual aspect or exchange.
//! "Strong" means not debilitated and not in a dusthana. Signs, houses and
//! lords are those of the chosen divisional chart.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::chart::{Body, Chart};
use crate::dignity::{basic_dignity, dignity, Dignity};
use crate::types::{Planet, Rasi};
use crate::varga;

use rule::{Atom, Base, Expr, Set, State, Term};

mod rule;
#[rustfmt::skip]
mod table;

/// Where a yoga comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum YogaSource {
    /// The Main Yogas set: raja, dhana, viparita and learning yogas from
    /// BPHS, Phaladeepika and others.
    Main,
    /// Saravali.
    Saravali,
    /// Garga Hora.
    Garga,
}

impl YogaSource {
    pub const ALL: [YogaSource; 3] = [YogaSource::Main, YogaSource::Saravali, YogaSource::Garga];

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            YogaSource::Main => "Main Yogas",
            YogaSource::Saravali => "Saravali",
            YogaSource::Garga => "Garga Hora",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Yoga {
    /// Position in the table (1-based).
    pub index: usize,
    pub source: YogaSource,
    /// The chapter of Saravali or Garga Hora, the section of the Main Yogas.
    pub chapter: u32,
    /// The chapter's or section's title.
    pub category: &'static str,
    pub name: &'static str,
    pub definition: &'static str,
    pub results: &'static str,
    /// Planets giving the yoga ("Ma, Ju"); when it forms more than one way,
    /// the planets of each ("Su, Me; Ve, Sa").
    pub givers: String,
}

const DUSTHANA: [i32; 3] = [6, 8, 12];

/// A divisional chart, as the rules read it.
struct Ctx<'a> {
    chart: &'a Chart,
    n: u32,
    lagna: Rasi,
    sign: [Rasi; 9],
    /// Longitude in the varga (sign × 30 + degree), for dignities.
    vlon: [f64; 9],
    /// Between Shukla and Krishna Ashtami: the Moon counts as a benefic.
    waxing: bool,
}

impl<'a> Ctx<'a> {
    fn new(chart: &'a Chart, n: u32) -> Ctx<'a> {
        let sign = std::array::from_fn(|i| chart.varga_rasi(Body::Planet(Planet::GRAHAS[i]), n));
        let vlon = std::array::from_fn(|i| {
            let lon = chart.pos(Planet::GRAHAS[i]).lon;
            varga::varga_rasi(lon, n).0 as f64 * 30.0 + varga::varga_degree(lon, n)
        });
        Ctx {
            chart,
            n,
            lagna: chart.varga_rasi(Body::Lagna, n),
            sign,
            vlon,
            waxing: crate::functional::moon_is_benefic(chart),
        }
    }

    fn s(&self, p: Planet) -> Rasi {
        self.sign[p.idx()]
    }
    /// House (1-12) of a planet from the lagna.
    fn h(&self, p: Planet) -> i32 {
        self.lagna.count_to(self.s(p))
    }
    fn house_sign(&self, h: i32) -> Rasi {
        self.lagna.nth(h)
    }
    fn lord(&self, h: i32) -> Planet {
        self.house_sign(h).lord()
    }
    fn benefic(&self, p: Planet) -> bool {
        match p {
            Planet::Jupiter | Planet::Venus | Planet::Mercury => true,
            Planet::Moon => self.waxing,
            _ => false,
        }
    }
    fn malefic(&self, p: Planet) -> bool {
        p.idx() < 9 && !self.benefic(p)
    }
    /// Graha drishti of `p` on sign `r` (not counting occupation).
    fn aspects(&self, p: Planet, r: Rasi) -> bool {
        p.drishti_houses().iter().any(|&h| self.s(p).nth(h) == r)
    }
    fn exchange(&self, a: Planet, b: Planet) -> bool {
        a != b && self.s(a).lord() == b && self.s(b).lord() == a
    }
    /// Conjunction, mutual aspect or exchange.
    fn assoc(&self, a: Planet, b: Planet) -> bool {
        a != b
            && (self.s(a) == self.s(b)
                || (self.aspects(a, self.s(b)) && self.aspects(b, self.s(a)))
                || self.exchange(a, b))
    }
    /// The lords of two houses (two planets) joined, in mutual aspect, or
    /// exchanging those two houses' signs: an exchange through their other
    /// signs links other lordships.
    fn house_link(&self, a: i32, b: i32) -> bool {
        let (x, y) = (self.lord(a), self.lord(b));
        x != y
            && (self.s(x) == self.s(y)
                || (self.aspects(x, self.s(y)) && self.aspects(y, self.s(x)))
                || (self.h(x) == b && self.h(y) == a))
    }
    fn from(&self, base: Rasi, p: Planet) -> i32 {
        base.count_to(self.s(p))
    }
    fn basic(&self, p: Planet) -> Option<Dignity> {
        basic_dignity(p, self.vlon[p.idx()])
    }
    fn state(&self, st: State, p: Planet) -> bool {
        let pos = self.chart.pos(p);
        match st {
            State::Own => self.s(p).lord() == p || p.own_rasis().contains(&self.s(p)),
            State::Exalted => self.basic(p) == Some(Dignity::Exalted),
            State::Debilitated => self.basic(p) == Some(Dignity::Debilitated),
            State::Moolatrikona => self.basic(p) == Some(Dignity::Moolatrikona),
            State::Friend => {
                matches!(dignity(p, self.vlon[p.idx()], |q| self.s(q)), Some(Dignity::Friend | Dignity::GreatFriend))
            }
            State::Enemy => matches!(
                dignity(p, self.vlon[p.idx()], |q| self.s(q)),
                Some(Dignity::Enemy | Dignity::GreatEnemy | Dignity::Debilitated)
            ),
            State::Strong => self.basic(p) != Some(Dignity::Debilitated) && !DUSTHANA.contains(&self.h(p)),
            State::Combust => {
                let gap = crate::norm360(pos.lon - self.chart.pos(Planet::Sun).lon);
                combust_orb(p, pos.speed < 0.0).is_some_and(|orb| gap.min(360.0 - gap) <= orb)
            }
            State::Retrograde => pos.speed < 0.0,
            State::Fast => mean_motion(p).is_some_and(|m| pos.speed > m),
            State::Gandanta => {
                // The last navamsa of a water sign, the first of a fire sign.
                let l = self.vlon[p.idx()];
                let (sign, deg) = ((l / 30.0) as usize % 12, l.rem_euclid(30.0));
                ([3, 7, 11].contains(&sign) && deg >= 30.0 - 10.0 / 3.0)
                    || ([0, 4, 8].contains(&sign) && deg < 10.0 / 3.0)
            }
        }
    }
    /// Nakshatra (0-26) in the varga.
    fn nakshatra(&self, p: Planet) -> usize {
        (self.vlon[p.idx()] / (360.0 / 27.0)) as usize % 27
    }
}

/// Combustion distances from the Sun (BPHS), the smaller ones when retrograde.
fn combust_orb(p: Planet, retro: bool) -> Option<f64> {
    use Planet::*;
    Some(match p {
        Moon => 12.0,
        Mars => 17.0,
        Mercury if retro => 12.0,
        Mercury => 14.0,
        Jupiter => 11.0,
        Venus if retro => 8.0,
        Venus => 10.0,
        Saturn => 15.0,
        _ => return None,
    })
}

/// Mean daily motion, for "fast-moving".
fn mean_motion(p: Planet) -> Option<f64> {
    use Planet::*;
    Some(match p {
        Sun | Mercury | Venus => 0.9856,
        Moon => 13.176,
        Mars => 0.524,
        Jupiter => 0.0831,
        Saturn => 0.0335,
        _ => return None,
    })
}

/// "Su, Me; Ve, Sa": the planets of each way the yoga forms.
fn names(groups: &[Vec<Planet>]) -> String {
    groups.iter().map(|g| g.iter().map(|p| p.abbr()).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join("; ")
}

/// Each group in planet order, and the groups in that order; groups repeated,
/// or inside another one, left out.
fn tidy(mut groups: Groups) -> Groups {
    for g in &mut groups {
        g.sort_by_key(|p| p.idx());
        g.dedup();
    }
    groups.sort_by(|a, b| a.iter().map(|p| p.idx()).cmp(b.iter().map(|p| p.idx())));
    let mut out: Groups = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        let within = |h: &Vec<Planet>| g.iter().all(|p| h.contains(p));
        let dup = out.contains(g);
        let inside = groups.iter().enumerate().any(|(j, h)| j != i && h.len() > g.len() && within(h));
        if !dup && !inside {
            out.push(g.clone());
        }
    }
    out
}

/// Every group of `a` with every group of `b`: both conditions hold together.
fn product(a: &Groups, b: &Groups) -> Groups {
    tidy(a.iter().flat_map(|g| b.iter().map(move |h| [g.clone(), h.clone()].concat())).collect())
}

/// The parsed rules, read once.
fn rules() -> &'static [Expr] {
    static RULES: std::sync::OnceLock<Vec<Expr>> = std::sync::OnceLock::new();
    RULES.get_or_init(|| {
        table::TABLE
            .iter()
            .map(|e| rule::parse(e.7).unwrap_or_else(|| panic!("rule of {} does not parse: {}", e.4, e.7)))
            .collect()
    })
}

type Env = [Option<Planet>; 3];
/// The planets giving a rule that holds, a group for each way it forms (each
/// alternative or planet of a quantifier that holds); None when it does not.
type Groups = Vec<Vec<Planet>>;
type Held = Option<Groups>;

/// Evaluates the rules in one chart, with the other vargas the rules look at
/// and the yogas they refer to computed when first needed.
struct Eval<'a> {
    base: Rc<Ctx<'a>>,
    vargas: RefCell<HashMap<u32, Rc<Ctx<'a>>>>,
    done: RefCell<HashMap<usize, Held>>,
}

impl<'a> Eval<'a> {
    fn yoga(&self, i: usize) -> Held {
        if let Some(h) = self.done.borrow().get(&i) {
            return h.clone();
        }
        let h = self.expr(&self.base, &rules()[i], &mut [None; 3]);
        self.done.borrow_mut().insert(i, h.clone());
        h
    }

    fn varga(&self, c: &Ctx<'a>, n: u32) -> Option<Rc<Ctx<'a>>> {
        if c.n != 1 && c.n != n {
            return None;
        }
        if n == self.base.n {
            return Some(self.base.clone());
        }
        let mut vs = self.vargas.borrow_mut();
        Some(vs.entry(n).or_insert_with(|| Rc::new(Ctx::new(c.chart, n))).clone())
    }

    fn expr(&self, c: &Ctx<'a>, e: &Expr, env: &mut Env) -> Held {
        match e {
            Expr::First(v) | Expr::Any(v) => {
                let held: Vec<Groups> = v.iter().filter_map(|e| self.expr(c, e, env)).collect();
                (!held.is_empty()).then(|| tidy(held.concat()))
            }
            Expr::All(v) => {
                let mut out: Groups = vec![Vec::new()];
                for e in v {
                    out = product(&out, &self.expr(c, e, env)?);
                }
                Some(out)
            }
            Expr::Not(e) => self.expr(c, e, env).is_none().then(|| vec![Vec::new()]),
            Expr::Exists(v, set, body) | Expr::Every(v, set, body) => {
                let every = matches!(e, Expr::Every(..));
                let saved = env[*v];
                let mut out: Groups = if every { vec![Vec::new()] } else { Vec::new() };
                let mut any = false;
                for p in members(c, set, env) {
                    env[*v] = Some(p);
                    match self.expr(c, body, env) {
                        Some(g) if every => out = product(&out, &g),
                        Some(g) => {
                            any = true;
                            out.extend(g);
                        }
                        None if every => {
                            env[*v] = saved;
                            return None;
                        }
                        None => {}
                    }
                }
                env[*v] = saved;
                (every || any).then(|| tidy(out))
            }
            Expr::Varga(n, e) => {
                let d = self.varga(c, *n)?;
                self.expr(&d, e, env)
            }
            Expr::Atom(Atom::Ref(i)) => self.yoga(*i),
            Expr::Atom(Atom::HouseLink(a, b)) => {
                let mut out = Vec::new();
                for &x in a {
                    for &y in b {
                        if c.house_link(x, y) {
                            out.push(vec![c.lord(x), c.lord(y)]);
                        }
                    }
                }
                (!out.is_empty()).then(|| tidy(out))
            }
            Expr::Atom(a) => self.atom(c, a, env).map(|g| vec![g]),
        }
    }

    /// An atom that forms one way: its planets, or None.
    fn atom(&self, c: &Ctx, a: &Atom, env: &Env) -> Option<Vec<Planet>> {
        let t = |t: &Term| resolve(c, t, env);
        let ts = |v: &[Term]| v.iter().map(|x| resolve(c, x, env)).collect::<Vec<_>>();
        let when = |ok: bool, ps: Vec<Planet>| ok.then_some(ps);
        match a {
            Atom::In(ps, hs) => {
                let ps = ts(ps);
                when(ps.iter().all(|&p| hs.contains(&c.h(p))), ps)
            }
            Atom::Same(ps) => {
                let ps = ts(ps);
                when(ps.iter().all(|&p| c.s(p) == c.s(ps[0])), ps)
            }
            Atom::Sign(ps, ss) => {
                let ps = ts(ps);
                when(ps.iter().all(|&p| ss.contains(&c.s(p).0)), ps)
            }
            Atom::From(ps, hs, q) => {
                let (ps, q) = (ts(ps), t(q));
                when(ps.iter().all(|&p| hs.contains(&c.from(c.s(q), p))), [ps, vec![q]].concat())
            }
            Atom::Aspected(p, qs) => {
                let (p, qs) = (t(p), ts(qs));
                when(qs.iter().all(|&q| q != p && c.aspects(q, c.s(p))), [vec![p], qs].concat())
            }
            Atom::AspectedOnly(p, qs) => {
                let (p, qs) = (t(p), ts(qs));
                let by: Vec<Planet> = Planet::SEVEN.into_iter().filter(|&q| q != p && c.aspects(q, c.s(p))).collect();
                when(qs.iter().all(|q| by.contains(q)) && by.iter().all(|q| qs.contains(q)), [vec![p], qs].concat())
            }
            Atom::JoinedOrAspected(p, qs) => {
                let (p, qs) = (t(p), ts(qs));
                when(qs.iter().all(|&q| q != p && (c.s(q) == c.s(p) || c.aspects(q, c.s(p)))), [vec![p], qs].concat())
            }
            Atom::AspectsHouse(qs, h) => {
                let qs = ts(qs);
                when(qs.iter().all(|&q| c.aspects(q, c.house_sign(*h))), qs)
            }
            Atom::Sees(qs, h) => {
                let qs = ts(qs);
                when(qs.iter().all(|&q| c.h(q) == *h || c.aspects(q, c.house_sign(*h))), qs)
            }
            Atom::Exchange(a, b) => {
                let (a, b) = (t(a), t(b));
                when(c.exchange(a, b), vec![a, b])
            }
            Atom::Assoc(a, b) => {
                let (a, b) = (t(a), t(b));
                when(c.assoc(a, b), vec![a, b])
            }
            Atom::MutualAspect(a, b) => {
                let (a, b) = (t(a), t(b));
                when(a != b && c.aspects(a, c.s(b)) && c.aspects(b, c.s(a)), vec![a, b])
            }
            Atom::Link(hs) => {
                let ok = hs.iter().all(|&a| hs.iter().all(|&b| c.lord(a) == c.lord(b) || c.house_link(a, b)));
                when(ok, hs.iter().map(|&h| c.lord(h)).collect())
            }
            Atom::HouseLink(..) | Atom::Ref(_) => unreachable!("evaluated in expr"),
            Atom::HouseSign(h, ss) => when(ss.contains(&c.house_sign(*h).0), Vec::new()),
            Atom::State(st, ps) => {
                let ps = ts(ps);
                when(ps.iter().all(|&p| c.state(*st, p)), ps)
            }
            Atom::Rules(p, hs) => {
                let p = t(p);
                when(hs.iter().any(|&h| c.lord(h) == p), vec![p])
            }
            Atom::Is(p, set) => {
                let p = t(p);
                when(members(c, set, env).contains(&p), vec![p])
            }
            Atom::Ne(a, b) => when(t(a) != t(b), Vec::new()),
            Atom::Alone(p) => {
                let p = t(p);
                when(Planet::GRAHAS.iter().all(|&q| q == p || c.s(q) != c.s(p)), vec![p])
            }
            Atom::SameNakLord(ps) => {
                let ps = ts(ps);
                when(ps.iter().all(|&p| c.nakshatra(p) % 9 == c.nakshatra(ps[0]) % 9), ps)
            }
            Atom::Bright => when(c.waxing, vec![Planet::Moon]),
            Atom::Dark => when(!c.waxing, vec![Planet::Moon]),
            Atom::Occupied(set, hs) => {
                let m = members(c, set, env);
                let ok = hs.iter().all(|&h| m.iter().any(|&p| c.h(p) == h));
                when(ok, m.into_iter().filter(|&p| hs.contains(&c.h(p))).collect())
            }
            Atom::SignCount(set, n) => {
                let m = members(c, set, env);
                let mut signs: Vec<u8> = m.iter().map(|&p| c.s(p).0).collect();
                signs.sort();
                signs.dedup();
                when(signs.len() == *n, m)
            }
            Atom::ClassIn(k, hs, n) => {
                // In one of the houses, at least n of them in one house.
                let m = members(c, k, env);
                hs.iter()
                    .map(|&h| m.iter().copied().filter(|&p| c.h(p) == h).collect::<Vec<_>>())
                    .find(|v| v.len() >= *n)
            }
            Atom::ClassFrom(k, hs, q) => {
                let q = t(q);
                let v: Vec<Planet> =
                    members(c, k, env).into_iter().filter(|&p| p != q && hs.contains(&c.from(c.s(q), p))).collect();
                when(!v.is_empty(), v)
            }
            Atom::ClassAspects(k, p) => {
                let p = t(p);
                let by: Vec<Planet> =
                    members(c, k, env).into_iter().filter(|&q| q != p && c.aspects(q, c.s(p))).collect();
                when(!by.is_empty(), [vec![p], by].concat())
            }
            Atom::ClassFromAspected(k, n, q, k2) => {
                let q = t(q);
                let mut out = Vec::new();
                for m in members(c, k, env).into_iter().filter(|&p| p != q && c.from(c.s(q), p) == *n) {
                    let by: Vec<Planet> =
                        members(c, k2, env).into_iter().filter(|&b| b != m && c.aspects(b, c.s(m))).collect();
                    if !by.is_empty() {
                        out.push(m);
                        out.extend(by);
                    }
                }
                when(!out.is_empty(), out)
            }
            Atom::ClassTogether(k, n) => {
                let m = members(c, k, env);
                Rasi::ALL
                    .into_iter()
                    .map(|r| m.iter().copied().filter(|&p| c.s(p) == r).collect::<Vec<_>>())
                    .find(|v| v.len() >= *n)
            }
            Atom::ClassWith(k, p) => {
                let p = t(p);
                let with: Vec<Planet> =
                    members(c, k, env).into_iter().filter(|&q| q != p && c.s(q) == c.s(p)).collect();
                when(!with.is_empty(), [vec![p], with].concat())
            }
            Atom::ClassExalted(k, hs) => {
                let v: Vec<Planet> = members(c, k, env)
                    .into_iter()
                    .filter(|&p| c.state(State::Exalted, p) && hs.contains(&c.h(p)))
                    .collect();
                when(!v.is_empty(), v)
            }
            Atom::ClassSign(k, ss) => {
                let v: Vec<Planet> = members(c, k, env).into_iter().filter(|&p| ss.contains(&c.s(p).0)).collect();
                when(!v.is_empty(), v)
            }
            Atom::ClassAspectsHouse(k, h, n) => {
                let v: Vec<Planet> =
                    members(c, k, env).into_iter().filter(|&p| c.aspects(p, c.house_sign(*h))).collect();
                when(v.len() >= *n, v)
            }
        }
    }
}

fn resolve(c: &Ctx, t: &Term, env: &Env) -> Planet {
    match t {
        Term::Planet(p) => *p,
        Term::Lord(h) => c.lord(*h),
        Term::Disp(t) => c.s(resolve(c, t, env)).lord(),
        // The nodes' exaltation signs (Gemini, Sagittarius) have lords too.
        Term::ExLord(t) => {
            let p = resolve(c, t, env);
            p.exaltation().map_or(p, |(r, _)| r.lord())
        }
        Term::Var(v) => env[*v].expect("rule variables are bound by a quantifier"),
    }
}

/// The planets of a set, in planet order.
fn members(c: &Ctx, set: &Set, env: &Env) -> Vec<Planet> {
    let except: Vec<Planet> = set.except.iter().map(|t| resolve(c, t, env)).collect();
    let listed: Vec<Planet> = set.list.iter().map(|t| resolve(c, t, env)).collect();
    Planet::GRAHAS
        .into_iter()
        .filter(|&p| match set.base {
            Some(Base::Malefic) => c.malefic(p),
            Some(Base::Benefic) => c.benefic(p),
            Some(Base::Seven) => p.idx() < 7,
            Some(Base::Five) => (2..7).contains(&p.idx()),
            Some(Base::Nine) => true,
            None => listed.contains(&p),
        })
        .filter(|p| !except.contains(p))
        .collect()
}

/// Yogas present in divisional chart D-`n` (D-1 = rasi chart), in the
/// tables' order: the Main Yogas, Saravali, then Garga Hora. The givers are
/// the planets of the conditions that hold, a group for each way it forms.
pub fn yogas(chart: &Chart, n: u32) -> Vec<Yoga> {
    let ev = Eval { base: Rc::new(Ctx::new(chart, n)), vargas: RefCell::default(), done: RefCell::default() };
    let mut out = Vec::new();
    for (k, e) in table::TABLE.iter().enumerate() {
        let Some(groups) = ev.yoga(k).map(tidy) else { continue };
        let (source, chapter, category, _, name, definition, results, _) = *e;
        out.push(Yoga { index: k + 1, source, chapter, category, name, definition, results, givers: names(&groups) });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_rule_parses() {
        assert_eq!(super::rules().len(), super::table::TABLE.len());
    }
}
