# Checked route comparison requirements

## Requirement: bounded matched task population

The runner SHALL compare both named policies on the same validated tasks, task/generation identities, graph edge order, start/goal and action/cost bounds. Every planned task SHALL remain represented in each arm.

### Scenario: cyclic or unreachable graph

Given a finite graph and finite action bound, when either solver runs, it terminates within its declared search scope. An absent candidate remains a named outcome, not an accepted task or certified infeasibility result.

## Requirement: separate route checker

The checker SHALL recompute task binding, path validity and cost directly from the task and candidate without invoking a solver or trusting claimed success. Acceptance SHALL mean contract feasibility only.

### Scenario: forged success

Given a candidate claiming success with an absent edge, wrong task/generation, wrong goal or exceeded limit, when checked, it is rejected with a named reason. A valid route with claimed success false may still be accepted.

### Scenario: zero actions

Given start equal to goal and zero budgets, when a candidate contains that one initial node, it is accepted with zero actions and zero cost. An empty path remains invalid.

## Requirement: honest outcome metrics

Accepted, rejected and no-candidate SHALL be disjoint and cover the planned population. Unavailable measurements SHALL be null. Accepted-only costs SHALL carry the accepted denominator and a differing-population qualification.

### Scenario: mixed outcomes

Given accepted, rejected and missing candidates, when summarized, none disappears from the planned denominator. The report does not substitute solver claims for checked outcomes.

## Requirement: deterministic safe publication

The CLI SHALL reject invalid arguments before side effects, require a fresh output directory with an existing parent, and write inputs/results/summary before creating an empty `COMPLETE` marker. Existing outputs SHALL not be overwritten.

### Scenario: repeated fixture

Given the same supported build and fixed suite, when two new runs complete, their artifacts are byte-identical. This establishes local repeatability only.

### Scenario: existing output or failed publication

Given an existing run directory, when invoked with that path, the command fails without changing it. A failure before all content files finish leaves no completion marker; marker presence does not claim all tasks were accepted.
