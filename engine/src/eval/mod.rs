//! Honest measurement: train on the past, test on later days, report with error margins.

pub mod experiment;
pub mod gate;
pub mod metrics;
pub mod range_test;
pub mod report;
pub mod walk_forward;
