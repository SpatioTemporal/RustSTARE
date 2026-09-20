// Reference fixture generator for RustSTARE.
//
// Standalone: run manually, emits checked-in fixture files that the Rust tests
// read. Deliberately NOT a build dependency and NOT invoked from build.rs.
//
// Build/run via `just fixtures` (see justfile) or:
//   S=../../../STARE
//   g++ -std=c++11 -O2 -D_BOOL_EXISTS -D__unix -o gen_fixtures gen_fixtures.cpp \
//       -I $S/include $S/build/src/libSTARE.a
//
// Link the .a directly as a positional argument; no -l flags are needed (erfa
// is baked in). Do not add -I $S/build/include; it contains no headers.

#include "STARE.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <string>
#include <vector>

// Default constructor installs the non-identity root octahedron rotation via
// defaultConfiguration(). The 3-argument constructor does not, and using it
// would silently change every SID.
STARE stare;

static const double PI = 3.14159265358979323846;

// ---------------------------------------------------------------------------
// Canonical path-space intervals.
//
// A SID carries its own level in the low 5 bits, so covers at mixed levels are
// not directly comparable as integers. Dropping the level field and expanding
// each value to the inclusive span of its descendants yields a representation
// that compares exactly regardless of the level each trixel was emitted at.
// ---------------------------------------------------------------------------

struct Interval {
    uint64_t lo;
    uint64_t hi;
};

static const uint64_t LEVEL_MASK = 31ull;

// Number of descendant path bits below a level-L trixel, in path space.
static uint64_t descendant_bits(uint64_t level) {
    return level >= 27 ? 0ull : 54ull - 2ull * level;
}

static Interval canonical_interval(uint64_t sid) {
    uint64_t level = sid & LEVEL_MASK;
    uint64_t path = sid >> 5;
    uint64_t bits = descendant_bits(level);
    uint64_t mask = bits == 0 ? 0ull : ((1ull << bits) - 1ull);
    Interval iv;
    iv.lo = path & ~mask;
    iv.hi = path | mask;
    return iv;
}

static std::vector<Interval> coalesce(std::vector<Interval> intervals) {
    std::sort(intervals.begin(), intervals.end(),
              [](const Interval &a, const Interval &b) {
                  return a.lo != b.lo ? a.lo < b.lo : a.hi < b.hi;
              });
    std::vector<Interval> out;
    for (size_t i = 0; i < intervals.size(); ++i) {
        if (!out.empty() && intervals[i].lo <= out.back().hi + 1) {
            out.back().hi = std::max(out.back().hi, intervals[i].hi);
        } else {
            out.push_back(intervals[i]);
        }
    }
    return out;
}

// STARE_SpatialIntervals is a flat vector: a singleton trixel is one element;
// a run is a lo followed by a terminator whose low 5 bits are all set.
static std::vector<Interval> decode_cover(const STARE_SpatialIntervals &cover) {
    std::vector<Interval> out;
    size_t i = 0;
    while (i < cover.size()) {
        uint64_t lo_sid = cover[i++];
        if (i < cover.size() && (cover[i] & LEVEL_MASK) == LEVEL_MASK) {
            uint64_t term = cover[i++];
            Interval iv;
            iv.lo = canonical_interval(lo_sid).lo;
            iv.hi = term >> 5; // terminator path bits are already one-filled
            out.push_back(iv);
        } else {
            out.push_back(canonical_interval(lo_sid));
        }
    }
    return coalesce(out);
}

// ---------------------------------------------------------------------------
// Polygon corpus
// ---------------------------------------------------------------------------

struct Vertex {
    double lat;
    double lon;
};

struct Polygon {
    std::string name;
    std::vector<Vertex> vertices;
};

// Regular spherical polygon: guaranteed convex, with winding controlled by the
// direction of travel in bearing.
static Polygon regular_polygon(const std::string &name, double lat_c,
                               double lon_c, double radius_deg, int n,
                               bool counter_clockwise) {
    Polygon p;
    p.name = name;
    double lat1 = lat_c * PI / 180.0;
    double lon1 = lon_c * PI / 180.0;
    double d = radius_deg * PI / 180.0;
    for (int i = 0; i < n; ++i) {
        double frac = static_cast<double>(i) / static_cast<double>(n);
        double bearing = 2.0 * PI * (counter_clockwise ? -frac : frac);
        double lat2 = asin(sin(lat1) * cos(d) + cos(lat1) * sin(d) * cos(bearing));
        double lon2 = lon1 + atan2(sin(bearing) * sin(d) * cos(lat1),
                                   cos(d) - sin(lat1) * sin(lat2));
        Vertex v;
        v.lat = lat2 * 180.0 / PI;
        v.lon = lon2 * 180.0 / PI;
        while (v.lon > 180.0) v.lon -= 360.0;
        while (v.lon < -180.0) v.lon += 360.0;
        p.vertices.push_back(v);
    }
    return p;
}

static std::vector<Polygon> polygon_corpus(bool counter_clockwise) {
    std::vector<Polygon> out;
    out.push_back(regular_polygon("midlat", 30.0, 45.0, 5.0, 6, counter_clockwise));
    out.push_back(regular_polygon("dateline", 0.0, 179.0, 8.0, 5, counter_clockwise));
    out.push_back(regular_polygon("north_polar", 85.0, 0.0, 10.0, 7, counter_clockwise));
    out.push_back(regular_polygon("south_mid", -45.0, -120.0, 12.0, 4, counter_clockwise));
    return out;
}

// ---------------------------------------------------------------------------
// Emitters
// ---------------------------------------------------------------------------

static void emit_points(const char *path) {
    FILE *f = fopen(path, "w");
    if (!f) { fprintf(stderr, "cannot open %s\n", path); exit(1); }

    fprintf(f, "# C++ STARE reference point conversions. Generated by "
               "tools/fixture-gen/gen_fixtures.cpp; do not edit by hand.\n");
    fprintf(f, "# Columns: lat<TAB>lon<TAB>level<TAB>sid<TAB>roundtrip_lat<TAB>roundtrip_lon\n");

    // Global sweep plus poles and dateline.
    std::vector<Vertex> pts;
    for (int i = 0; i < 13; ++i) {
        for (int j = 0; j < 17; ++j) {
            Vertex v;
            v.lat = -84.0 + 14.0 * i;
            v.lon = -180.0 + 21.0 * j;
            pts.push_back(v);
        }
    }
    const double extras[][2] = {
        {90.0, 0.0}, {-90.0, 0.0}, {0.0, 0.0}, {0.0, 180.0}, {0.0, -180.0},
        {89.999999, 179.999999}, {-89.999999, -179.999999},
    };
    for (size_t i = 0; i < sizeof(extras) / sizeof(extras[0]); ++i) {
        Vertex v; v.lat = extras[i][0]; v.lon = extras[i][1];
        pts.push_back(v);
    }

    size_t count = 0;
    for (size_t i = 0; i < pts.size(); ++i) {
        for (int level = 0; level <= 27; ++level) {
            STARE_ArrayIndexSpatialValue sid =
                stare.ValueFromLatLonDegrees(pts[i].lat, pts[i].lon, level);
            LatLonDegrees64 back = stare.LatLonDegreesFromValue(sid);
            fprintf(f, "%.17g\t%.17g\t%d\t%llu\t%.17g\t%.17g\n",
                    pts[i].lat, pts[i].lon, level,
                    static_cast<unsigned long long>(sid), back.lat, back.lon);
            ++count;
        }
    }
    fclose(f);
    fprintf(stderr, "points: %zu rows -> %s\n", count, path);
}

static void emit_hulls(const char *path, bool counter_clockwise,
                       const std::vector<int> &levels) {
    FILE *f = fopen(path, "w");
    if (!f) { fprintf(stderr, "cannot open %s\n", path); exit(1); }

    fprintf(f, "# C++ STARE reference convex hull covers. Generated by "
               "tools/fixture-gen/gen_fixtures.cpp; do not edit by hand.\n");
    fprintf(f, "# STARE::ConvexHull runs with varlen=true, so it returns unsorted\n");
    fprintf(f, "# multi-resolution trixels. Intervals below are canonical path-space\n");
    fprintf(f, "# (sid >> 5, descendant bits zero-filled for lo and one-filled for hi),\n");
    fprintf(f, "# then sorted and coalesced. This matches ConvexHull's boundary-inclusive\n");
    fprintf(f, "# semantics, i.e. Rust convex_boundary, not convex_interior.\n");
    fprintf(f, "# Records: P <name> <nvertices> / V <lat> <lon> / C <name> <level> <nintervals> / R <lo> <hi>\n");

    std::vector<Polygon> polys = polygon_corpus(counter_clockwise);

    for (size_t p = 0; p < polys.size(); ++p) {
        fprintf(f, "P\t%s\t%zu\n", polys[p].name.c_str(), polys[p].vertices.size());
        for (size_t v = 0; v < polys[p].vertices.size(); ++v) {
            fprintf(f, "V\t%.17g\t%.17g\n", polys[p].vertices[v].lat,
                    polys[p].vertices[v].lon);
        }
    }

    for (size_t p = 0; p < polys.size(); ++p) {
        LatLonDegrees64ValueVector pts;
        for (size_t v = 0; v < polys[p].vertices.size(); ++v) {
            pts.push_back(LatLonDegrees64(polys[p].vertices[v].lat,
                                          polys[p].vertices[v].lon));
        }
        for (size_t li = 0; li < levels.size(); ++li) {
            int level = levels[li];
            try {
                STARE_SpatialIntervals cover = stare.ConvexHull(pts, level);
                std::vector<Interval> ivs = decode_cover(cover);
                fprintf(f, "C\t%s\t%d\t%zu\n", polys[p].name.c_str(), level, ivs.size());
                for (size_t k = 0; k < ivs.size(); ++k) {
                    fprintf(f, "R\t%llu\t%llu\n",
                            static_cast<unsigned long long>(ivs[k].lo),
                            static_cast<unsigned long long>(ivs[k].hi));
                }
                fprintf(stderr, "hull %-12s level %2d: %5zu raw -> %5zu intervals\n",
                        polys[p].name.c_str(), level, cover.size(), ivs.size());
            } catch (const SpatialException &e) {
                fprintf(stderr, "hull %-12s level %2d: EXCEPTION %s\n",
                        polys[p].name.c_str(), level, e.what());
                fclose(f);
                exit(1);
            }
        }
    }
    fclose(f);
}

int main(int argc, char *argv[]) {
    const char *outdir = argc > 1 ? argv[1] : "fixtures";
    std::string points = std::string(outdir) + "/points.tsv";
    std::string hulls = std::string(outdir) + "/convex_hulls.tsv";

    emit_points(points.c_str());

    std::vector<int> levels;
    for (int l = 4; l <= 10; ++l) levels.push_back(l);
    emit_hulls(hulls.c_str(), true, levels);

    return 0;
}
