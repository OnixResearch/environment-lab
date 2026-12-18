# Seed checked route tasks

## Why

A solver can report success while violating the task's action, cost, identity or transition contract. Environment experiments need visible candidate traces and a checker whose verdict is separate from the producer's claim.

## Change

Add a dependency-free Rust comparison of shortest-hop and bounded-min-cost policies on six public authored graph tasks. Validate finite inputs, independently recompute route feasibility, retain all outcomes, publish deterministic artifacts into fresh directories, and document exact trust/measurement boundaries.

## Scope

The seed is a local deterministic contract experiment. It contains no model, external environment, sandbox, protected evaluation split, product adapter, formal checker proof, physical performance measurement or production acceptance authority.
