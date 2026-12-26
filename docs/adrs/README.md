# Architecture Decision Records

This directory contains Architecture Decision Records (ADRs) documenting significant technical decisions for gcm.

## Quick Reference

| Status | Meaning |
|--------|---------|
| **Proposed** | Draft, pending review |
| **RFC** | Request for Comments - seeking team input |
| **Accepted** | Approved and immutable |
| **Superseded** | Replaced by newer ADR |
| **Rejected** | Considered but not adopted |

## Index

| ADR | Title | Status | Date | Linear |
|-----|-------|--------|------|--------|
| [001](001-foundational-architecture-decisions.md) | Foundational Architecture Decisions for the gcm Rust Rewrite | Accepted | 2026-06-19 | CLO-485 |
| [002](002-library-boundary.md) | gcm Library Boundary — Crate Shape, Sync/Async Seam, and Config Boundary | Accepted | 2026-07-27 | CLO-594 |
| [003](003-standalone-secret-scanner-crate.md) | The secret scanner is a standalone crate | Accepted | 2026-12-26 | - |

## Creating a New ADR

Use the `/adr` command or `/adr CLO-XX` to create from a Linear task.

## Resources

- [Documenting Architecture Decisions (Michael Nygard)](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions)
- [MADR Template](https://adr.github.io/madr/)
