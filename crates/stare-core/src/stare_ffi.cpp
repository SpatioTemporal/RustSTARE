#include "STARE.h"

extern "C" uint64_t stare_value_from_latlon_deg(double lat_deg, double lon_deg, int level) {
    STARE stare;
    return static_cast<uint64_t>(stare.ValueFromLatLonDegrees(lat_deg, lon_deg, level));
}

extern "C" void stare_latlon_from_value(uint64_t sid, double* lat_out, double* lon_out) {
    STARE stare;
    LatLonDegrees64 ll = stare.LatLonDegreesFromValue(sid);
    *lat_out = ll.lat;
    *lon_out = ll.lon;
}
