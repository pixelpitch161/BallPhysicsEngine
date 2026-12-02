// Hashes: the same functions as `path.rs`, so a test ray makes the same random choices on both.

fn pcg(x: u32) -> u32 {
    let state = x * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A number in 0 .. 1 from three keys (24 bits).
fn rand3(a: u32, b: u32, c: u32) -> f32 {
    let h = pcg(a ^ pcg(b + pcg(c)));
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

const SALT_CHOICE: u32 = 1u;
const SALT_LANE: u32 = 2u;
const SALT_TILT_A: u32 = 3u;
const SALT_TILT_B: u32 = 4u;
const SALT_SCATTER_DIR: u32 = 5u;
const SALT_FLIGHT: u32 = 6u;
const SALT_ROULETTE: u32 = 7u;
const SALT_SPAWN: u32 = 9u;
const SALT_SPAWN_AT: u32 = 10u;

const PI: f32 = 3.14159265358979;
const TAU: f32 = 6.28318530717959;
