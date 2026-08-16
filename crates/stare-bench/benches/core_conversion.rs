use criterion::{criterion_group, criterion_main, Criterion};
use stare_core::{from_latlon_to_sid, sid_to_latlon};

fn bench_point_conversion(c: &mut Criterion) {
    c.bench_function("latlon_to_sid", |b| {
        b.iter(|| from_latlon_to_sid(30.0, 45.0, 12).unwrap())
    });
    c.bench_function("sid_to_latlon", |b| {
        let sid = from_latlon_to_sid(30.0, 45.0, 12).unwrap();
        b.iter(|| sid_to_latlon(sid).unwrap())
    });
}

criterion_group!(benches, bench_point_conversion);
criterion_main!(benches);
