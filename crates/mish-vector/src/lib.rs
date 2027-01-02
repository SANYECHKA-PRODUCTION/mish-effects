// SPDX-License-Identifier: GPL-3.0-only
//! Paths of masks and shapes: their geometry, the outlines of strokes, and exactly how much
//! of each pixel they cover. Nothing here knows about layers, time or the GPU.
#![forbid(unsafe_code)]

pub mod feather;
pub mod geometry;
pub mod hand;
pub mod ops;
pub mod raster;
pub mod scene;
mod sweep;

pub use kurbo;
pub use raster::{Coverage, Part, TILE, Tiles, coverage, coverage_in_tiles};
pub use sweep::{End, Taper, Wave};
