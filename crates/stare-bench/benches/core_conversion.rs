use criterion::{criterion_group, criterion_main, Criterion};
use stare_core::LatLon;
use stare_geometry::ConvexHull;
use stare_geometry::convex_hull_to_sids;

fn bench_point_conversion(c: &mut Criterion) {
    let hull = ConvexHull::new(vec![
        LatLon::new(0.0, 0.0),
        LatLon::new(0.0, 10.0),
        LatLon::new(10.0, 10.0),
        LatLon::new(10.0, 0.0),
    ]);

    let mut group = c.benchmark_group("convex hull to sids");
    for samples in [8usize, 16usize, 32usize] {
        group.bench_with_input(format!("samples={samples}"), &samples, |b, &samples| {
            b.iter(|| {
                let _ = stare_geometry::convex_hull_to_sids_at_level_with_samples(&hull, 12, samples).unwrap();
            });
        });
    }
    group.finish();

    c.bench_function("default convex hull to sids", |b| {
        b.iter(|| {
            let _ = convex_hull_to_sids(&hull).unwrap();
        });
    });
}

criterion_group!(benches, bench_point_conversion);
criterion_main!(benches);
