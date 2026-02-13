use bevy_ecs::prelude::Resource;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;

/// Deterministic RNG resource for simulation
/// MUST be accessed through this resource only - no ThreadRng, no OsRng, no rand::random()
#[derive(Resource)]
pub struct SimRng {
    pub rng: ChaCha8Rng,
}

impl SimRng {
    /// Create a new seeded RNG from a u64 seed
    pub fn new(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }
}
