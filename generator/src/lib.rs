//! Brickloft's picture generator: a small service on this computer that
//! draws a picture from a prompt for a Canvas, with a local text-to-image
//! model (ERNIE-Image-Turbo) run by stable-diffusion.cpp (docs/generator.md).
//!
//! - [`sd`]: stable-diffusion.cpp's C API, loaded from its DLLs;
//! - [`manifest`]: the built-in list of every file and its SHA-256;
//! - [`install`], [`zip`]: the Install action's downloads and archives;
//! - [`nvml`], [`probe`]: the cards and their memory, before any DLL loads;
//! - [`device`]: which device draws, and why;
//! - [`engine`]: the model as a [`jobs::Backend`], set up once and kept;
//! - [`layout`]: where its weights live, from the memory free;
//! - [`jobs`]: one picture at a time, its progress and cancel;
//! - [`eta`]: the live ETA;
//! - [`http`]: the protocol the editor speaks;
//! - [`picture`], [`places`], [`token`]: PNG, folders, random names.

pub mod device;
pub mod engine;
pub mod eta;
pub mod http;
pub mod install;
pub mod jobs;
pub mod layout;
pub mod manifest;
pub mod nvml;
pub mod picture;
pub mod places;
pub mod probe;
pub mod sd;
pub mod token;
pub mod zip;
