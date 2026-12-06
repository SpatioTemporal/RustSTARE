use stare_bench::{measure, Config};
use stare_core::{from_latlon_to_sid, sid_to_latlon};
use std::hint::black_box;

fn main() {
    let config = Config::default();
    println!(
        "{}",
        measure("latlon_to_sid", config, || {
            from_latlon_to_sid(black_box(30.0), black_box(45.0), black_box(12)).unwrap()
        })
    );
    let sid = from_latlon_to_sid(30.0, 45.0, 12).unwrap();
    println!(
        "{}",
        measure("sid_to_latlon", config, || {
            sid_to_latlon(black_box(sid)).unwrap()
        })
    );
}
