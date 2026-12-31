//! Configurable cultural rules profiles. Profiles are explicit data, not universal claims.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemainingStonePolicy {
    /// The number left in the play area must match exactly.
    Exact(u32),
    /// At least this many stones must remain.
    AtLeast(u32),
    /// No remaining-count condition is applied.
    Unrestricted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesProfile {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub starting_stones: u32,
    /// Minimum stones that must be swept during each successful turn.
    pub minimum_sweep: u32,
    /// Stage-specific sweep targets. The last target repeats for later stages.
    pub stage_targets: Vec<u32>,
    pub remaining_policy: RemainingStonePolicy,
    pub require_striker_catch: bool,
    /// Optional number of successful stages required to complete a session.
    pub max_stages: Option<u32>,
}

impl RulesProfile {
    pub fn validate(&self) -> Result<(), ProfileError> {
        if self.id.trim().is_empty() {
            return Err(ProfileError::EmptyId);
        }
        if self.display_name.trim().is_empty() {
            return Err(ProfileError::EmptyName);
        }
        if self.starting_stones == 0 {
            return Err(ProfileError::ZeroStartingStones);
        }
        if self.stage_targets.is_empty() {
            return Err(ProfileError::MissingStageTargets);
        }
        if self
            .stage_targets
            .iter()
            .any(|target| *target == 0 || *target > self.starting_stones)
        {
            return Err(ProfileError::InvalidStageTarget);
        }
        if self.minimum_sweep > self.starting_stones {
            return Err(ProfileError::InvalidMinimumSweep);
        }
        if self.max_stages == Some(0) {
            return Err(ProfileError::InvalidStageLimit);
        }
        Ok(())
    }

    pub fn target_for_stage(&self, stage: u32) -> u32 {
        let index = stage.saturating_sub(1) as usize;
        self.stage_targets
            .get(index)
            .copied()
            .or_else(|| self.stage_targets.last().copied())
            .unwrap_or(self.minimum_sweep)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileError {
    EmptyId,
    EmptyName,
    ZeroStartingStones,
    MissingStageTargets,
    InvalidStageTarget,
    InvalidMinimumSweep,
    InvalidStageLimit,
}

/// An intentionally labelled example profile for tests and development.
/// It is not presented as the definitive or universal Nhodo ruleset.
pub fn development_profile() -> RulesProfile {
    RulesProfile {
        id: "development-example".into(),
        display_name: "Development example".into(),
        description: "A configurable test profile; confirm local rules with cultural contributors before release.".into(),
        starting_stones: 12,
        minimum_sweep: 1,
        stage_targets: vec![1, 2, 3],
        remaining_policy: RemainingStonePolicy::Unrestricted,
        require_striker_catch: true,
        max_stages: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_target_repeats_last_configured_target() {
        let profile = development_profile();
        assert_eq!(profile.target_for_stage(1), 1);
        assert_eq!(profile.target_for_stage(3), 3);
        assert_eq!(profile.target_for_stage(8), 3);
    }

    #[test]
    fn rejects_targets_larger_than_starting_set() {
        let mut profile = development_profile();
        profile.stage_targets = vec![13];
        assert_eq!(profile.validate(), Err(ProfileError::InvalidStageTarget));
    }
}
