//! The rule language's grammar: a rule parsed into an [`Expr`] of words.
//! The library (`zootr`) resolves them for a seed into a need it meets.

use anyhow::{Context, Result, bail, ensure};

/// A parsed rule, words unresolved.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Word(String),
    All(Vec<Expr>),
    Any(Vec<Expr>),
}

/// The rule as a file writes it, with brackets only where they're needed.
impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let join = |parts: &[Expr], word: &str, f: &mut std::fmt::Formatter| {
            let parts: Vec<String> = (parts.iter())
                .map(|p| match p {
                    Expr::Word(_) => p.to_string(),
                    _ => format!("({p})"),
                })
                .collect();
            write!(f, "{}", parts.join(word))
        };
        match self {
            Expr::Word(w) => write!(f, "{w}"),
            Expr::All(parts) => join(parts, " and ", f),
            Expr::Any(parts) => join(parts, " or ", f),
        }
    }
}

/// What [`Expr::simplified`] settles a rule to.
enum Folded {
    True,
    False,
    Rule(Expr),
}

impl Expr {
    /// The rule in its simplest true form: inside an `and` that fixes the
    /// age, `adult` and `child` are settled (the other age is never), an
    /// `and` or `or` nested in its own kind joins it, repeats drop, and an
    /// `or` branch another one's parts all contain is absorbed
    /// (`x or (x and y)` is `x`). None when it always holds, `never` when it
    /// never can.
    pub fn simplified(&self) -> Option<Expr> {
        match self.fold(None) {
            Folded::True => None,
            Folded::False => Some(Expr::Word("never".into())),
            Folded::Rule(e) => Some(e),
        }
    }

    /// `self` knowing the age (`adult` or `child`) the rule around it fixed.
    fn fold(&self, age: Option<&str>) -> Folded {
        let is_age = |w: &str| matches!(w, "adult" | "child");
        match self {
            Expr::Word(w) if is_age(w) => match age {
                Some(a) if a == w => Folded::True,
                Some(_) => Folded::False,
                None => Folded::Rule(self.clone()),
            },
            Expr::Word(w) if w == "never" => Folded::False,
            Expr::Word(_) => Folded::Rule(self.clone()),
            Expr::All(parts) => {
                let mut inner = age;
                for p in parts {
                    if let Expr::Word(w) = p
                        && is_age(w)
                    {
                        match inner {
                            Some(a) if a != w => return Folded::False,
                            _ => inner = Some(w),
                        }
                    }
                }
                let mut out: Vec<Expr> = Vec::new();
                for p in parts {
                    let at = match p {
                        Expr::Word(w) if is_age(w) => age,
                        _ => inner,
                    };
                    match p.fold(at) {
                        Folded::True => {}
                        Folded::False => return Folded::False,
                        Folded::Rule(Expr::All(more)) => out.extend(more),
                        Folded::Rule(e) => out.push(e),
                    }
                }
                dedup(&mut out);
                Self::grouped(out, true)
            }
            Expr::Any(parts) => {
                let mut out: Vec<Expr> = Vec::new();
                for p in parts {
                    match p.fold(age) {
                        Folded::True => return Folded::True,
                        Folded::False => {}
                        Folded::Rule(Expr::Any(more)) => out.extend(more),
                        Folded::Rule(e) => out.push(e),
                    }
                }
                dedup(&mut out);
                let all = out.clone();
                out.retain(|p| {
                    !all.iter()
                        .any(|q| q != p && conjuncts(q).iter().all(|c| conjuncts(p).contains(c)))
                });
                Self::grouped(out, false)
            }
        }
    }

    fn grouped(mut parts: Vec<Expr>, all: bool) -> Folded {
        match parts.len() {
            0 if all => Folded::True,
            0 => Folded::False,
            1 => Folded::Rule(parts.remove(0)),
            _ if all => Folded::Rule(Expr::All(parts)),
            _ => Folded::Rule(Expr::Any(parts)),
        }
    }
}

/// `parts` without a repeat of an earlier one.
fn dedup(parts: &mut Vec<Expr>) {
    let mut seen: Vec<Expr> = Vec::new();
    parts.retain(|p| {
        let new = !seen.contains(p);
        seen.push(p.clone());
        new
    });
}

/// The parts an `or` branch asks all of.
fn conjuncts(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::All(parts) => parts.iter().collect(),
        _ => vec![e],
    }
}

/// A flag's GameData hash, from its name or its `#hash`.
pub fn flag_hash(flag: &str) -> Option<u32> {
    match flag.strip_prefix('#') {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => Some(ounce_formats::murmur3(flag.as_bytes())),
    }
}

pub fn parse(text: &str) -> Result<Expr> {
    let spaced = text.replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    let expr = or(&tokens, &mut at).with_context(|| format!("rule `{text}`"))?;
    ensure!(
        at == tokens.len(),
        "rule `{text}`: unexpected `{}`",
        tokens[at]
    );
    Ok(expr)
}

fn or(tokens: &[&str], at: &mut usize) -> Result<Expr> {
    joined(tokens, at, "or", and, Expr::Any)
}

fn and(tokens: &[&str], at: &mut usize) -> Result<Expr> {
    joined(tokens, at, "and", atom, Expr::All)
}

/// Terms parsed by `term`, separated by `op`. `and` binds tighter than `or`.
fn joined(
    tokens: &[&str],
    at: &mut usize,
    op: &str,
    term: fn(&[&str], &mut usize) -> Result<Expr>,
    group: fn(Vec<Expr>) -> Expr,
) -> Result<Expr> {
    let mut terms = vec![term(tokens, at)?];
    while tokens.get(*at) == Some(&op) {
        *at += 1;
        terms.push(term(tokens, at)?);
    }
    Ok(if terms.len() == 1 {
        terms.remove(0)
    } else {
        group(terms)
    })
}

fn atom(tokens: &[&str], at: &mut usize) -> Result<Expr> {
    let Some(&token) = tokens.get(*at) else {
        bail!("ends early");
    };
    *at += 1;
    match token {
        "(" => {
            let inner = or(tokens, at)?;
            ensure!(tokens.get(*at) == Some(&")"), "missing `)`");
            *at += 1;
            Ok(inner)
        }
        ")" | "and" | "or" => bail!("unexpected `{token}`"),
        word => Ok(Expr::Word(word.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_settles_the_age_its_branch_fixes() {
        let rule = |t: &str| parse(t).unwrap().simplified().map(|e| e.to_string());
        let want = Some("(adult and longshot) or child".to_string());
        assert_eq!(
            rule("(adult and (child or longshot)) or (child and (child or longshot))"),
            want
        );
        assert_eq!(rule("adult and child"), Some("never".into()));
        assert_eq!(
            rule("adult and (child or hammer)"),
            Some("adult and hammer".into())
        );
    }

    #[test]
    fn an_or_absorbs_a_branch_that_asks_more_than_another() {
        let rule = |t: &str| parse(t).unwrap().simplified().map(|e| e.to_string());
        assert_eq!(rule("bow or (bow and hammer)"), Some("bow".into()));
        assert_eq!(rule("bow or hammer or bow"), Some("bow or hammer".into()));
        assert_eq!(rule("adult and (adult or hammer)"), Some("adult".into()));
    }

    fn w(s: &str) -> Expr {
        Expr::Word(s.into())
    }

    #[test]
    fn and_binds_tighter_than_or() {
        assert_eq!(
            parse("a or b and c").unwrap(),
            Expr::Any(vec![w("a"), Expr::All(vec![w("b"), w("c")])])
        );
        assert_eq!(
            parse("(a or b) and c").unwrap(),
            Expr::All(vec![Expr::Any(vec![w("a"), w("b")]), w("c")])
        );
        assert_eq!(parse("  a  ").unwrap(), w("a"));
    }

    #[test]
    fn bad_rules_fail() {
        for bad in ["", "a or", "(a", "a)", "a b", "and a", "()"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
