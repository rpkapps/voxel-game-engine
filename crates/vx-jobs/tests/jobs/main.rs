//! Integration tests of vx-jobs. One test binary (fast to link, convenient for valgrind runs).

mod common;
mod determinism;
mod fixed;
mod miri_smoke;
mod nested;
mod ordering;
mod panics;
mod shutdown;
mod stress;
