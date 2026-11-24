//! Brickloft's picture generator: a small service on this computer that
//! draws a picture from a prompt for a Canvas, with a local text-to-image
//! model (Z-Image-Turbo) run by stable-diffusion.cpp (docs/generator.md).
//!
//! - [`sd`]: stable-diffusion.cpp's C API, loaded from its DLLs;
//! - [`nvml`]: NVIDIA's driver library, for the card and its memory;
//! - [`device`]: which device draws, and why;
//! - [`engine`]: the model as a [`jobs::Backend`];
//! - [`jobs`]: one picture at a time, its progress and cancel;
//! - [`eta`]: the live ETA;
//! - [`http`]: the protocol the editor speaks;
//! - [`picture`], [`places`], [`token`]: PNG, folders, random names.

pub mod device;
pub mod engine;
pub mod eta;
pub mod http;
pub mod jobs;
pub mod nvml;
pub mod picture;
pub mod places;
pub mod sd;
pub mod token;
