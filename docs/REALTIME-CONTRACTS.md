# Realtime Contracts in attos-realtime

A **realtime contract** is the declared timing shape of a participant —
actor or task — in the Atto OS: how often it releases (`period`), how
long it may take before its result is stale (`deadline`), and how much
execution it declares per activation (`budget`).

`attos-realtime` validates these contracts and keeps only the valid ones
in a `ContractRegistry`. The design is **fail-closed**: anything missing
or degenerate is rejected with an explicit error, never defaulted.

## The bounds

`validate` enforces, in order:

1. `period >= 1` — otherwise `ZeroPeriod`; nothing schedules on a
   zero period.
2. `deadline <= period` — otherwise `DeadlineAfterPeriod`; a deadline
   past the period means the next release arrives before the current
   activation is stale.
3. `budget >= 1` — otherwise `ZeroBudget`; a no-op activation must be
   declared, not implied by omission.
4. `budget <= period` — otherwise `BudgetAfterPeriod`; an activation
   declared longer than one period cannot finish inside it, regardless
   of scheduler.

Boundary cases (`deadline == period`, `budget == period`) are allowed and
tested — the bounds are inclusive.

## The registry

`ContractRegistry::register` validates *before* storing. Outcomes are
explicit:

- `Registered::Ok` — validated and stored;
- `Registered::Invalid(err)` — failed validation, nothing stored;
- `Registered::Duplicate` — the participant id already exists;
- `Registered::Full` — the fixed capacity is reached.

A failed admission leaves the registry untouched. Lookup by id returns
`Option<&Contract>`, so a missing or rejected contract is indistinguishable
from one never offered — both are simply absent.

## Relation to the scheduler repo

`attos-scheduler` decides *whether* a task set is schedulable
(utilization bounds, response-time analysis). This crate decides whether
a declared contract is even *well-formed* enough to feed that analysis.
Validate first, analyze second: a contract with `deadline > period` or a
zero budget should never reach the schedulability tests.