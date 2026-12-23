//! The rule language of the yoga table (`table.rs`, written by
//! `scripts/gen_yogas.py`).
//!
//! A rule is an expression over atoms:
//!
//! ```text
//! a | b        either
//! a & b        both
//! a / b        either (binds tighter than `&`)
//! !a           not (gives no planets)
//! (a)          grouping; `/` binds tighter than `&`, `&` tighter than `|`
//!
//! The givers are a group of planets for each way a rule holds: each
//! alternative of `|` or `/`, each planet of `some`, each pair of `hlink`;
//! `&` and `every` join the groups of their parts.
//! some X set (a)   a holds for at least one planet X of the set
//! every X set (a)  a holds for every planet X of the set
//! @N (a)       a in D-N: in D-1 the planets' D-N positions, in D-N itself
//!              its own; false in every other chart
//! ```
//!
//! Planets (`P`) are `Su`…`Ke` (`seven` for the list Sun to Saturn), a house lord `L1`…`L12`, the lord of a
//! planet's sign `LMo` (`LL9`: the 9th lord's dispositor), the lord of a
//! planet's exaltation sign `EX`, or a variable `X`, `Y`, `Z`. A comma list
//! `P,P` in an atom means every one of them. Houses `H` count from the lagna
//! (1-12), signs `S` from Aries (0-11).
//!
//! Sets: `mal`, `ben` (natural malefics and benefics: the nodes and the waning
//! Moon are malefics), `seven` (Sun to Saturn), `five` (Mars to Saturn),
//! `nine`, or a planet list; `-P` takes planets out (`mal-Ra-Ke`).
//!
//! Atoms:
//!
//! ```text
//! in P H,H        each planet in one of the houses
//! same P,P        in one sign
//! sign P S,S      each in one of the signs
//! nav P S,S       = @9 (sign P S,S)
//! from P H,H Q    each P in one of the houses counted from Q
//! asp P Q,Q       P's sign aspected (graha drishti) by each Q
//! asponly P Q,Q   aspected by each Q and by no other of the seven
//! jasp P Q,Q      joined or aspected by each Q
//! asph Q H        house H aspected by each Q
//! sees Q H        each Q in or aspecting house H
//! xchg P Q        in each other's signs
//! assoc P Q       two planets joined, in mutual aspect or exchanging signs
//! masp P Q        two planets in mutual aspect
//! hlink H,H H,H   a lord of the first houses and a lord of the second (two
//!                 planets) joined, in mutual aspect, or each in the other's
//!                 house (an exchange of those two houses); a group per pair
//! link H,H        the lords of every two of the houses the same planet or
//!                 linked as in hlink
//! hsign H S,S     house H in one of the signs
//! own | exalt | debil | mt | friend | enemy | strong P
//!                 own sign (moolatrikona included); exalted; debilitated;
//!                 moolatrikona; in a (great) friend's sign; in a (great)
//!                 enemy's sign or debilitated; strong (neither debilitated
//!                 nor in a dusthana)
//! rules P H,H     P is the lord of one of the houses
//! is P set        P belongs to the set
//! ne P Q          different planets
//! alone P         no other graha in P's sign
//! combust | retro | fast | gandanta P
//! samenak P,P     in nakshatras of one lord (the same or trine nakshatras)
//! bright | dark   the Moon waxing (benefic) or waning
//! occ set H,H     a planet of the set in each of the houses
//! nsigns set N    the set's planets in exactly N signs
//! ref I           the yoga at index I of the table holds
//! cin set H,H n   at least n of the set in one of the houses
//! cfrom set H,H Q one of the set (other than Q) in one of the houses from Q
//! casp set P      P aspected by one of the set (other than P)
//! cfromasp set H Q set2   one of set in the Hth from Q, aspected by one of set2
//! csame set n     at least n of the set in one sign
//! cwith set P     one of the set (other than P) in P's sign
//! cexalt set H,H  one of the set exalted in one of the houses
//! csign set S,S   one of the set in one of the signs
//! casph set H n   at least n of the set aspecting house H
//! ```

use crate::types::Planet;

/// A planet named in a rule.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Term {
    Planet(Planet),
    /// The lord of a house.
    Lord(i32),
    /// The lord of the sign the planet occupies.
    Disp(Box<Term>),
    /// The lord of the planet's exaltation sign.
    ExLord(Box<Term>),
    Var(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Base {
    Malefic,
    Benefic,
    Seven,
    Five,
    Nine,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Set {
    pub base: Option<Base>,
    pub list: Vec<Term>,
    pub except: Vec<Term>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum State {
    Own,
    Exalted,
    Debilitated,
    Moolatrikona,
    Friend,
    Enemy,
    Strong,
    Combust,
    Retrograde,
    Fast,
    Gandanta,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Atom {
    In(Vec<Term>, Vec<i32>),
    Same(Vec<Term>),
    Sign(Vec<Term>, Vec<u8>),
    From(Vec<Term>, Vec<i32>, Term),
    Aspected(Term, Vec<Term>),
    AspectedOnly(Term, Vec<Term>),
    JoinedOrAspected(Term, Vec<Term>),
    AspectsHouse(Vec<Term>, i32),
    Sees(Vec<Term>, i32),
    Exchange(Term, Term),
    Assoc(Term, Term),
    MutualAspect(Term, Term),
    HouseLink(Vec<i32>, Vec<i32>),
    Link(Vec<i32>),
    HouseSign(i32, Vec<u8>),
    State(State, Vec<Term>),
    Rules(Term, Vec<i32>),
    Is(Term, Set),
    Ne(Term, Term),
    Alone(Term),
    SameNakLord(Vec<Term>),
    Bright,
    Dark,
    Occupied(Set, Vec<i32>),
    SignCount(Set, usize),
    Ref(usize),
    ClassIn(Set, Vec<i32>, usize),
    ClassFrom(Set, Vec<i32>, Term),
    ClassAspects(Set, Term),
    ClassFromAspected(Set, i32, Term, Set),
    ClassTogether(Set, usize),
    ClassWith(Set, Term),
    ClassExalted(Set, Vec<i32>),
    ClassSign(Set, Vec<u8>),
    ClassAspectsHouse(Set, i32, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Expr {
    /// `|`: the first that holds.
    First(Vec<Expr>),
    /// `&`
    All(Vec<Expr>),
    /// `/`: any, giving the planets of all that hold.
    Any(Vec<Expr>),
    Not(Box<Expr>),
    Exists(usize, Set, Box<Expr>),
    Every(usize, Set, Box<Expr>),
    Varga(u32, Box<Expr>),
    Atom(Atom),
}

fn var(s: &str) -> Option<usize> {
    ["X", "Y", "Z"].iter().position(|v| *v == s)
}

pub(super) fn term(s: &str) -> Option<Term> {
    if let Some(p) = Planet::GRAHAS.into_iter().find(|p| p.abbr() == s) {
        return Some(Term::Planet(p));
    }
    if let Some(v) = var(s) {
        return Some(Term::Var(v));
    }
    if let Some(rest) = s.strip_prefix('L') {
        if let Ok(h) = rest.parse::<i32>() {
            return (1..=12).contains(&h).then_some(Term::Lord(h));
        }
        return term(rest).map(|t| Term::Disp(Box::new(t)));
    }
    if let Some(rest) = s.strip_prefix('E') {
        return term(rest).map(|t| Term::ExLord(Box::new(t)));
    }
    None
}

fn terms(s: &str) -> Option<Vec<Term>> {
    if s == "seven" {
        return Some(Planet::SEVEN.into_iter().map(Term::Planet).collect());
    }
    s.split(',').map(term).collect()
}

fn nums<T: std::str::FromStr>(s: &str) -> Option<Vec<T>> {
    s.split(',').map(|n| n.parse().ok()).collect()
}

fn houses(s: &str) -> Option<Vec<i32>> {
    nums(s).filter(|hs: &Vec<i32>| hs.iter().all(|h| (1..=12).contains(h)))
}

fn signs(s: &str) -> Option<Vec<u8>> {
    nums(s).filter(|ss: &Vec<u8>| ss.iter().all(|&s| s < 12))
}

fn set(s: &str) -> Option<Set> {
    let mut parts = s.split('-');
    let head = parts.next()?;
    let base = match head {
        "mal" => Some(Base::Malefic),
        "ben" => Some(Base::Benefic),
        "seven" => Some(Base::Seven),
        "five" => Some(Base::Five),
        "nine" => Some(Base::Nine),
        _ => None,
    };
    let list = if base.is_some() { Vec::new() } else { terms(head)? };
    let except = parts.map(term).collect::<Option<Vec<_>>>()?;
    Some(Set { base, list, except })
}

fn one<T>(v: Option<Vec<T>>) -> Option<T> {
    let mut v = v?;
    (v.len() == 1).then(|| v.pop()).flatten()
}

fn atom(w: &[&str]) -> Option<Atom> {
    let state = |s: &str| {
        Some(match s {
            "own" => State::Own,
            "exalt" => State::Exalted,
            "debil" => State::Debilitated,
            "mt" => State::Moolatrikona,
            "friend" => State::Friend,
            "enemy" => State::Enemy,
            "strong" => State::Strong,
            "combust" => State::Combust,
            "retro" => State::Retrograde,
            "fast" => State::Fast,
            "gandanta" => State::Gandanta,
            _ => return None,
        })
    };
    let n = |s: &str| s.parse::<usize>().ok();
    let h = |s: &str| one(houses(s));
    Some(match *w {
        ["in", ps, hs] => Atom::In(terms(ps)?, houses(hs)?),
        ["same", ps] => Atom::Same(terms(ps)?),
        ["sign", ps, ss] => Atom::Sign(terms(ps)?, signs(ss)?),
        ["from", ps, hs, q] => Atom::From(terms(ps)?, houses(hs)?, term(q)?),
        ["asp", p, qs] => Atom::Aspected(term(p)?, terms(qs)?),
        ["asponly", p, qs] => Atom::AspectedOnly(term(p)?, terms(qs)?),
        ["jasp", p, qs] => Atom::JoinedOrAspected(term(p)?, terms(qs)?),
        ["asph", qs, hs] => Atom::AspectsHouse(terms(qs)?, h(hs)?),
        ["sees", qs, hs] => Atom::Sees(terms(qs)?, h(hs)?),
        ["xchg", a, b] => Atom::Exchange(term(a)?, term(b)?),
        ["assoc", a, b] => Atom::Assoc(term(a)?, term(b)?),
        ["masp", a, b] => Atom::MutualAspect(term(a)?, term(b)?),
        ["hlink", a, b] => Atom::HouseLink(houses(a)?, houses(b)?),
        ["link", hs] => Atom::Link(houses(hs)?),
        ["hsign", hs, ss] => Atom::HouseSign(h(hs)?, signs(ss)?),
        [s, ps] if state(s).is_some() => Atom::State(state(s)?, terms(ps)?),
        ["rules", p, hs] => Atom::Rules(term(p)?, houses(hs)?),
        ["is", p, k] => Atom::Is(term(p)?, set(k)?),
        ["ne", a, b] => Atom::Ne(term(a)?, term(b)?),
        ["alone", p] => Atom::Alone(term(p)?),
        ["samenak", ps] => Atom::SameNakLord(terms(ps)?),
        ["bright"] => Atom::Bright,
        ["dark"] => Atom::Dark,
        ["occ", k, hs] => Atom::Occupied(set(k)?, houses(hs)?),
        ["nsigns", k, c] => Atom::SignCount(set(k)?, n(c)?),
        ["ref", i] => Atom::Ref(n(i)?),
        ["cin", k, hs, c] => Atom::ClassIn(set(k)?, houses(hs)?, n(c)?),
        ["cfrom", k, hs, q] => Atom::ClassFrom(set(k)?, houses(hs)?, term(q)?),
        ["casp", k, p] => Atom::ClassAspects(set(k)?, term(p)?),
        ["cfromasp", k, hs, q, k2] => Atom::ClassFromAspected(set(k)?, h(hs)?, term(q)?, set(k2)?),
        ["csame", k, c] => Atom::ClassTogether(set(k)?, n(c)?),
        ["cwith", k, p] => Atom::ClassWith(set(k)?, term(p)?),
        ["cexalt", k, hs] => Atom::ClassExalted(set(k)?, houses(hs)?),
        ["csign", k, ss] => Atom::ClassSign(set(k)?, signs(ss)?),
        ["casph", k, hs, c] => Atom::ClassAspectsHouse(set(k)?, h(hs)?, n(c)?),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok<'a> {
    Op(char),
    Varga(u32),
    Word(&'a str),
}

fn tokens(text: &str) -> Option<Vec<Tok<'_>>> {
    let mut out = Vec::new();
    let mut start = None;
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let ch = b[i] as char;
        let op = matches!(ch, '|' | '&' | '/' | '!' | '(' | ')' | '@');
        if ch.is_whitespace() || op {
            if let Some(s) = start.take() {
                out.push(Tok::Word(&text[s..i]));
            }
        }
        if ch == '@' {
            let j = (i + 1..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
            out.push(Tok::Varga(text[i + 1..j].parse().ok()?));
            i = j;
            continue;
        }
        if op {
            out.push(Tok::Op(ch));
        } else if !ch.is_whitespace() && start.is_none() {
            start = Some(i);
        }
        i += 1;
    }
    if let Some(s) = start {
        out.push(Tok::Word(&text[s..]));
    }
    Some(out)
}

struct Parser<'a> {
    toks: Vec<Tok<'a>>,
    at: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<Tok<'a>> {
        self.toks.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(Tok::Op(c)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    /// Operands joined by `op`, one level of precedence.
    fn level(&mut self, op: char, next: fn(&mut Self) -> Option<Expr>, wrap: fn(Vec<Expr>) -> Expr) -> Option<Expr> {
        let mut v = vec![next(self)?];
        while self.eat(op) {
            v.push(next(self)?);
        }
        Some(if v.len() == 1 { v.pop()? } else { wrap(v) })
    }

    fn first(&mut self) -> Option<Expr> {
        self.level('|', Self::all, Expr::First)
    }

    fn all(&mut self) -> Option<Expr> {
        self.level('&', Self::any, Expr::All)
    }

    fn any(&mut self) -> Option<Expr> {
        self.level('/', Self::unary, Expr::Any)
    }

    fn unary(&mut self) -> Option<Expr> {
        if self.eat('!') {
            return Some(Expr::Not(Box::new(self.unary()?)));
        }
        if self.eat('(') {
            let e = self.first()?;
            return self.eat(')').then_some(e);
        }
        if let Some(Tok::Varga(n)) = self.peek() {
            self.at += 1;
            return Some(Expr::Varga(n, Box::new(self.unary()?)));
        }
        let mut words: Vec<&'a str> = Vec::new();
        while let Some(Tok::Word(w)) = self.peek() {
            words.push(w);
            self.at += 1;
        }
        match words.as_slice() {
            [q @ ("some" | "every"), v, k] => {
                let (v, k) = (var(v)?, set(k)?);
                let body = Box::new(self.unary()?);
                Some(if *q == "some" { Expr::Exists(v, k, body) } else { Expr::Every(v, k, body) })
            }
            ["nav", ps, ss] => Some(Expr::Varga(9, Box::new(Expr::Atom(Atom::Sign(terms(ps)?, signs(ss)?))))),
            w => atom(w).map(Expr::Atom),
        }
    }
}

/// Reads a rule; None if it is not well formed.
pub(super) fn parse(text: &str) -> Option<Expr> {
    let mut p = Parser { toks: tokens(text)?, at: 0 };
    let e = p.first()?;
    (p.at == p.toks.len()).then_some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_and_terms() {
        // `/` binds tighter than `&`, `&` tighter than `|`.
        let e = parse("in Su 1 / in Mo 1 & same Su,Mo | !hsign 1 0").unwrap();
        let Expr::First(alts) = e else { panic!() };
        assert!(matches!(&alts[0], Expr::All(v) if matches!(&v[0], Expr::Any(a) if a.len() == 2)));
        assert!(matches!(&alts[1], Expr::Not(_)));
        assert_eq!(term("L9"), Some(Term::Lord(9)));
        assert_eq!(term("LMo"), Some(Term::Disp(Box::new(Term::Planet(Planet::Moon)))));
        assert_eq!(term("EX"), Some(Term::ExLord(Box::new(Term::Var(0)))));
        assert_eq!(term("L13"), None);
        let e = parse("some X seven-Mo (debil X & @9 (exalt X))").unwrap();
        assert!(matches!(e, Expr::Exists(0, Set { base: Some(Base::Seven), .. }, _)));
        assert!(parse("in Su").is_none() && parse("(in Su 1").is_none() && parse("in Su 1 )").is_none());
    }
}
