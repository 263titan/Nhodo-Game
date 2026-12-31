//! Portable domain and simulation foundations for Nhodo.
//! Rendering, browser APIs and UI concerns deliberately live outside this crate.

pub mod game;
pub mod nhodo_round;
pub mod protocol;
pub mod rules;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
pub use game::{
    GameAction, GameError, GameEvent, GameSession, Pebble, PebbleGroup, Player, PlayerId,
    SessionStatus, TurnOutcome, TurnPhase, TurnSnapshot,
};
pub use nhodo_round::{
    FoulReason, NhodoRound, RoundAction, RoundError, RoundEvent, RoundPhase, RoundSnapshot, Vana,
    VanaLocation,
};
pub use protocol::{
    AuthoritativeCommand, AuthoritativeUpdate, ENGINE_VERSION, MatchAuthority, PlayerResult,
    REPLAY_FORMAT_VERSION, ReplayEnvelope, ReplayError, SessionSummary,
};
pub use rules::{RemainingStonePolicy, RulesProfile};

use core::ops::{Add, AddAssign, Mul, Sub};

/// Two-dimensional vector in game-world units.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }
    pub fn normalized(self) -> Self {
        let length = self.length();
        if length > f32::EPSILON {
            self * (1.0 / length)
        } else {
            Self::ZERO
        }
    }
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y
    }
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl AddAssign for Vec2 {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}
impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

/// Stable identifier for a pebble in the simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StoneId(pub u32);

/// A movable pebble (vana) on the ground plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stone {
    pub id: StoneId,
    pub position: Vec2,
    pub velocity: Vec2,
    pub radius: f32,
    pub is_active: bool,
}

impl Stone {
    pub fn new(id: StoneId, position: Vec2, radius: f32) -> Self {
        Self {
            id,
            position,
            velocity: Vec2::ZERO,
            radius: radius.max(0.001),
            is_active: true,
        }
    }
}

/// Simulation tuning in game-world units and seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicsConfig {
    pub fixed_dt: f32,
    pub linear_damping: f32,
    pub restitution: f32,
    pub max_substeps: u32,
    pub bounds: Option<ArenaBounds>,
    pub pit: Option<Pit>,
}

/// Axis-aligned playable ground-plane boundary. Pebble centres remain inside radius-adjusted bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaBounds {
    pub min: Vec2,
    pub max: Vec2,
}

/// Circular shallow-hole capture zone for the Nhodo ground plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pit {
    pub center: Vec2,
    pub radius: f32,
}

impl Pit {
    fn is_valid(self) -> bool {
        self.center.x.is_finite()
            && self.center.y.is_finite()
            && self.radius.is_finite()
            && self.radius > 0.0
    }
}

impl ArenaBounds {
    fn is_valid(self) -> bool {
        self.min.x.is_finite()
            && self.min.y.is_finite()
            && self.max.x.is_finite()
            && self.max.y.is_finite()
            && self.min.x < self.max.x
            && self.min.y < self.max.y
    }
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            fixed_dt: 1.0 / 120.0,
            linear_damping: 2.8,
            restitution: 0.42,
            max_substeps: 16,
            bounds: Some(ArenaBounds {
                min: Vec2::new(-5.0, -5.0),
                max: Vec2::new(5.0, 5.0),
            }),
            pit: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepReport {
    pub steps: u32,
    pub simulated_seconds: f32,
    pub dropped_seconds: f32,
}

/// Renderer-independent 2D pebble simulation with bounded fixed-step updates.
#[derive(Debug, Clone)]
pub struct Simulation {
    stones: Vec<Stone>,
    config: PhysicsConfig,
    accumulator: f32,
}

impl Simulation {
    pub fn new(config: PhysicsConfig) -> Self {
        let config = PhysicsConfig {
            fixed_dt: if config.fixed_dt.is_finite() {
                config.fixed_dt.max(0.001)
            } else {
                1.0 / 120.0
            },
            linear_damping: if config.linear_damping.is_finite() {
                config.linear_damping.max(0.0)
            } else {
                2.8
            },
            restitution: if config.restitution.is_finite() {
                config.restitution.clamp(0.0, 1.0)
            } else {
                0.42
            },
            max_substeps: config.max_substeps.max(1),
            bounds: config.bounds.filter(|bounds| bounds.is_valid()),
            pit: config.pit.filter(|pit| pit.is_valid()),
        };
        Self {
            stones: Vec::new(),
            config,
            accumulator: 0.0,
        }
    }

    pub fn stones(&self) -> &[Stone] {
        &self.stones
    }
    pub fn add_stone(&mut self, stone: Stone) {
        let _ = self.try_add_stone(stone);
    }

    /// Adds a finite, uniquely identified stone. Invalid or duplicate stones are rejected.
    pub fn try_add_stone(&mut self, mut stone: Stone) -> bool {
        if !stone.position.x.is_finite()
            || !stone.position.y.is_finite()
            || !stone.velocity.x.is_finite()
            || !stone.velocity.y.is_finite()
            || !stone.radius.is_finite()
            || stone.radius <= 0.0
            || self.stones.iter().any(|existing| existing.id == stone.id)
        {
            return false;
        }
        stone.radius = stone.radius.max(0.001);
        self.stones.push(stone);
        true
    }

    /// Applies a swipe-derived velocity impulse to an active stone.
    pub fn apply_impulse(&mut self, id: StoneId, impulse: Vec2) -> bool {
        if !impulse.x.is_finite() || !impulse.y.is_finite() {
            return false;
        }
        if let Some(stone) = self.stones.iter_mut().find(|s| s.id == id && s.is_active) {
            stone.velocity += impulse;
            true
        } else {
            false
        }
    }

    /// Advances elapsed time at a fixed rate; excess catch-up time is reported.
    pub fn advance(&mut self, elapsed_seconds: f32) -> StepReport {
        let elapsed = if elapsed_seconds.is_finite() {
            elapsed_seconds.max(0.0)
        } else {
            0.0
        };
        self.accumulator += elapsed;
        let mut steps = 0;
        while self.accumulator >= self.config.fixed_dt && steps < self.config.max_substeps {
            self.fixed_update(self.config.fixed_dt);
            self.accumulator -= self.config.fixed_dt;
            steps += 1;
        }
        let mut dropped_seconds = 0.0;
        if self.accumulator >= self.config.fixed_dt {
            let retained = self.accumulator % self.config.fixed_dt;
            dropped_seconds = self.accumulator - retained;
            self.accumulator = retained;
        }
        StepReport {
            steps,
            simulated_seconds: steps as f32 * self.config.fixed_dt,
            dropped_seconds,
        }
    }

    fn fixed_update(&mut self, dt: f32) {
        // Adaptive microsteps limit travel per collision solve to reduce fast-pebble tunnelling.
        let max_speed = self
            .stones
            .iter()
            .filter(|stone| stone.is_active)
            .map(|stone| stone.velocity.length())
            .fold(0.0_f32, f32::max);
        let min_diameter = self
            .stones
            .iter()
            .filter(|stone| stone.is_active)
            .map(|stone| stone.radius * 2.0)
            .fold(f32::INFINITY, f32::min);
        let safe_distance = if min_diameter.is_finite() {
            (min_diameter * 0.45).max(0.005)
        } else {
            1.0
        };
        let microsteps = ((max_speed * dt / safe_distance).ceil() as u32).clamp(1, 64);
        let micro_dt = dt / microsteps as f32;
        let damping = (-self.config.linear_damping * micro_dt).exp();
        let config = self.config;
        for _ in 0..microsteps {
            self.integrate_microstep(micro_dt, damping, config);
        }
    }

    fn integrate_microstep(&mut self, dt: f32, damping: f32, config: PhysicsConfig) {
        for stone in &mut self.stones {
            if stone.is_active {
                stone.position += stone.velocity * dt;
                Self::resolve_boundary(config, stone);
                Self::resolve_pit(config, stone);
                stone.velocity = stone.velocity * damping;
                if stone.velocity.length_squared() < 1.0e-6 {
                    stone.velocity = Vec2::ZERO;
                }
            }
        }
        self.solve_collisions();
    }

    fn resolve_pit(config: PhysicsConfig, stone: &mut Stone) {
        let Some(pit) = config.pit else {
            return;
        };
        let offset = stone.position - pit.center;
        let capture_radius = (pit.radius - stone.radius).max(0.0);
        if offset.length_squared() <= capture_radius * capture_radius {
            // A captured pebble is retained in the simulation ledger but no longer participates in motion.
            stone.is_active = false;
            stone.velocity = Vec2::ZERO;
        }
    }

    fn resolve_boundary(config: PhysicsConfig, stone: &mut Stone) {
        let Some(bounds) = config.bounds else {
            return;
        };
        let min_x = bounds.min.x + stone.radius;
        let max_x = bounds.max.x - stone.radius;
        let min_y = bounds.min.y + stone.radius;
        let max_y = bounds.max.y - stone.radius;
        if min_x > max_x {
            stone.position.x = (bounds.min.x + bounds.max.x) * 0.5;
            stone.velocity.x = 0.0;
        }
        if min_y > max_y {
            stone.position.y = (bounds.min.y + bounds.max.y) * 0.5;
            stone.velocity.y = 0.0;
        }
        if min_x <= max_x && stone.position.x < min_x {
            stone.position.x = min_x;
            if stone.velocity.x < 0.0 {
                stone.velocity.x = -stone.velocity.x * config.restitution;
            }
        }
        if min_x <= max_x && stone.position.x > max_x {
            stone.position.x = max_x;
            if stone.velocity.x > 0.0 {
                stone.velocity.x = -stone.velocity.x * config.restitution;
            }
        }
        if min_y <= max_y && stone.position.y < min_y {
            stone.position.y = min_y;
            if stone.velocity.y < 0.0 {
                stone.velocity.y = -stone.velocity.y * config.restitution;
            }
        }
        if min_y <= max_y && stone.position.y > max_y {
            stone.position.y = max_y;
            if stone.velocity.y > 0.0 {
                stone.velocity.y = -stone.velocity.y * config.restitution;
            }
        }
    }

    fn solve_collisions(&mut self) {
        for i in 0..self.stones.len() {
            for j in (i + 1)..self.stones.len() {
                let (left, right) = self.stones.split_at_mut(j);
                let a = &mut left[i];
                let b = &mut right[0];
                if !a.is_active || !b.is_active {
                    continue;
                }
                let delta = b.position - a.position;
                let min_distance = a.radius + b.radius;
                let distance_sq = delta.length_squared();
                if distance_sq >= min_distance * min_distance {
                    continue;
                }
                let distance = distance_sq.sqrt();
                let normal = if distance > f32::EPSILON {
                    delta * (1.0 / distance)
                } else {
                    Vec2::new(1.0, 0.0)
                };
                let correction = normal * ((min_distance - distance) * 0.5);
                a.position = a.position - correction;
                b.position += correction;
                let closing_speed = (b.velocity - a.velocity).dot(normal);
                if closing_speed < 0.0 {
                    let impulse = normal * (-(1.0 + self.config.restitution) * closing_speed * 0.5);
                    a.velocity = a.velocity - impulse;
                    b.velocity += impulse;
                }
            }
        }
    }
}

impl Default for Simulation {
    fn default() -> Self {
        Self::new(PhysicsConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_vector_normalization_is_safe() {
        assert_eq!(Vec2::ZERO.normalized(), Vec2::ZERO);
    }

    #[test]
    fn sixty_hz_frame_advances_two_120_hz_ticks() {
        let mut sim = Simulation::default();
        assert_eq!(sim.advance(1.0 / 60.0).steps, 2);
    }

    #[test]
    fn swipe_impulse_moves_stone() {
        let mut sim = Simulation::default();
        let id = StoneId(1);
        sim.add_stone(Stone::new(id, Vec2::ZERO, 0.1));
        assert!(sim.apply_impulse(id, Vec2::new(1.0, 0.0)));
        sim.advance(1.0 / 30.0);
        assert!(sim.stones()[0].position.x > 0.0);
    }

    #[test]
    fn overlapping_stones_are_separated() {
        let mut sim = Simulation::default();
        sim.add_stone(Stone::new(StoneId(1), Vec2::ZERO, 0.5));
        sim.add_stone(Stone::new(StoneId(2), Vec2::new(0.5, 0.0), 0.5));
        sim.advance(1.0 / 120.0);
        let distance = (sim.stones()[1].position - sim.stones()[0].position).length();
        assert!(distance >= 0.999);
    }

    #[test]
    fn arena_bounds_contain_and_bounce_fast_pebbles() {
        let mut sim = Simulation::new(PhysicsConfig {
            fixed_dt: 1.0 / 120.0,
            linear_damping: 0.0,
            restitution: 1.0,
            max_substeps: 16,
            bounds: Some(ArenaBounds {
                min: Vec2::new(-1.0, -1.0),
                max: Vec2::new(1.0, 1.0),
            }),
            pit: None,
        });
        sim.add_stone(Stone {
            id: StoneId(1),
            position: Vec2::new(0.0, 0.0),
            velocity: Vec2::new(200.0, 0.0),
            radius: 0.1,
            is_active: true,
        });
        sim.advance(1.0 / 120.0);
        assert!(sim.stones()[0].position.x <= 0.9001);
        assert!(sim.stones()[0].velocity.x < 0.0);
    }

    #[test]
    fn pit_captures_a_pebble_without_removing_its_identity() {
        let mut sim = Simulation::new(PhysicsConfig {
            fixed_dt: 1.0 / 120.0,
            linear_damping: 0.0,
            restitution: 0.4,
            max_substeps: 16,
            bounds: None,
            pit: Some(Pit {
                center: Vec2::ZERO,
                radius: 0.25,
            }),
        });
        sim.add_stone(Stone::new(StoneId(44), Vec2::new(-0.5, 0.0), 0.05));
        sim.apply_impulse(StoneId(44), Vec2::new(40.0, 0.0));
        for _ in 0..12 {
            sim.advance(1.0 / 120.0);
        }
        assert_eq!(sim.stones()[0].id, StoneId(44));
        assert!(!sim.stones()[0].is_active);
        assert_eq!(sim.stones()[0].velocity, Vec2::ZERO);
    }

    #[test]
    fn duplicate_ids_and_non_finite_stones_are_rejected() {
        let mut sim = Simulation::default();
        assert!(sim.try_add_stone(Stone::new(StoneId(3), Vec2::ZERO, 0.1)));
        assert!(!sim.try_add_stone(Stone::new(StoneId(3), Vec2::new(1.0, 0.0), 0.1)));
        assert!(!sim.try_add_stone(Stone {
            id: StoneId(4),
            position: Vec2::new(f32::NAN, 0.0),
            velocity: Vec2::ZERO,
            radius: 0.1,
            is_active: true
        }));
        assert_eq!(sim.stones().len(), 1);
    }

    #[test]
    fn non_finite_impulses_are_rejected() {
        let mut sim = Simulation::default();
        sim.add_stone(Stone::new(StoneId(1), Vec2::ZERO, 0.1));
        assert!(!sim.apply_impulse(StoneId(1), Vec2::new(f32::NAN, 0.0)));
        assert_eq!(sim.stones()[0].velocity, Vec2::ZERO);
    }

    #[test]
    fn nan_elapsed_time_is_ignored() {
        let mut sim = Simulation::default();
        assert_eq!(sim.advance(f32::NAN).steps, 0);
    }
}
