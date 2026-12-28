/// Proves that a worker's private GPS location `(worker_lat, worker_lng)` was
/// within `max_dist_sq` (squared distance in micro-degrees) of a task's public
/// geofence center `(center_lat, center_lng)`, and that the private `captured_at`
/// timestamp lies within `[window_start, window_end]`.
///
/// Coordinates are encoded as unsigned micro-degrees with a positive offset so
/// all arithmetic stays non-negative:
/// - `lat_u = round((lat + 90.0) * 1_000_000)`  (range: 0 ..= 180_000_000)
/// - `lng_u = round((lng + 180.0) * 1_000_000)` (range: 0 ..= 360_000_000)
fn abs_diff(a: u64, b: u64) -> u128 {
    if a >= b {
        (a - b) as u128
    } else {
        (b - a) as u128
    }
}

fn main(
    // Private worker inputs (never published on-chain or on IPFS)
    worker_lat: u64,
    worker_lng: u64,
    captured_at: u64,
    // Public task geofence inputs
    center_lat: pub u64,
    center_lng: pub u64,
    max_dist_sq: pub u128,
    window_start: pub u64,
    window_end: pub u64,
) {
    // Bound coordinates to valid Earth ranges (micro-degrees with offset)
    assert(worker_lat <= 180_000_000, "worker_lat out of range");
    assert(worker_lng <= 360_000_000, "worker_lng out of range");
    assert(center_lat <= 180_000_000, "center_lat out of range");
    assert(center_lng <= 360_000_000, "center_lng out of range");

    // Verify worker is within the geofence radius
    let d_lat = abs_diff(worker_lat, center_lat);
    let d_lng = abs_diff(worker_lng, center_lng);
    let dist_sq = d_lat * d_lat + d_lng * d_lng;
    assert(dist_sq <= max_dist_sq, "worker outside task geofence");

    // Verify capture timestamp is within the valid task window
    assert(window_start <= window_end, "invalid time window");
    assert(captured_at >= window_start, "proof captured before window");
    assert(captured_at <= window_end, "proof captured after window");
}

#[test]
fn test_inside_geofence_passes() {
    // Center: Lagos (6.5244, 3.3792) -> offset micro-degrees
    let center_lat: u64 = 96_524_400;
    let center_lng: u64 = 183_379_200;
    // Worker ~110m away (0.001 deg)
    let worker_lat: u64 = 96_525_400;
    let worker_lng: u64 = 183_379_200;
    // ~250m radius ~= 0.00225 deg -> 2250^2 = 5_062_500
    let max_dist_sq: u128 = 5_062_500;
    main(
        worker_lat,
        worker_lng,
        1_700_001_000,
        center_lat,
        center_lng,
        max_dist_sq,
        1_700_000_000,
        1_700_003_600,
    );
}

#[test(should_fail)]
fn test_outside_geofence_fails() {
    let center_lat: u64 = 96_524_400;
    let center_lng: u64 = 183_379_200;
    // Worker ~1.1km away (0.01 deg)
    let worker_lat: u64 = 96_534_400;
    let worker_lng: u64 = 183_379_200;
    let max_dist_sq: u128 = 5_062_500;
    main(
        worker_lat,
        worker_lng,
        1_700_001_000,
        center_lat,
        center_lng,
        max_dist_sq,
        1_700_000_000,
        1_700_003_600,
    );
}

#[test(should_fail)]
fn test_outside_time_window_fails() {
    let center_lat: u64 = 96_524_400;
    let center_lng: u64 = 183_379_200;
    let max_dist_sq: u128 = 5_062_500;
    main(
        center_lat,
        center_lng,
        1_700_009_000, // after window_end
        center_lat,
        center_lng,
        max_dist_sq,
        1_700_000_000,
        1_700_003_600,
    );
}
