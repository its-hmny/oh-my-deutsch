//! The Vulkan loader, opened only when llama.cpp asks for it, so the app starts
//! without one.
//!
//! llama.cpp's Vulkan backend looks up almost every Vulkan function through
//! `vkGetInstanceProcAddr`, and calls only a few others by name. Linked as
//! usual, those symbols would make `libvulkan.so.1` or `vulkan-1.dll` a library
//! the app can't start without. The app defines them itself instead, so the
//! linker never needs the loader, and opens the loader here on first use.
//! Without one, the few functions llama.cpp calls before it has an instance
//! fail, the backend gives up, and the model runs on the CPU; the others are
//! only called on an instance, so never without the loader.

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;

use libloading::Library;

#[cfg(windows)]
const LOADER: &str = "vulkan-1.dll";
#[cfg(not(windows))]
const LOADER: &str = "libvulkan.so.1";

type GetInstanceProcAddr = unsafe extern "system" fn(*mut c_void, *const c_char) -> *const c_void;

/// `VK_ERROR_INITIALIZATION_FAILED`.
const FAILED: i32 = -3;

/// The Vulkan loader, opened the first time it's needed and kept open.
fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    // SAFETY: the Vulkan loader's initialisers are safe to run on any thread.
    LIBRARY.get_or_init(|| unsafe { Library::new(LOADER) }.ok()).as_ref()
}

/// The loader's own `vkGetInstanceProcAddr`.
fn loader() -> Option<GetInstanceProcAddr> {
    static GET: OnceLock<Option<GetInstanceProcAddr>> = OnceLock::new();
    // SAFETY: the signature is the one the Vulkan specification gives the function.
    *GET.get_or_init(|| unsafe { library()?.get::<GetInstanceProcAddr>(b"vkGetInstanceProcAddr\0").ok().map(|f| *f) })
}

/// Defines Vulkan functions llama.cpp calls by name, each passing its call on to
/// the loader's function of the same name. llama.cpp calls them only on an
/// instance it created, so the loader is there.
macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {$(
        /// # Safety
        ///
        /// As the Vulkan function of the same name.
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn $name($($arg: $ty),*) $(-> $ret)? {
            type Fn = unsafe extern "system" fn($($ty),*) $(-> $ret)?;
            static REAL: OnceLock<Fn> = OnceLock::new();
            let real = REAL.get_or_init(|| {
                let library = library().expect("Vulkan is used only once its loader is open");
                // SAFETY: the signature is the one the Vulkan specification gives the function.
                unsafe { *library.get::<Fn>(concat!(stringify!($name), "\0").as_bytes()).expect(stringify!($name)) }
            });
            // SAFETY: the caller's arguments, passed on unchanged.
            unsafe { real($($arg),*) }
        }
    )*};
}

// Handles are pointers or 64-bit integers, and structures are passed by pointer.
forward! {
    vkGetDeviceProcAddr(device: *mut c_void, name: *const c_char) -> *const c_void;
    vkGetPhysicalDeviceFeatures2(device: *mut c_void, features: *mut c_void);
    vkCmdCopyBuffer(buffer: *mut c_void, source: u64, destination: u64, count: u32, regions: *const c_void);
}

/// What llama.cpp calls instead of the loader's function of the same name.
///
/// # Safety
///
/// As the Vulkan function: `name` is a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn vkGetInstanceProcAddr(instance: *mut c_void, name: *const c_char) -> *const c_void {
    if let Some(get) = loader() {
        // SAFETY: the caller's arguments, passed on unchanged.
        return unsafe { get(instance, name) };
    }
    // SAFETY: the caller's promise.
    match unsafe { CStr::from_ptr(name) }.to_bytes() {
        b"vkEnumerateInstanceVersion" => fail_version as *const c_void,
        b"vkCreateInstance" => fail_create as *const c_void,
        b"vkEnumerateInstanceExtensionProperties" => fail_extensions as *const c_void,
        b"vkEnumerateInstanceLayerProperties" => fail_layers as *const c_void,
        _ => std::ptr::null(),
    }
}

extern "system" fn fail_version(_: *mut u32) -> i32 {
    FAILED
}

extern "system" fn fail_create(_: *const c_void, _: *const c_void, _: *mut c_void) -> i32 {
    FAILED
}

extern "system" fn fail_extensions(_: *const c_char, _: *mut u32, _: *mut c_void) -> i32 {
    FAILED
}

extern "system" fn fail_layers(_: *mut u32, _: *mut c_void) -> i32 {
    FAILED
}
