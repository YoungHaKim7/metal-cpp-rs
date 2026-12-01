//! Hand-rolled Objective-C **block literal** ABI.
//!
//! metal-cpp accepts `void (^)(...)` blocks for completion-handler APIs
//! (`MTL::CommandBuffer::addCompletedHandler`,
//! `MTL::Device::newLibrary(source, options, completionHandler)`,
//! `NS::NotificationCenter::addObserver(name, object, queue, block)`, ...).
//! This module implements the same block ABI from Rust:
//!
//! ```text
//! struct BlockLiteral {           // backed by _NSConcreteStackBlock
//!     isa, flags, reserved,
//!     invoke: fn(block, args...),
//!     descriptor: { reserved, size, copy_helper, dispose_helper },
//!     // captured environment follows the literal
//! }
//! ```
//!
//! # Ownership
//!
//! The captured environment is a heap object holding the Rust closure, and
//! every block referring to it owns one reference to it: the stack block
//! ([`Block0`] / [`Block1`] / [`Block2`] value) while it lives, and every
//! heap copy the runtime makes of it. `_Block_copy` is what escaping APIs
//! call before they keep a block; the copy helper in the descriptor hands
//! the copy a reference of its own, so one stack block can be copied any
//! number of times and each copy disposes of exactly its own reference.
//! The closure runs when the last reference goes away: when the `Block`
//! value is dropped uncopied just as when the final heap copy is released.
//!
//! The copy and dispose helpers only move a reference count, so they do
//! not depend on the closure's type: one static [`BlockDescriptor`] serves
//! every block this module creates. The closure's destructor travels in the
//! environment behind a type-erased function pointer ([`Env::free`]).
//!
//! # Lifetimes and threads
//!
//! A block is a *stack* block: the pointer from `as_raw` is valid only
//! while the `Block` value is alive and must not outlive the call it is
//! passed in, unless the callee copies it. The closure must be safe for
//! every thread the API may invoke the block on; like the blocks runtime,
//! this module does not enforce that. Invoking one closure from several
//! threads at once is a data race in its captured state.

use std::{
    ffi::c_void,
    marker::PhantomData,
    mem::size_of,
    sync::atomic::{AtomicUsize, Ordering, fence},
};

use crate::objc_abi::Raw;

const BLOCK_HAS_COPY_DISPOSE: i32 = 1 << 25;
const BLOCK_HAS_DESCRIPTOR: i32 = 1 << 29;

/// `Block_layout` — the literal as the runtime reads it.
#[repr(C)]
struct BlockLiteral {
    isa: *const c_void,
    flags: i32,
    reserved: u32,
    invoke: *const c_void,
    descriptor: *const BlockDescriptor,
}

/// `Block_descriptor_1` — the layout used by blocks with copy/dispose
/// helpers. `Option<fn>` is the nullable C function pointer.
#[repr(C)]
struct BlockDescriptor {
    reserved: usize,
    size: usize,
    copy: Option<unsafe extern "C" fn(*mut BlockLiteral, *const BlockLiteral)>,
    dispose: Option<unsafe extern "C" fn(*mut BlockLiteral)>,
}

/// A block literal plus its single capture, a pointer to the [`Env`]. The
/// runtime copies `size_of::<BlockObj>()` bytes for a heap block, capture
/// included.
#[repr(C)]
struct BlockObj {
    literal: BlockLiteral,
    env: *mut Env,
}

/// The captured environment: a reference count, the boxed closure as an
/// opaque pointer, and the function that drops it.
struct Env {
    /// Owners: the stack block, plus every `Block_copy` of it.
    refs: AtomicUsize,
    /// A `Box<F>`, for whatever `F` the block was created with.
    closure: *mut c_void,
    /// Drops `closure` (instantiated for that same `F`).
    free: unsafe extern "C" fn(*mut c_void),
}

unsafe extern "C" {
    // Blocks runtime (libSystem): concrete class for stack blocks.
    static _NSConcreteStackBlock: c_void;
    fn _Block_copy(block: *const c_void) -> *mut c_void;
    fn _Block_release(block: *const c_void);
}

/// Give up one reference to `env`, dropping the closure with the last one.
///
/// # Safety
/// `env` must come from [`block_type`] and the caller must own a reference
/// to it.
unsafe fn release_env(env: *mut Env) {
    if !env.is_null() && (*env).refs.fetch_sub(1, Ordering::Release) == 1 {
        // Pair with the release above: the drop below must observe every
        // write made by the other owners.
        fence(Ordering::Acquire);
        let env = Box::from_raw(env);
        (env.free)(env.closure);
        drop(env);
    }
}

/// Copy helper (`copy_helper` in the descriptor): the heap copy takes a
/// reference of its own to the environment.
unsafe extern "C" fn copy_helper(dst: *mut BlockLiteral, src: *const BlockLiteral) {
    let env = (*src.cast::<BlockObj>()).env;
    (*env).refs.fetch_add(1, Ordering::Relaxed);
    (*dst.cast::<BlockObj>()).env = env;
}

/// Dispose helper (`dispose_helper` in the descriptor), run by the runtime
/// when a heap copy is released.
unsafe extern "C" fn dispose_helper(block: *mut BlockLiteral) {
    release_env((*block.cast::<BlockObj>()).env);
}

/// The one descriptor every block of this module points at. It holds no
/// per-closure information, so it can be a static instead of being leaked
/// per block.
static DESCRIPTOR: BlockDescriptor = BlockDescriptor {
    reserved: 0,
    size: size_of::<BlockObj>(),
    copy: Some(copy_helper),
    dispose: Some(dispose_helper),
};

/// Defines a block type whose closure takes `($($arg),*)`.
///
/// `$invoke` calls the closure (it is the literal's `invoke` field, which is
/// why it is instantiated for the closure's type) and `$free` drops it.
macro_rules! block_type {
    (
        $(#[$m:meta])*
        $name:ident, ($($arg:ident: $ty:ty),*), $invoke:ident, $free:ident
    ) => {
        $(#[$m])*
        ///
        /// Dropping the value releases its reference to the closure; see
        /// the module docs for how copies share it.
        #[repr(C)]
        pub struct $name<F: FnMut($($ty),*) + 'static> {
            obj: BlockObj,
            /// This value owns the closure, and that is what the `Drop` impl
            /// releases; the field is what tells the type system so.
            closure: PhantomData<Box<F>>,
        }

        /// The literal's `invoke` entry point: calls the closure.
        unsafe extern "C" fn $invoke<F: FnMut($($ty),*) + 'static>(
            block: *mut BlockLiteral,
            $($arg: $ty,)*
        ) {
            let closure = (*(*block.cast::<BlockObj>()).env).closure as *mut F;
            (&mut *closure)($($arg,)*);
        }

        /// [`Env::free`] for `F`: drops the boxed closure.
        unsafe extern "C" fn $free<F>(closure: *mut c_void) {
            drop(Box::from_raw(closure as *mut F));
        }

        impl<F: FnMut($($ty),*) + 'static> $name<F> {
            /// Capture `f` in a new stack block.
            pub fn new(f: F) -> Self {
                let env = Box::into_raw(Box::new(Env {
                    refs: AtomicUsize::new(1),
                    closure: Box::into_raw(Box::new(f)) as *mut c_void,
                    free: $free::<F>,
                }));
                $name {
                    obj: BlockObj {
                        literal: BlockLiteral {
                            isa: std::ptr::addr_of!(_NSConcreteStackBlock),
                            flags: BLOCK_HAS_COPY_DISPOSE | BLOCK_HAS_DESCRIPTOR,
                            reserved: 0,
                            invoke: $invoke::<F> as *const c_void,
                            descriptor: std::ptr::addr_of!(DESCRIPTOR),
                        },
                        env,
                    },
                    closure: PhantomData,
                }
            }

            /// The block, for passing to an Objective-C API that expects a
            /// block of this arity.
            ///
            /// The pointer is valid while `self` lives: the callee must
            /// either only call it or copy it (`Block_copy`).
            pub fn as_raw(&self) -> Raw {
                std::ptr::addr_of!(self.obj) as Raw
            }

            /// `Block_copy` the block and return the heap copy.
            ///
            /// # Safety
            /// The caller must release the copy with [`block_release`]
            /// exactly once.
            pub unsafe fn into_heap_copy(self) -> Raw {
                // # Safety
                // `self.obj` is a live block literal for the duration of
                // the call; dropping `self` below then leaves the copy as
                // the remaining owner of the closure.
                let heap = unsafe { _Block_copy(self.as_raw()) };
                heap
            }
        }

        impl<F: FnMut($($ty),*) + 'static> Drop for $name<F> {
            fn drop(&mut self) {
                // # Safety
                // `self` owns one reference (see `new`).
                unsafe { release_env(self.obj.env) }
            }
        }
    };
}

block_type!(
    /// Rust closure typed as an Objective-C `void (^)(void)` block.
    Block0,
    (),
    invoke0,
    free0
);

block_type!(
    /// Rust closure typed as an Objective-C `void (^)(id)` block.
    Block1,
    (a1: Raw),
    invoke1,
    free1
);

block_type!(
    /// Rust closure typed as an Objective-C `void (^)(id, id)` block.
    Block2,
    (a1: Raw, a2: Raw),
    invoke2,
    free2
);

/// Release a heap block obtained from `into_heap_copy` (`_Block_release`).
///
/// # Safety
/// `block` must be a heap block that the caller owns a reference to, and it
/// must not be used again after this call.
pub unsafe fn block_release(block: Raw) {
    unsafe { _Block_release(block) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };

    /// Counts how many times it is dropped; captured by the closures.
    struct OnDrop(Arc<AtomicUsize>);

    impl Drop for OnDrop {
        fn drop(&mut self) {
            self.0.fetch_add(1, SeqCst);
        }
    }

    /// Call a block the way the runtime does: through its `invoke` field.
    ///
    /// # Safety
    /// `block` must be a live block of this arity.
    unsafe fn call1(block: Raw) {
        let literal = unsafe { &*(block as *const BlockLiteral) };
        let invoke = unsafe {
            std::mem::transmute::<*const c_void, unsafe extern "C" fn(*mut BlockLiteral, Raw)>(
                literal.invoke,
            )
        };
        unsafe { invoke(block as *mut BlockLiteral, std::ptr::null_mut()) };
    }

    unsafe fn call0(block: Raw) {
        let literal = unsafe { &*(block as *const BlockLiteral) };
        let invoke = unsafe {
            std::mem::transmute::<*const c_void, unsafe extern "C" fn(*mut BlockLiteral)>(
                literal.invoke,
            )
        };
        unsafe { invoke(block as *mut BlockLiteral) };
    }

    unsafe fn call2(block: Raw, a1: Raw, a2: Raw) {
        let literal = unsafe { &*(block as *const BlockLiteral) };
        let invoke = unsafe {
            std::mem::transmute::<*const c_void, unsafe extern "C" fn(*mut BlockLiteral, Raw, Raw)>(
                literal.invoke,
            )
        };
        unsafe { invoke(block as *mut BlockLiteral, a1, a2) };
    }

    #[test]
    fn stack_block_calls_its_closure_and_frees_it() {
        let (hits, drops) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let block = {
            let (hits, guard) = (hits.clone(), OnDrop(drops.clone()));
            Block1::new(move |_arg| {
                let _ = &guard;
                hits.fetch_add(1, SeqCst);
            })
        };
        unsafe { call1(block.as_raw()) };
        unsafe { call1(block.as_raw()) };
        assert_eq!(hits.load(SeqCst), 2);
        assert_eq!(
            drops.load(SeqCst),
            0,
            "the closure lives while the block does"
        );

        drop(block);
        assert_eq!(
            drops.load(SeqCst),
            1,
            "an uncopied block must not leak its closure"
        );
    }

    #[test]
    fn every_copy_owns_the_closure_and_it_is_freed_once() {
        let (hits, drops) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (heap_a, heap_b) = {
            let (hits, guard) = (hits.clone(), OnDrop(drops.clone()));
            let block = Block1::new(move |_arg| {
                let _ = &guard;
                hits.fetch_add(1, SeqCst);
            });
            // Copying one stack block twice is what passing it to two
            // escaping APIs does.
            let heap_a = unsafe { _Block_copy(block.as_raw()) };
            let heap_b = unsafe { _Block_copy(block.as_raw()) };
            (heap_a, heap_b)
        };
        assert_eq!(
            drops.load(SeqCst),
            0,
            "two heap copies still own the closure"
        );

        // Each copy is a working block in its own right.
        unsafe { call1(heap_a) };
        unsafe { call1(heap_b) };
        assert_eq!(hits.load(SeqCst), 2);

        unsafe { block_release(heap_a) };
        assert_eq!(drops.load(SeqCst), 0, "one copy is still alive");
        unsafe { block_release(heap_b) };
        assert_eq!(
            drops.load(SeqCst),
            1,
            "the last owner frees the closure exactly once"
        );
    }

    #[test]
    fn arities_pass_their_arguments() {
        let hits = Arc::new(AtomicUsize::new(0));
        let b0 = {
            let hits = hits.clone();
            Block0::new(move || {
                hits.fetch_add(1, SeqCst);
            })
        };
        unsafe { call0(b0.as_raw()) };
        assert_eq!(hits.load(SeqCst), 1);

        // The arguments are kept as `usize`: raw pointers are not `Send`,
        // and the `Arc` has to be.
        let seen = Arc::new(std::sync::Mutex::new(Vec::<(usize, usize)>::new()));
        let b2 = {
            let seen = seen.clone();
            Block2::new(move |a1, a2| seen.lock().unwrap().push((a1 as usize, a2 as usize)))
        };
        let (x, y) = (0x1234usize, 0x5678usize);
        unsafe { call2(b2.as_raw(), x as Raw, y as Raw) };
        assert_eq!(*seen.lock().unwrap(), vec![(x, y)]);
    }
}
