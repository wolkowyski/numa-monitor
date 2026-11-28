#![allow(dead_code)]

mod cpu;
mod model;
mod provider;

fn main() {
    println!("Monitor NUMA {}", env!("CARGO_PKG_VERSION"));
}
