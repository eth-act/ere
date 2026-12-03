//! C exports of one zkVM verifier. The dispatcher in `ere-verifier-c` calls them.
//!
//! [`export_c_verifier!`](crate::export_c_verifier) gives the exports. Each export catches a panic
//! of its body, so no panic crosses the C boundary. The status codes have the values of the status
//! codes of `ere-verifier-c`.

use core::{ffi::c_void, ptr, slice};
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::{ExitCode, codec::Decode, zkVMVerifier};

pub const ERE_OK: i32 = 0;
pub const ERE_ERR_NULL_PTR: i32 = 1;
pub const ERE_ERR_DECODE_PROGRAM_VK: i32 = 3;
pub const ERE_ERR_DECODE_PROOF: i32 = 4;
pub const ERE_ERR_VERIFY: i32 = 5;
pub const ERE_ERR_PANIC: i32 = 7;

/// Gives the C exports `ere_verifier_{zkvm}_new`, `ere_verifier_{zkvm}_verify`,
/// `ere_verifier_{zkvm}_free` and `ere_verifier_{zkvm}_bytes_free` for `$verifier`, which has an
/// inherent `fn new(program_vk) -> Self`.
#[macro_export]
macro_rules! export_c_verifier {
    ($zkvm:ident, $verifier:ty) => {
        $crate::ffi::paste::paste! {
            /// See `ere_verifier_core::ffi::new`.
            ///
            /// # Safety
            ///
            /// See `ere_verifier_core::ffi::new`.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn [<ere_verifier_ $zkvm _new>](
                encoded_program_vk_ptr: *const u8,
                encoded_program_vk_len: usize,
                output: *mut *mut core::ffi::c_void,
            ) -> i32 {
                unsafe {
                    $crate::ffi::new::<$verifier>(
                        <$verifier>::new,
                        encoded_program_vk_ptr,
                        encoded_program_vk_len,
                        output,
                    )
                }
            }

            /// See `ere_verifier_core::ffi::verify`.
            ///
            /// # Safety
            ///
            /// See `ere_verifier_core::ffi::verify`.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn [<ere_verifier_ $zkvm _verify>](
                handle: *const core::ffi::c_void,
                encoded_proof_ptr: *const u8,
                encoded_proof_len: usize,
                public_values_ptr: *mut *mut u8,
                public_values_len: *mut usize,
            ) -> i32 {
                unsafe {
                    $crate::ffi::verify::<$verifier>(
                        handle,
                        encoded_proof_ptr,
                        encoded_proof_len,
                        public_values_ptr,
                        public_values_len,
                    )
                }
            }

            /// See `ere_verifier_core::ffi::free`.
            ///
            /// # Safety
            ///
            /// See `ere_verifier_core::ffi::free`.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn [<ere_verifier_ $zkvm _free>](handle: *mut core::ffi::c_void) {
                unsafe { $crate::ffi::free::<$verifier>(handle) }
            }

            /// See `ere_verifier_core::ffi::bytes_free`.
            ///
            /// # Safety
            ///
            /// See `ere_verifier_core::ffi::bytes_free`.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn [<ere_verifier_ $zkvm _bytes_free>](ptr: *mut u8, len: usize) {
                unsafe { $crate::ffi::bytes_free(ptr, len) }
            }
        }
    };
}

#[doc(hidden)]
pub use paste;

/// Decodes the program verifying key, constructs a verifier with `new` and writes it into
/// `*output`. On error, `*output` is null. Only a null `output` leaves `*output` unwritten.
///
/// # Safety
///
/// - `encoded_program_vk_ptr` must point to `encoded_program_vk_len` readable bytes, or be null
///   when `encoded_program_vk_len == 0`.
/// - `output` must be null or writable.
pub unsafe fn new<V: zkVMVerifier>(
    new: fn(V::ProgramVk) -> V,
    encoded_program_vk_ptr: *const u8,
    encoded_program_vk_len: usize,
    output: *mut *mut c_void,
) -> i32 {
    guard(|| {
        if output.is_null() {
            return ERE_ERR_NULL_PTR;
        }
        unsafe { *output = ptr::null_mut() };

        let Some(encoded_program_vk) =
            (unsafe { as_slice(encoded_program_vk_ptr, encoded_program_vk_len) })
        else {
            return ERE_ERR_NULL_PTR;
        };
        let Ok(program_vk) = V::ProgramVk::decode_from_slice(encoded_program_vk) else {
            return ERE_ERR_DECODE_PROGRAM_VK;
        };

        let verifier = Box::new(new(program_vk));
        unsafe { *output = Box::into_raw(verifier).cast() };
        ERE_OK
    })
}

/// Decodes and verifies the proof, and accepts it only for exit code 0. On success, writes the
/// public values into `*public_values_ptr` and `*public_values_len`. Empty public values are a null
/// pointer and length zero. The caller releases the buffer with [`bytes_free`]. On error, both
/// outputs are null and zero. Only a null output leaves both unwritten.
///
/// # Safety
///
/// - `handle` must be null or a live handle from [`new`] of the same `V`.
/// - `encoded_proof_ptr` must point to `encoded_proof_len` readable bytes, or be null when
///   `encoded_proof_len == 0`.
/// - `public_values_ptr` and `public_values_len` must be null or writable.
pub unsafe fn verify<V: zkVMVerifier>(
    handle: *const c_void,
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
        let Ok(proof) = V::Proof::decode_from_slice(encoded_proof) else {
            return ERE_ERR_DECODE_PROOF;
        };

        let verifier = unsafe { &*handle.cast::<V>() };
        let public_values = match verifier.verify_any_exit_code(&proof) {
            Ok((ExitCode(0), public_values)) => public_values.0,
            Ok(_) | Err(_) => return ERE_ERR_VERIFY,
        };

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

/// Releases a handle from [`new`]. A null handle is a no-op.
///
/// # Safety
///
/// `handle` must be null or a live handle from [`new`] of the same `V`.
pub unsafe fn free<V: zkVMVerifier>(handle: *mut c_void) {
    guard(|| {
        if !handle.is_null() {
            drop(unsafe { Box::from_raw(handle.cast::<V>()) });
        }
        ERE_OK
    });
}

/// Releases a buffer from [`verify`]. A null pointer or length zero is a no-op.
///
/// # Safety
///
/// `ptr` and `len` must be an unmodified pair from [`verify`] that is not freed, or `ptr` must be
/// null.
pub unsafe fn bytes_free(ptr: *mut u8, len: usize) {
    guard(|| {
        if !ptr.is_null() && len != 0 {
            drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(ptr, len)) });
        }
        ERE_OK
    });
}

/// Gives the slice of a `(ptr, len)` pair. `(NULL, 0)` is the empty slice. `(NULL, len > 0)` and
/// `len > isize::MAX` give `None`.
///
/// # Safety
///
/// A non-null `ptr` must point to `len` readable bytes that do not change for the lifetime `'a`.
unsafe fn as_slice<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        Some(&[])
    } else if ptr.is_null() || len > isize::MAX as usize {
        None
    } else {
        Some(unsafe { slice::from_raw_parts(ptr, len) })
    }
}

/// Runs `body` and returns [`ERE_ERR_PANIC`] when it panics.
fn guard(body: impl FnOnce() -> i32) -> i32 {
    // Each body clears its outputs before any call that can panic and writes its results last, so
    // a caught panic leaves the outputs of a failure.
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(ERE_ERR_PANIC)
}
