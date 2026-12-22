//! `attos-realtime` — realtime contract validation for the Atto OS.
//!
//! A realtime *contract* declares the timing shape of an actor or task:
//! its period, relative deadline and execution budget. The validator
//! checks structural bounds and the WCET-vs-period relation, and is
//! **fail-closed**: a contract missing any bound is invalid, never
//! defaulted or wrapped.
//!
//! Conventions shared with the rest of the fleet:
//! - reject, do not wrap — bad bounds are `Err`, never clamped silently;
//! - a pass claim needs an executed check, not an absent one.

/// The declared timing shape of a realtime participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contract {
    /// Period, in ticks. Must be nonzero.
    pub period: u64,
    /// Relative deadline after release, in ticks.
    pub deadline: u64,
    /// Execution budget per activation, in ticks (the declared WCET).
    pub budget: u64,
}

/// Why a contract was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractError {
    /// Period is zero — nothing can be scheduled on it.
    ZeroPeriod,
    /// Deadline exceeds the period — the task could still be running
    /// when its next release arrives.
    DeadlineAfterPeriod,
    /// Budget exceeds the period — the activation cannot finish inside
    /// one period, no matter the scheduler.
    BudgetAfterPeriod,
    /// Zero budget with a nonzero period is degenerate: an activation
    /// that does nothing. Rejected so it must be declared intentionally.
    ZeroBudget,
}

/// Validate a contract against the structural bounds.
///
/// Rules:
/// - `period >= 1`
/// - `deadline <= period`
/// - `budget <= period`
/// - `budget >= 1`
pub fn validate(c: &Contract) -> Result<(), ContractError> {
    if c.period == 0 {
        return Err(ContractError::ZeroPeriod);
    }
    if c.deadline > c.period {
        return Err(ContractError::DeadlineAfterPeriod);
    }
    if c.budget == 0 {
        return Err(ContractError::ZeroBudget);
    }
    if c.budget > c.period {
        return Err(ContractError::BudgetAfterPeriod);
    }
    Ok(())
}

/// A registry of validated contracts keyed by participant id.
///
/// Only contracts that pass [`validate`] enter the registry; a failed
/// admission is reported with its error and never stored.
#[derive(Debug)]
pub struct ContractRegistry {
    entries: Vec<(u32, Contract)>,
    max_entries: usize,
}

/// Admission outcome for [`ContractRegistry::register`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Registered {
    /// The contract passed validation and was stored.
    Ok,
    /// The contract failed validation; the error is why.
    Invalid(ContractError),
    /// The registry is at capacity.
    Full,
    /// A contract with this participant id already exists.
    Duplicate,
}

impl ContractRegistry {
    /// An empty registry holding at most `max_entries` contracts.
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries,
        }
    }

    /// Number of registered contracts.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Look up a contract by participant id.
    pub fn get(&self, id: u32) -> Option<&Contract> {
        self.entries
            .iter()
            .find(|(pid, _)| *pid == id)
            .map(|(_, c)| c)
    }

    /// Validate and store a contract for `id`.
    pub fn register(&mut self, id: u32, c: Contract) -> Registered {
        if self.entries.len() >= self.max_entries {
            return Registered::Full;
        }
        if self.get(id).is_some() {
            return Registered::Duplicate;
        }
        match validate(&c) {
            Ok(()) => {
                self.entries.push((id, c));
                Registered::Ok
            }
            Err(e) => Registered::Invalid(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Contract {
        Contract {
            period: 100,
            deadline: 100,
            budget: 20,
        }
    }

    #[test]
    fn valid_contract_passes() {
        assert_eq!(validate(&good()), Ok(()));

        // Boundary: deadline == period and budget == period are allowed.
        let edge = Contract {
            period: 10,
            deadline: 10,
            budget: 10,
        };
        assert_eq!(validate(&edge), Ok(()));
    }

    #[test]
    fn deadline_after_period_fails() {
        let c = Contract {
            period: 10,
            deadline: 11,
            budget: 5,
        };
        assert_eq!(validate(&c), Err(ContractError::DeadlineAfterPeriod));
    }

    #[test]
    fn missing_or_degenerate_bounds_fail_closed() {
        // Zero period: nothing is scheduled on it.
        let zero_period = Contract {
            period: 0,
            deadline: 0,
            budget: 0,
        };
        assert_eq!(validate(&zero_period), Err(ContractError::ZeroPeriod));

        // Zero budget must be declared, not defaulted.
        let zero_budget = Contract {
            period: 10,
            deadline: 5,
            budget: 0,
        };
        assert_eq!(validate(&zero_budget), Err(ContractError::ZeroBudget));

        // Budget longer than the period can never finish in one period.
        let long = Contract {
            period: 10,
            deadline: 10,
            budget: 11,
        };
        assert_eq!(validate(&long), Err(ContractError::BudgetAfterPeriod));
    }

    #[test]
    fn registry_stores_only_valid_contracts() {
        let mut reg = ContractRegistry::new(4);
        assert!(reg.is_empty());

        assert_eq!(reg.register(1, good()), Registered::Ok);
        assert_eq!(
            reg.register(2, Contract { period: 5, deadline: 6, budget: 1 }),
            Registered::Invalid(ContractError::DeadlineAfterPeriod)
        );

        assert_eq!(reg.len(), 1);
        assert_eq!(reg.get(1), Some(&good()));
        assert_eq!(reg.get(2), None);

        // Duplicate ids are rejected, capacity is enforced.
        assert_eq!(reg.register(1, good()), Registered::Duplicate);
        let mut tiny = ContractRegistry::new(1);
        tiny.register(1, good());
        assert_eq!(tiny.register(2, good()), Registered::Full);
    }
}