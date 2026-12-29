//! Integration: realtime contracts against attos-scheduler's task
//! model.
//!
//! A `Contract` declares `{period, deadline, budget}`; a scheduler
//! `Task` is `{wcet, period, deadline}`. The budget *is* the WCET,
//! so a validated contract converts field-for-field, and a single
//! converted task's response time is exactly its budget.

use attos_realtime::{validate, Contract, ContractError, ContractRegistry, Registered};
use attos_scheduler::{response_time, Task};

fn to_task(c: &Contract) -> Task {
    Task {
        wcet: c.budget,
        period: c.period,
        deadline: c.deadline,
    }
}

#[test]
fn validated_contracts_convert_field_for_field() {
    for c in [
        Contract { period: 10, deadline: 10, budget: 2 },
        Contract { period: 20, deadline: 15, budget: 3 },
        Contract { period: 1, deadline: 1, budget: 1 },
    ] {
        validate(&c).unwrap();
        let task = to_task(&c);
        assert_eq!(task.wcet, c.budget);
        assert_eq!(task.period, c.period);
        assert_eq!(task.deadline, c.deadline);
    }
}

#[test]
fn invalid_contracts_are_rejected_with_the_right_reason() {
    assert_eq!(
        validate(&Contract { period: 0, deadline: 0, budget: 1 }),
        Err(ContractError::ZeroPeriod)
    );
    assert_eq!(
        validate(&Contract { period: 10, deadline: 11, budget: 1 }),
        Err(ContractError::DeadlineAfterPeriod)
    );
    assert_eq!(
        validate(&Contract { period: 10, deadline: 10, budget: 0 }),
        Err(ContractError::ZeroBudget)
    );
    assert_eq!(
        validate(&Contract { period: 10, deadline: 10, budget: 11 }),
        Err(ContractError::BudgetAfterPeriod)
    );
}

#[test]
fn single_task_response_time_is_its_budget() {
    let c = Contract { period: 10, deadline: 10, budget: 2 };
    assert_eq!(response_time(&[to_task(&c)], 0), Some(2));
}

#[test]
fn converted_task_set_meets_deadlines() {
    let contracts = [
        Contract { period: 10, deadline: 10, budget: 2 },
        Contract { period: 20, deadline: 20, budget: 3 },
    ];
    let tasks: Vec<Task> = contracts.iter().map(to_task).collect();
    for (i, c) in contracts.iter().enumerate() {
        let r = response_time(&tasks, i).expect("schedulable task set");
        assert!(r <= c.deadline, "response {r} exceeds deadline {}", c.deadline);
    }
}

#[test]
fn registry_only_stores_validated_contracts() {
    let mut registry = ContractRegistry::new(4);
    let good = Contract { period: 10, deadline: 10, budget: 2 };
    assert_eq!(registry.register(1, good), Registered::Ok);
    assert_eq!(registry.get(1), Some(&good));
    assert_eq!(
        registry.register(2, Contract { period: 0, deadline: 0, budget: 1 }),
        Registered::Invalid(ContractError::ZeroPeriod)
    );
    assert_eq!(registry.get(2), None);
}
