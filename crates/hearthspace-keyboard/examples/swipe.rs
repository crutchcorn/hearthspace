//! Replay recorded QWERTY gestures through the release-time decoder.
use hearthspace_keyboard::futo::Worker;
use hearthspace_keyboard_engine::{
    Panel,
    swipe::{self, Encoder},
};
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
struct Record {
    word: String,
    data: Vec<Point>,
}
#[derive(Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let file = File::open(args.next().expect("supply swipe-1 test.jsonl"))?;
    let mut worker = if let Some(root) = args.next() {
        println!("Powered by FUTO Swipe");
        let mut worker = Worker::start(Path::new(&root))?;
        assert!(worker.ready(Duration::from_secs(30))?);
        Some(worker)
    } else {
        None
    };
    let mut words: HashSet<String> =
        include_str!("../../hearthspace-keyboard-engine/data/english.txt")
            .lines()
            .filter(|l| l.split_whitespace().count() == 2)
            .map(|l| l.split_once(' ').unwrap().0.into())
            .collect();
    if let Some(w) = &worker {
        words.extend(w.vocabulary().iter().cloned());
    }
    let panel = Panel::default();
    let cells = panel.cells();
    let key = |name: &str| cells.iter().find(|c| c.key == name).unwrap();
    let q = key("q");
    let height = key("z").y + key("z").h - q.y;
    let mut times = vec![];
    let mut hits = [0; 2];
    let mut known = 0;
    let mut queries = 0;
    for line in BufReader::new(file).lines().skip(2000).take(2000) {
        let record: Record = serde_json::from_str(&line?)?;
        let word = record.word.to_ascii_lowercase();
        known += usize::from(word.len() >= 2 && words.contains(word.as_str()));
        let trace: Vec<_> = record
            .data
            .iter()
            .map(|p| {
                [
                    (q.x + p.x * panel.key_width()).round() as i32,
                    (q.y + p.y * height).round() as i32,
                ]
            })
            .collect();
        queries += usize::from(trace.len() >= 3);
        let now = Instant::now();
        let predictions = swipe::decode(
            &panel,
            &trace,
            "",
            worker.as_mut().map(|w| w as &mut dyn Encoder),
        );
        times.push(now.elapsed());
        if let Some(i) = predictions.iter().position(|w| *w == word) {
            hits[0] += usize::from(i == 0);
            hits[1] += 1;
        }
    }
    if let Some(worker) = worker {
        assert_eq!(worker.queries, queries, "encoder fallback during replay");
    }
    times.sort();
    println!(
        "{} gestures, {known} in dictionary, first/top-three {hits:?}, p50 {:?}, p95 {:?}",
        times.len(),
        times[times.len() / 2],
        times[times.len() * 95 / 100]
    );
    Ok(())
}
