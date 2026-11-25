//! stable-diffusion.cpp, loaded from its prebuilt DLLs at run time.
//!
//! The declarations below are written by hand from the pinned release's
//! `include/stable-diffusion.h` ([`RELEASE`]) and ggml's `ggml-backend.h`,
//! and only for the functions the generator calls. They must be checked
//! against the header whenever [`RELEASE`] changes: a wrong signature here
//! is undefined behaviour, which no compiler sees. The alternative, the
//! `diffusion-rs` crate, compiles stable-diffusion.cpp with CMake, MSVC and
//! the CUDA toolkit and fixes one backend at build time
//! (brickloft-notes/generator-research.md, "Runtimes").
//!
//! The C API takes its settings as keys and values (`sd_opt_set_*`, the
//! keys in the release's `docs/guides/c_api.md`), so the declarations stay
//! few however many settings are used.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

/// The stable-diffusion.cpp release the declarations are written against,
/// and whose DLLs the install downloads.
pub const RELEASE: &str = "master-1127-79dc7ca";

/// `sd_status_t`: 0 is success.
pub type Status = c_int;
pub const OK: Status = 0;
pub const OUT_OF_MEMORY: Status = 6;
pub const LOAD_FAILED: Status = 7;
pub const CANCELLED: Status = 10;

/// `enum sd_cancel_mode_t`'s `SD_CANCEL_ALL` and `SD_CANCEL_RESET`.
const CANCEL_ALL: c_int = 0;
const CANCEL_RESET: c_int = 2;

/// `enum ggml_backend_dev_type`: CPU 0, GPU 1, IGPU 2, ACCEL 3.
pub const DEVICE_GPU: c_int = 1;
pub const DEVICE_IGPU: c_int = 2;

#[repr(C)]
pub struct Opt(c_void);
#[repr(C)]
pub struct Ctx(c_void);
#[repr(C)]
pub struct SdResult(c_void);
#[repr(C)]
pub struct Tensor(c_void);
#[repr(C)]
pub struct DglCtx(c_void);
#[repr(C)]
pub struct Dev(c_void);

/// `sd_generation_progress_t`.
#[repr(C)]
pub struct GenerationProgress {
    pub stage: *const c_char,
    pub detail: *const c_char,
    pub unit: *const c_char,
    pub sample_pass: c_int,
    pub completed: i64,
    pub total: i64,
}

pub type LogCb = unsafe extern "C" fn(level: c_int, text: *const c_char, data: *mut c_void);
pub type ProgressCb = unsafe extern "C" fn(step: c_int, steps: c_int, time: f32, data: *mut c_void);
pub type GenerationProgressCb = unsafe extern "C" fn(progress: *const GenerationProgress, data: *mut c_void);

/// The functions the generator calls, copied out of the loaded DLLs; the
/// libraries are kept beside them so that the pointers stay valid.
pub struct Api {
    pub get_last_error: unsafe extern "C" fn() -> *const c_char,
    pub ctx_opt_create: unsafe extern "C" fn() -> *mut Opt,
    pub img_gen_opt_create: unsafe extern "C" fn() -> *mut Opt,
    pub opt_free: unsafe extern "C" fn(*mut Opt),
    pub opt_set_bool: unsafe extern "C" fn(*mut Opt, *const c_char, bool) -> Status,
    pub opt_set_int: unsafe extern "C" fn(*mut Opt, *const c_char, i64) -> Status,
    pub opt_set_float: unsafe extern "C" fn(*mut Opt, *const c_char, f64) -> Status,
    pub opt_set_string: unsafe extern "C" fn(*mut Opt, *const c_char, *const c_char) -> Status,
    pub opt_set_tensor: unsafe extern "C" fn(*mut Opt, *const c_char, *const Tensor) -> Status,
    pub tensor_create: unsafe extern "C" fn(c_int, usize, *const i64, *const c_void, usize) -> *mut Tensor,
    pub tensor_free: unsafe extern "C" fn(*mut Tensor),
    pub ctx_create: unsafe extern "C" fn(*const Opt, *mut *mut Ctx) -> Status,
    pub ctx_free: unsafe extern "C" fn(*mut Ctx),
    pub ctx_get_dgl_ctx: unsafe extern "C" fn(*mut Ctx) -> *mut DglCtx,
    pub dgl_ctx_unload_models: unsafe extern "C" fn(*mut DglCtx) -> Status,
    pub dgl_ctx_release_staging: unsafe extern "C" fn(*mut DglCtx) -> Status,
    pub generate_image: unsafe extern "C" fn(*mut Ctx, *const Opt, *mut *mut SdResult) -> Status,
    pub cancel_generation: unsafe extern "C" fn(*mut Ctx, c_int),
    pub result_get_image_count: unsafe extern "C" fn(*const SdResult) -> usize,
    pub result_get_image: unsafe extern "C" fn(*const SdResult, usize) -> *const Tensor,
    pub result_free: unsafe extern "C" fn(*mut SdResult),
    pub tensor_rank: unsafe extern "C" fn(*const Tensor) -> usize,
    pub tensor_dim: unsafe extern "C" fn(*const Tensor, usize) -> i64,
    pub tensor_byte_size: unsafe extern "C" fn(*const Tensor) -> usize,
    pub tensor_data: unsafe extern "C" fn(*const Tensor) -> *const c_void,
    pub set_log_callback: unsafe extern "C" fn(Option<LogCb>, *mut c_void),
    pub set_progress_callback: unsafe extern "C" fn(Option<ProgressCb>, *mut c_void),
    pub set_generation_progress_callback: unsafe extern "C" fn(*mut Ctx, Option<GenerationProgressCb>, *mut c_void),
    pub version: unsafe extern "C" fn() -> *const c_char,
    // ggml's device registry (ggml.dll), for the devices and their memory
    pub ggml_load_all_from_path: unsafe extern "C" fn(*const c_char),
    pub ggml_dev_count: unsafe extern "C" fn() -> usize,
    pub ggml_dev_get: unsafe extern "C" fn(usize) -> *mut Dev,
    pub ggml_dev_name: unsafe extern "C" fn(*mut Dev) -> *const c_char,
    pub ggml_dev_description: unsafe extern "C" fn(*mut Dev) -> *const c_char,
    pub ggml_dev_type: unsafe extern "C" fn(*mut Dev) -> c_int,
    pub ggml_dev_memory: unsafe extern "C" fn(*mut Dev, *mut usize, *mut usize),
    _libraries: Vec<Library>,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetDefaultDllDirectories(flags: u32) -> i32;
    fn AddDllDirectory(path: *const u16) -> *mut c_void;
}

/// `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR`, `_USER_DIRS` and `_SYSTEM32`
/// (<https://learn.microsoft.com/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryexw>).
#[cfg(windows)]
const SEARCH_DLL_LOAD_DIR: u32 = 0x100;
#[cfg(windows)]
const SEARCH_USER_DIRS: u32 = 0x400;
#[cfg(windows)]
const SEARCH_SYSTEM32: u32 = 0x800;

/// Make every DLL this process loads from now on, by any code, come only
/// from System32 or a folder added with `AddDllDirectory` (the runtime's
/// own): never the current folder, the program's folder or the PATH, the
/// places a planted `ggml.dll` or `cudart64_12.dll` would otherwise be
/// found first (DLL search-order hijacking). Called first thing in `main`.
/// It covers the libraries ggml loads itself (`ggml-cuda.dll` and its
/// NVIDIA dependencies), which this program does not name.
/// <https://learn.microsoft.com/windows/win32/api/libloaderapi/nf-libloaderapi-setdefaultdlldirectories>
pub fn harden_dll_search() -> Result<(), String> {
    #[cfg(windows)]
    // SAFETY: flags only
    if unsafe { SetDefaultDllDirectories(SEARCH_SYSTEM32 | SEARCH_USER_DIRS) } == 0 {
        return Err(format!("could not limit where DLLs are loaded from: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

/// Why the runtime was not loaded.
#[derive(Debug)]
pub enum NotLoaded {
    /// a file failed its check against the built-in list: never loaded
    Refused(crate::manifest::Refused),
    /// it matched, but Windows or the library would not load it
    Failed(String),
}

impl std::fmt::Display for NotLoaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotLoaded::Refused(r) => write!(f, "refused: {r}"),
            NotLoaded::Failed(e) => write!(f, "{e}"),
        }
    }
}

/// Check the runtime set `pack` under the generator's `folder` against the
/// built-in list (every file, and no DLL there it does not name), and only
/// then load it: `ggml-base.dll`, `ggml.dll` and `stable-diffusion.dll` by
/// their full paths, each with its own folder and System32 as the only
/// places its dependencies are looked for, and through ggml the backends
/// beside them (`ggml-cuda.dll`, `ggml-vulkan.dll`, a `ggml-cpu-*.dll` for
/// the processor). The folder is added to the process's DLL folders so
/// that the CUDA backend finds NVIDIA's runtime DLLs beside it.
pub fn load(folder: &Path, pack: &crate::manifest::Pack) -> Result<Api, NotLoaded> {
    let dir = folder.join("runtime").join(&pack.name);
    crate::manifest::check_runtime(folder, pack, &std::sync::atomic::AtomicU64::new(0)).map_err(NotLoaded::Refused)?;
    load_checked(&dir).map_err(NotLoaded::Failed)
}

fn load_checked(dir: &Path) -> Result<Api, String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        // SAFETY: a NUL-terminated wide path that lives through the call; the cookie is kept for the process's life
        if unsafe { AddDllDirectory(wide.as_ptr()) }.is_null() {
            return Err(format!("could not add {} to the DLL folders: {}", dir.display(), std::io::Error::last_os_error()));
        }
    }
    let open = |name: &str| -> Result<Library, String> {
        let path: PathBuf = dir.join(name);
        // SAFETY: the DLLs were checked against the built-in list just now; their initialisers have no preconditions
        #[cfg(windows)]
        let lib = unsafe { libloading::os::windows::Library::load_with_flags(&path, SEARCH_DLL_LOAD_DIR | SEARCH_SYSTEM32) }.map(Library::from);
        #[cfg(not(windows))]
        let lib = unsafe { Library::new(&path) };
        lib.map_err(|e| format!("could not load {}: {e}", path.display()))
    };
    // (ggml.dll holds the device registry, ggml-base.dll the devices' own functions)
    let names: [&str; 3] = if cfg!(windows) { ["ggml-base.dll", "ggml.dll", "stable-diffusion.dll"] } else { ["libggml-base.so", "libggml.so", "libstable-diffusion.so"] };
    let (base, ggml, sd) = (open(names[0])?, open(names[1])?, open(names[2])?);
    macro_rules! get {
        ($lib:ident, $name:literal) => {
            // SAFETY: the type is the one the header gives the symbol (see the module's note)
            *unsafe { $lib.get(concat!($name, "\0").as_bytes()) }.map_err(|e| format!("the {} library has no {}: {e}", stringify!($lib), $name))?
        };
    }
    let api = Api {
        get_last_error: get!(sd, "sd_get_last_error"),
        ctx_opt_create: get!(sd, "sd_ctx_opt_create"),
        img_gen_opt_create: get!(sd, "sd_img_gen_opt_create"),
        opt_free: get!(sd, "sd_opt_free"),
        opt_set_bool: get!(sd, "sd_opt_set_bool"),
        opt_set_int: get!(sd, "sd_opt_set_int"),
        opt_set_float: get!(sd, "sd_opt_set_float"),
        opt_set_string: get!(sd, "sd_opt_set_string"),
        opt_set_tensor: get!(sd, "sd_opt_set_tensor"),
        tensor_create: get!(sd, "sd_tensor_create"),
        tensor_free: get!(sd, "sd_tensor_free"),
        ctx_create: get!(sd, "sd_ctx_create"),
        ctx_free: get!(sd, "sd_ctx_free"),
        ctx_get_dgl_ctx: get!(sd, "sd_ctx_get_dgl_ctx"),
        dgl_ctx_unload_models: get!(sd, "sd_dgl_ctx_unload_models"),
        dgl_ctx_release_staging: get!(sd, "sd_dgl_ctx_release_staging"),
        generate_image: get!(sd, "sd_generate_image"),
        cancel_generation: get!(sd, "sd_cancel_generation"),
        result_get_image_count: get!(sd, "sd_result_get_image_count"),
        result_get_image: get!(sd, "sd_result_get_image"),
        result_free: get!(sd, "sd_result_free"),
        tensor_rank: get!(sd, "sd_tensor_rank"),
        tensor_dim: get!(sd, "sd_tensor_dim"),
        tensor_byte_size: get!(sd, "sd_tensor_byte_size"),
        tensor_data: get!(sd, "sd_tensor_data"),
        set_log_callback: get!(sd, "sd_set_log_callback"),
        set_progress_callback: get!(sd, "sd_set_progress_callback"),
        set_generation_progress_callback: get!(sd, "sd_set_generation_progress_callback"),
        version: get!(sd, "sd_version"),
        ggml_load_all_from_path: get!(ggml, "ggml_backend_load_all_from_path"),
        ggml_dev_count: get!(ggml, "ggml_backend_dev_count"),
        ggml_dev_get: get!(ggml, "ggml_backend_dev_get"),
        ggml_dev_name: get!(base, "ggml_backend_dev_name"),
        ggml_dev_description: get!(base, "ggml_backend_dev_description"),
        ggml_dev_type: get!(base, "ggml_backend_dev_type"),
        ggml_dev_memory: get!(base, "ggml_backend_dev_memory"),
        _libraries: vec![sd, ggml, base],
    };
    // (the backends are loaded from `dir` itself, before stable-diffusion.cpp would scan its default folders: see
    // its `ggml_backend_load_all_once`, which skips the scan once devices and the CPU backend are there)
    let dir_c = CString::new(dir.to_string_lossy().as_bytes()).map_err(|_| "the runtime folder's path has a NUL in it".to_string())?;
    // SAFETY: a NUL-terminated path, read during the call
    unsafe { (api.ggml_load_all_from_path)(dir_c.as_ptr()) };
    Ok(api)
}

/// A C string from the library as Rust's, or "" for none.
pub fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the library hands NUL-terminated strings valid until its next call on this thread
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// A device ggml found: its name for the `backend` key, its description,
/// whether it is a graphics card, and its memory in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub description: String,
    pub gpu: bool,
    pub free: u64,
    pub total: u64,
}

impl Api {
    /// The library's last error on this thread.
    pub fn last_error(&self) -> String {
        // SAFETY: no arguments; the string is copied at once
        text(unsafe { (self.get_last_error)() })
    }

    /// The devices ggml has, with their memory now.
    pub fn devices(&self) -> Vec<Device> {
        // SAFETY: indices below the count; strings copied at once
        unsafe {
            (0..(self.ggml_dev_count)())
                .map(|i| {
                    let dev = (self.ggml_dev_get)(i);
                    let (mut free, mut total) = (0usize, 0usize);
                    (self.ggml_dev_memory)(dev, &mut free, &mut total);
                    let kind = (self.ggml_dev_type)(dev);
                    Device { name: text((self.ggml_dev_name)(dev)), description: text((self.ggml_dev_description)(dev)), gpu: kind == DEVICE_GPU || kind == DEVICE_IGPU, free: free as u64, total: total as u64 }
                })
                .collect()
        }
    }
}

/// An options object (`sd_opt_t`), freed when dropped.
pub struct Options<'a> {
    api: &'a Api,
    pub raw: *mut Opt,
}

impl<'a> Options<'a> {
    pub fn context(api: &'a Api) -> Result<Options<'a>, String> {
        // SAFETY: no arguments
        let raw = unsafe { (api.ctx_opt_create)() };
        if raw.is_null() { Err("could not make the model's options".into()) } else { Ok(Options { api, raw }) }
    }

    pub fn image(api: &'a Api) -> Result<Options<'a>, String> {
        // SAFETY: no arguments
        let raw = unsafe { (api.img_gen_opt_create)() };
        if raw.is_null() { Err("could not make the picture's options".into()) } else { Ok(Options { api, raw }) }
    }

    fn check(&self, key: &str, status: Status) -> Result<(), String> {
        if status == OK { Ok(()) } else { Err(format!("setting {key}: status {status}, {}", self.api.last_error())) }
    }

    pub fn string(&self, key: &str, value: &str) -> Result<(), String> {
        let (k, v) = (CString::new(key).map_err(|e| e.to_string())?, CString::new(value).map_err(|_| format!("{key} has a NUL in it"))?);
        // SAFETY: a live options object and NUL-terminated strings, copied by the call
        self.check(key, unsafe { (self.api.opt_set_string)(self.raw, k.as_ptr(), v.as_ptr()) })
    }

    pub fn int(&self, key: &str, value: i64) -> Result<(), String> {
        let k = CString::new(key).map_err(|e| e.to_string())?;
        // SAFETY: as `string`
        self.check(key, unsafe { (self.api.opt_set_int)(self.raw, k.as_ptr(), value) })
    }

    pub fn float(&self, key: &str, value: f64) -> Result<(), String> {
        let k = CString::new(key).map_err(|e| e.to_string())?;
        // SAFETY: as `string`
        self.check(key, unsafe { (self.api.opt_set_float)(self.raw, k.as_ptr(), value) })
    }

    /// An image of `channels` bytes a pixel, `w` by `h`, rows from the top,
    /// as the U8 tensor `[channels, w, h]` the library takes; it keeps its
    /// own reference, so the tensor is freed here.
    pub fn tensor_u8(&self, key: &str, channels: u32, w: u32, h: u32, data: &[u8]) -> Result<(), String> {
        /// `SD_TENSOR_U8`
        const U8: c_int = 1;
        if data.len() != (channels * w * h) as usize {
            return Err(format!("{key}: {} bytes for {channels} by {w} by {h}", data.len()));
        }
        let k = CString::new(key).map_err(|e| e.to_string())?;
        let shape = [channels as i64, w as i64, h as i64];
        // SAFETY: the shape and data match (checked above); the library copies the data
        let tensor = unsafe { (self.api.tensor_create)(U8, 3, shape.as_ptr(), data.as_ptr() as *const c_void, data.len()) };
        if tensor.is_null() {
            return Err(format!("{key}: could not make the tensor: {}", self.api.last_error()));
        }
        // SAFETY: a live options object and tensor; the setter retains the tensor, so it is freed here once
        let status = unsafe { (self.api.opt_set_tensor)(self.raw, k.as_ptr(), tensor) };
        let checked = self.check(key, status);
        unsafe { (self.api.tensor_free)(tensor) };
        checked
    }

    pub fn bool(&self, key: &str, value: bool) -> Result<(), String> {
        let k = CString::new(key).map_err(|e| e.to_string())?;
        // SAFETY: as `string`
        self.check(key, unsafe { (self.api.opt_set_bool)(self.raw, k.as_ptr(), value) })
    }
}

impl Drop for Options<'_> {
    fn drop(&mut self) {
        // SAFETY: made by this library and freed once
        unsafe { (self.api.opt_free)(self.raw) }
    }
}

/// A loaded model (`sd_ctx_t`), freed when dropped. Its weights load on the
/// first picture and stay until [`Model::unload`].
pub struct Model<'a> {
    pub api: &'a Api,
    pub raw: *mut Ctx,
}

// SAFETY: a context is used by one thread at a time (the worker's); only
// `cancel` is called from another, which the library documents as allowed.
unsafe impl Send for Model<'_> {}
unsafe impl Sync for Model<'_> {}

/// A picture: width, height and RGB bytes, rows from the top.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl<'a> Model<'a> {
    pub fn new(api: &'a Api, options: &Options) -> Result<Model<'a>, String> {
        let mut raw = std::ptr::null_mut();
        // SAFETY: a live context-options object; the context copies it
        let status = unsafe { (api.ctx_create)(options.raw, &mut raw) };
        if status != OK || raw.is_null() {
            return Err(format!("could not set up the model: status {status}, {}", api.last_error()));
        }
        Ok(Model { api, raw })
    }

    /// Draw a picture. `Err((status, message))` when it could not.
    pub fn generate(&self, options: &Options) -> Result<Picture, (Status, String)> {
        let mut result = std::ptr::null_mut();
        // SAFETY: a live context and image-options object
        let status = unsafe { (self.api.generate_image)(self.raw, options.raw, &mut result) };
        if status != OK || result.is_null() {
            return Err((status, self.api.last_error()));
        }
        // SAFETY: a result of one U8 image, shaped [channels, width, height] with the channels interleaved; freed once
        unsafe {
            let picture = (|| {
                if (self.api.result_get_image_count)(result) == 0 {
                    return Err((status, "no picture came back".to_string()));
                }
                let image = (self.api.result_get_image)(result, 0);
                if image.is_null() || (self.api.tensor_rank)(image) != 3 {
                    return Err((status, "the picture is not an image".to_string()));
                }
                let (c, w, h) = ((self.api.tensor_dim)(image, 0) as usize, (self.api.tensor_dim)(image, 1) as usize, (self.api.tensor_dim)(image, 2) as usize);
                let size = (self.api.tensor_byte_size)(image);
                if !(c == 3 || c == 4) || size != c * w * h {
                    return Err((status, format!("the picture is {c} channels of {w} by {h} in {size} bytes")));
                }
                let data = std::slice::from_raw_parts((self.api.tensor_data)(image) as *const u8, size);
                let rgb = if c == 3 { data.to_vec() } else { data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect() };
                Ok(Picture { width: w as u32, height: h as u32, rgb })
            })();
            (self.api.result_free)(result);
            picture
        }
    }

    /// Ask a running picture to stop as soon as it can. Callable from any thread.
    pub fn cancel(&self) {
        // SAFETY: a live context; the library allows this from another thread
        unsafe { (self.api.cancel_generation)(self.raw, CANCEL_ALL) }
    }

    /// Clear a cancel asked for after the picture had finished.
    pub fn reset_cancel(&self) {
        // SAFETY: as `cancel`
        unsafe { (self.api.cancel_generation)(self.raw, CANCEL_RESET) }
    }

    /// Release the loaded weights; the next picture loads them again.
    pub fn unload(&self) -> Result<(), String> {
        // SAFETY: a live, idle context; the DGL context is borrowed from it
        let status = unsafe { (self.api.dgl_ctx_unload_models)((self.api.ctx_get_dgl_ctx)(self.raw)) };
        if status == OK { Ok(()) } else { Err(format!("could not release the model: status {status}, {}", self.api.last_error())) }
    }

    /// Give back the card's copies of weights kept in the computer's
    /// memory, idle between pictures (`sd_dgl_ctx_release_staging`); the
    /// next picture stages them again.
    pub fn release_staging(&self) -> Result<(), String> {
        // SAFETY: a live, idle context; the DGL context is borrowed from it
        let status = unsafe { (self.api.dgl_ctx_release_staging)((self.api.ctx_get_dgl_ctx)(self.raw)) };
        if status == OK { Ok(()) } else { Err(format!("could not release the card's copies of the weights: status {status}, {}", self.api.last_error())) }
    }

    /// Report progress on this context to `cb` with `data`; `None` stops.
    ///
    /// # Safety
    /// `data` must stay valid until the callback is cleared.
    pub unsafe fn on_progress(&self, cb: Option<GenerationProgressCb>, data: *mut c_void) {
        (self.api.set_generation_progress_callback)(self.raw, cb, data)
    }
}

impl Drop for Model<'_> {
    fn drop(&mut self) {
        // SAFETY: made by this library and freed once
        unsafe { (self.api.ctx_free)(self.raw) }
    }
}
