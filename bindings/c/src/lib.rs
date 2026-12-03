//! C ABI of the verifiers of all zkVMs. Each call goes to the C exports of one zkVM verifier,
//! which `ere_verifier_core::export_c_verifier!` gives. `bindings/scripts/build.sh` links the
//! dispatcher and the verifier of each zkVM into one static library.
//!
//! # Thread safety
//!
//! A handle may be shared across threads for concurrent [`ere_verifier_verify`]
//! and [`ere_verifier_zkvm_kind`] calls. [`ere_verifier_free`] consumes it and
//! must not overlap with other calls on the handle.
//!
//! # Panics
//!
//! Every exported function catches a panic of its body, so no panic crosses the C boundary. A
//! function that returns a status returns [`ERE_ERR_PANIC`] for it, and a caller treats that status
//! as a rejected proof. The guard does not cover an abort from a failed allocation, a stack
//! overflow, or a build with `panic = "abort"`, because each of these ends the process without an
//! unwind. The panic hook of the process still runs for a caught panic, so the default hook prints
//! the panic message to standard error.

mod error;

use core::{ffi::c_void, ptr, slice};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub use crate::error::{
    ERE_ERR_BAD_KIND, ERE_ERR_DECODE_PROGRAM_VK, ERE_ERR_DECODE_PROOF, ERE_ERR_NULL_PTR,
    ERE_ERR_PANIC, ERE_ERR_VERIFY, ERE_OK,
};

/// Opaque handle to a verifier bound to a program verifying key. Created by
/// [`ere_verifier_new`] and released by [`ere_verifier_free`].
pub struct EreVerifier {
    zkvm_kind: u32,
    inner: *mut c_void,
}

// The verifier of each zkVM is `Send + Sync`, and `inner` is a handle of that verifier.
unsafe impl Send for EreVerifier {}
unsafe impl Sync for EreVerifier {}

/// Gives the dispatch functions over the C exports of each zkVM, with one row for each zkVM. A row
/// is the value of `zkvm_kind` and the zkVM name in the export names.
macro_rules! zkvms {
    ($($zkvm_kind:literal => $zkvm:ident),* $(,)?) => {
        paste::paste! {
            unsafe extern "C" {
                $(
                    fn [<ere_verifier_ $zkvm _new>](
                        encoded_program_vk_ptr: *const u8,
                        encoded_program_vk_len: usize,
                        output: *mut *mut c_void,
                    ) -> i32;
                    fn [<ere_verifier_ $zkvm _verify>](
                        handle: *const c_void,
                        encoded_proof_ptr: *const u8,
                        encoded_proof_len: usize,
                        public_values_ptr: *mut *mut u8,
                        public_values_len: *mut usize,
                    ) -> i32;
                    fn [<ere_verifier_ $zkvm _free>](handle: *mut c_void);
                    fn [<ere_verifier_ $zkvm _bytes_free>](ptr: *mut u8, len: usize);
                )*
            }

            fn is_zkvm_kind(zkvm_kind: u32) -> bool {
                [$($zkvm_kind),*].contains(&zkvm_kind)
            }

            unsafe fn dispatch_new(
                zkvm_kind: u32,
                encoded_program_vk: &[u8],
                output: *mut *mut c_void,
            ) -> i32 {
                let (ptr, len) = (encoded_program_vk.as_ptr(), encoded_program_vk.len());
                match zkvm_kind {
                    $($zkvm_kind => unsafe { [<ere_verifier_ $zkvm _new>](ptr, len, output) },)*
                    _ => unreachable!(),
                }
            }

            unsafe fn dispatch_verify(
                verifier: &EreVerifier,
                encoded_proof: &[u8],
                public_values_ptr: *mut *mut u8,
                public_values_len: *mut usize,
            ) -> i32 {
                let (ptr, len) = (encoded_proof.as_ptr(), encoded_proof.len());
                match verifier.zkvm_kind {
                    $($zkvm_kind => unsafe {
                        [<ere_verifier_ $zkvm _verify>](
                            verifier.inner,
                            ptr,
                            len,
                            public_values_ptr,
                            public_values_len,
                        )
                    },)*
                    _ => unreachable!(),
                }
            }

            unsafe fn dispatch_free(verifier: &EreVerifier) {
                match verifier.zkvm_kind {
                    $($zkvm_kind => unsafe { [<ere_verifier_ $zkvm _free>](verifier.inner) },)*
                    _ => unreachable!(),
                }
            }

            unsafe fn dispatch_bytes_free(zkvm_kind: u32, ptr: *mut u8, len: usize) {
                match zkvm_kind {
                    $($zkvm_kind => unsafe { [<ere_verifier_ $zkvm _bytes_free>](ptr, len) },)*
                    _ => unreachable!(),
                }
            }
        }
    };
}

// The values are the C ABI of `zkVMKind` in `ere-catalog`.
zkvms! {
    0 => openvm,
    1 => sp1,
    2 => zisk,
    3 => lambdavm,
    4 => pico,
}

/// Constructs a verifier bound to an encoded program verifying key for the
/// selected zkVM.
///
/// `zkvm_kind` selects the target zkVM.
///
/// - `0` - OpenVM
/// - `1` - SP1
/// - `2` - ZisK
/// - `3` - LambdaVM
/// - `4` - Pico
///
/// On success, writes the new handle into `*output` and returns [`ERE_OK`]. The
/// caller owns the handle and must release it with [`ere_verifier_free`]. On
/// error, `*output` is set to null and the corresponding status code is
/// returned. Only a null `output` leaves `*output` unwritten.
///
/// [`ERE_ERR_DECODE_PROGRAM_VK`] and [`ERE_ERR_PANIC`] both mean that the library rejects the key.
///
/// # Safety
///
/// - `encoded_program_vk_ptr` must point to `encoded_program_vk_len` readable bytes that do not
///   change during the call. It can be null when `encoded_program_vk_len == 0`. A length above
///   `PTRDIFF_MAX` returns [`ERE_ERR_NULL_PTR`].
/// - `output` must be a non-null, writable `*mut *mut EreVerifier`, aligned for a pointer, that
///   does not overlap the key bytes.
#[unsafe(no_mangle)]
#[must_use = "the status must be checked"]
pub unsafe extern "C" fn ere_verifier_new(
    zkvm_kind: u32,
    encoded_program_vk_ptr: *const u8,
    encoded_program_vk_len: usize,
    output: *mut *mut EreVerifier,
) -> i32 {
    guard(|| {
        if output.is_null() {
            return ERE_ERR_NULL_PTR;
        }
        unsafe { *output = ptr::null_mut() };

        if !is_zkvm_kind(zkvm_kind) {
            return ERE_ERR_BAD_KIND;
        }
        let Some(encoded_program_vk) =
            (unsafe { as_slice(encoded_program_vk_ptr, encoded_program_vk_len) })
        else {
            return ERE_ERR_NULL_PTR;
        };

        let mut inner = ptr::null_mut();
        match unsafe { dispatch_new(zkvm_kind, encoded_program_vk, &mut inner) } {
            ERE_OK => {
                let boxed = Box::new(EreVerifier { zkvm_kind, inner });
                unsafe { *output = Box::into_raw(boxed) };
                ERE_OK
            }
            status => status,
        }
    })
}

/// Verifies a proof against the verifier's program verifying key and allocates a
/// buffer holding the proven public values.
///
/// On success, stores the buffer pointer into `*public_values_ptr` and its
/// length into `*public_values_len`, and returns [`ERE_OK`]. The caller owns the
/// buffer and must release it with [`ere_verifier_bytes_free`], passing back the exact
/// `(pointer, length)` pair. Empty public values are reported as a null pointer
/// and zero length. On error, both out-parameters are cleared to null and zero
/// and the corresponding status code is returned. Only a null `public_values_ptr` or
/// `public_values_len` leaves both unwritten.
///
/// # Public values
///
/// [`ERE_OK`] shows only that the program ran. The caller must compare the public values with the
/// expected bytes.
///
/// - OpenVM and ZisK return 256 bytes, the guest output padded with zeros.
/// - LambdaVM, Pico and SP1 return the guest output.
///
/// # Safety
///
/// - `handle` must be a live handle returned by [`ere_verifier_new`].
/// - `encoded_proof_ptr` must point to `encoded_proof_len` readable bytes that do not change during
///   the call. It can be null when `encoded_proof_len == 0`. A length above `PTRDIFF_MAX` returns
///   [`ERE_ERR_NULL_PTR`].
/// - `public_values_ptr` must be a non-null, writable `*mut *mut u8`, aligned for a pointer.
/// - `public_values_len` must be a non-null, writable `*mut usize`, aligned for a `uintptr_t`.
/// - The two outputs must not overlap each other, the handle or the proof bytes.
#[unsafe(no_mangle)]
#[must_use = "the status must be checked"]
pub unsafe extern "C" fn ere_verifier_verify(
    handle: *const EreVerifier,
    encoded_proof_ptr: *const u8,
    encoded_proof_len: usize,
    public_values_ptr: *mut *mut u8,
    public_values_len: *mut usize,
) -> i32 {
    guard(|| {
        if public_values_ptr.is_null() || public_values_len.is_null() {
            return ERE_ERR_NULL_PTR;
        }
        unsafe {
            *public_values_ptr = ptr::null_mut();
            *public_values_len = 0;
        }

        if handle.is_null() {
            return ERE_ERR_NULL_PTR;
        }
        let Some(encoded_proof) = (unsafe { as_slice(encoded_proof_ptr, encoded_proof_len) })
        else {
            return ERE_ERR_NULL_PTR;
        };

        let verifier = unsafe { &*handle };
        let (mut inner_ptr, mut inner_len) = (ptr::null_mut(), 0);
        let status =
            unsafe { dispatch_verify(verifier, encoded_proof, &mut inner_ptr, &mut inner_len) };
        if status != ERE_OK {
            return status;
        }
        // The bytes move to the allocator of this library, so `ere_verifier_bytes_free` needs no
        // zkVM kind.
        let public_values = unsafe { as_slice(inner_ptr, inner_len) }
            .expect("verifier returns a valid buffer")
            .to_vec();
        unsafe { dispatch_bytes_free(verifier.zkvm_kind, inner_ptr, inner_len) };

        if !public_values.is_empty() {
            let len = public_values.len();
            let ptr = Box::into_raw(public_values.into_boxed_slice()) as *mut u8;
            unsafe {
                *public_values_ptr = ptr;
                *public_values_len = len;
            }
        }
        ERE_OK
    })
}

/// Writes the zkVM kind the verifier was constructed for into `*output` and
/// returns [`ERE_OK`]. On error, `*output` is not written.
///
/// # Safety
///
/// - `handle` must be a live handle returned by [`ere_verifier_new`].
/// - `output` must be a non-null, writable `*mut u32`, aligned for a `uint32_t`, that does not
///   overlap the handle.
#[unsafe(no_mangle)]
#[must_use = "the status must be checked"]
pub unsafe extern "C" fn ere_verifier_zkvm_kind(
    handle: *const EreVerifier,
    output: *mut u32,
) -> i32 {
    guard(|| {
        if handle.is_null() || output.is_null() {
            return ERE_ERR_NULL_PTR;
        }

        unsafe { *output = (*handle).zkvm_kind };

        ERE_OK
    })
}

/// Releases a verifier handle. The handle must not be used after this call.
/// Passing a null pointer is a no-op.
///
/// # Safety
///
/// `handle` must be a live handle returned by [`ere_verifier_new`] or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ere_verifier_free(handle: *mut EreVerifier) {
    guard(|| {
        if !handle.is_null() {
            let verifier = unsafe { Box::from_raw(handle) };
            unsafe { dispatch_free(&verifier) };
        }
        ERE_OK
    });
}

/// Releases a byte buffer that this library allocated and handed back through a
/// `(pointer, length)` pair. The pair must be exactly what the allocating call
/// produced, and the buffer must not be used after this call. A null pointer or
/// zero length is a no-op.
///
/// # Safety
///
/// `ptr` and `len` must be an unmodified pair previously produced by a function
/// in this library that documents [`ere_verifier_bytes_free`] as its release routine and
/// not already freed, or `ptr` must be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ere_verifier_bytes_free(ptr: *mut u8, len: usize) {
    guard(|| {
        if !ptr.is_null() && len != 0 {
            drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(ptr, len)) });
        }
        ERE_OK
    });
}

/// Reconstructs a `&[u8]` from a `(ptr, len)` pair, treating `(NULL, 0)` as
/// the empty slice and returning `None` for `(NULL, len > 0)` and for `len > isize::MAX`.
///
/// # Safety
///
/// When `ptr` is non-null it must point to `len` initialised, readable bytes
/// that are not mutated for the returned slice's lifetime. The caller picks
/// `'a`. It must not outlive the underlying allocation.
unsafe fn as_slice<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        Some(&[])
    } else if ptr.is_null() || len > isize::MAX as usize {
        None
    } else {
        Some(unsafe { slice::from_raw_parts(ptr, len) })
    }
}

/// Runs `body` and returns [`ERE_ERR_PANIC`] when it panics, so no panic unwinds into the caller.
fn guard(body: impl FnOnce() -> i32) -> i32 {
    // Each body clears its outputs before any call that can panic and writes its results last, so a
    // caught panic leaves the outputs of a failure.
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(ERE_ERR_PANIC)
}
