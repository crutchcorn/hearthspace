//! Reproducible smoke benchmark, never reads editor data.
use hearthspace_keyboard_engine::prediction::Predictor;
use std::{collections::HashSet, hint::black_box, time::Instant};

const SPELL: [(&str, &str); 12] = [
    ("wrold", "world"),
    ("haert", "heart"),
    ("publci", "public"),
    ("peopel", "people"),
    ("watr", "water"),
    ("nevr", "never"),
    ("shold", "should"),
    ("quik", "quick"),
    ("smaall", "small"),
    ("beter", "better"),
    ("bock", "book"),
    ("scrool", "school"),
];
const PREFIX: [(&str, &str); 10] = [
    ("chil", "children"),
    ("que", "question"),
    ("wom", "woman"),
    ("gra", "great"),
    ("litt", "little"),
    ("uncl", "uncle"),
    ("sist", "sister"),
    ("ans", "answer"),
    ("appo", "appointment"),
    ("brow", "browser"),
];
const NEXT: [(&str, &str); 10] = [
    ("of ", "the"),
    ("at ", "once"),
    ("in ", "a"),
    ("as ", "if"),
    ("it ", "was"),
    ("would ", "be"),
    ("there ", "is"),
    ("looked ", "at"),
    ("could ", "not"),
    ("very ", "well"),
];

fn main() {
    let mut engine = Predictor::default();
    let start = Instant::now();
    engine.update("wrold".into(), 5, 5, true, true);
    println!("Cold first query {:?}", start.elapsed());
    let words: HashSet<_> = include_str!("../data/english.txt")
        .lines()
        .filter(|s| s.split_whitespace().count() == 2)
        .map(|s| s.split_once(' ').unwrap().0)
        .collect();
    let targets: Vec<_> = SPELL
        .iter()
        .chain(&PREFIX)
        .chain(&NEXT)
        .map(|p| p.1)
        .collect();
    let coverage = |words: &HashSet<&str>| targets.iter().filter(|w| words.contains(**w)).count();
    println!(
        "Bundled {} words, {}/32 targets",
        words.len(),
        coverage(&words)
    );
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).unwrap();
        let system = text.lines().filter_map(|l| l.split('/').next()).collect();
        println!("{path} {} /32 targets", coverage(&system));
    }
    for (name, distance) in [
        (
            "Levenshtein",
            strsim::levenshtein as fn(&str, &str) -> usize,
        ),
        ("OSA", strsim::osa_distance),
    ] {
        let start = Instant::now();
        let mut found = 0;
        for (query, goal) in SPELL {
            for &word in &words {
                if word.len().abs_diff(query.len()) <= 1
                    && black_box(distance(query, word)) == 1
                    && word == goal
                {
                    found += 1;
                }
            }
        }
        println!(
            "{name} {found}/12 within one edit, {:?}/scan",
            start.elapsed() / 12
        );
    }
    for (label, cases) in [
        ("spelling", SPELL.as_slice()),
        ("prefix", &PREFIX),
        ("next", &NEXT),
    ] {
        let mut hits = [0, 0];
        let mut times = vec![];
        for round in 0..100 {
            for &(query, goal) in cases {
                let n = query.len() as u32;
                let start = Instant::now();
                engine.update(query.into(), n, n, true, true);
                times.push(start.elapsed());
                if round == 0
                    && let Some(i) = engine.suggestions().iter().position(|w| w == goal)
                {
                    hits[0] += usize::from(i == 0);
                    hits[1] += 1;
                }
            }
        }
        times.sort();
        println!(
            "{label} top 1/3 {hits:?} of {}, p50 {:?} p95 {:?}",
            cases.len(),
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
    }
}
