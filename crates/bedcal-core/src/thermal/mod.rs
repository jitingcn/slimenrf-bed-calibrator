//! Ambient-invariant closed-loop thermal control, OLS rate estimation, exact hold timing, and plant simulation.

pub mod controller;
pub mod hold;
pub mod rate;
pub mod sim;

pub use controller::{ControlInput, ControlOutput, ControllerConfig, ThermalController};
pub use hold::{HoldCriteria, HoldSnapshot, HoldState, HoldTracker, HoldWaitReason};
pub use rate::RateEstimator;
pub use sim::{PlantConfig, SimulatedPlant};
