#[allow(dead_code)]
#[path = "../src/logscan.rs"]
mod logscan;

use std::{
    hint::black_box,
    time::{Duration, Instant},
};

// Оригінальний алгоритм з брифінгу для порівняння.
fn before(fragments: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();
    for f in fragments.clone() {
        let up = f.clone().to_uppercase();
        result.push(up.clone());
    }
    result
}

fn measure(f: fn(Vec<String>) -> Vec<String>, fixture: &[String]) -> Duration {
    let input = fixture.to_vec(); // Підготовка однакова, поза вимірюванням.
    let start = Instant::now();
    let output = black_box(f(black_box(input)));
    let elapsed = start.elapsed();
    assert_eq!(output.len(), fixture.len());
    elapsed
}

fn main() {
    let fixture: Vec<_> = (0..50_000)
        .map(|i| format!("sector-a4-hotel :: fragment-{i} :: 50.4501N 30.5234E"))
        .collect();
    assert_eq!(
        before(fixture.clone()),
        logscan::decode_all(fixture.clone())
    );
    let mut old = Vec::new();
    let mut new = Vec::new();
    for i in 0..11 {
        if i % 2 == 0 {
            old.push(measure(before, &fixture));
            new.push(measure(logscan::decode_all, &fixture));
        } else {
            new.push(measure(logscan::decode_all, &fixture));
            old.push(measure(before, &fixture));
        }
    }
    old.sort();
    new.sort();
    println!("50 000 fragments; 11 runs; median; input preparation excluded");
    println!(
        "before: {:?}; after: {:?}; ratio: {:.2}x",
        old[5],
        new[5],
        old[5].as_secs_f64() / new[5].as_secs_f64()
    );
}
