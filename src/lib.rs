//! # metal-cpp-rs
//!
//! A Rust conversion of Apple's [metal-cpp](https://github.com/apple/metal-cpp)
//! (macOS 27 / iOS 27 SDK era, Metal 4) implemented **concretely against the
//! Objective-C ABI** — the same approach metal-cpp itself uses when it bridges
//! C++ to the Objective-C runtime.
//!
//! ## How it works
//!
//! metal-cpp wraps every Metal class in a C++ class whose inline methods call
//! `objc_msgSend` with the exact Objective-C selector strings registered in
//! `MTLHeaderBridge.hpp` / `NSPrivate.hpp`. This crate does the same from Rust:
//!
//! * [`objc_abi`] declares the raw runtime ABI (`objc_msgSend`,
//!   `objc_msgSend_stret`, `objc_getClass`, `sel_registerName`,
//!   retain/release/autorelease, autorelease pool push/pop) via plain
//!   `unsafe extern "C"` — zero dependencies.
//! * Every wrapper method uses the **exact selector string** that metal-cpp's
//!   `_MTL_PRIVATE_SEL` call sites resolve to (e.g. `MTL::Device::newBuffer`
//!   sends `"newBufferWithLength:options:"`), so the ABI is 1:1 with the
//!   upstream C++ implementation.
//! * Struct layouts ([`metal::types`]) are `#[repr(C)]` mirrors of the packed
//!   C++ structs (`_MTL_PACKED`).
//! * Enum discriminants ([`metal::enums`]) are the exact values from the
//!   metal-cpp headers (e.g. `MTLPixelFormat::PixelFormatBGRA8Unorm = 80`).
//! * x86_64-specific ABI details are handled: `objc_msgSend_stret` for
//!   struct returns larger than 16 bytes, and the `BOOL` type difference
//!   between arm64 (`bool`) and x86_64 (`signed char`).
//! * [`blocks`] implements ObjC **block literals** by hand
//!   (`_NSConcreteStackBlock`, `_Block_copy`, copy/dispose helpers), which
//!   enables completion-handler APIs such as `addCompletedHandler:` or
//!   `newLibraryWithSource:options:completionHandler:`.
//! * Ownership follows metal-cpp's `NS::RetainPtr` / `NS::TransferPtr`
//!   conventions: methods that create objects return
//!   [`Strong`](objc_abi::Strong) (owning, releases on drop), property getters
//!   return [`Ref`](objc_abi::Ref) (non-owning view, like the raw C++ pointer
//!   metal-cpp returns — unchecked for lifetime, so keep the owning object or
//!   autorelease pool alive while dereferencing it).
//!
//! ## Coverage vs upstream metal-cpp (382.5.3 / macOS 27 SDK)
//!
//! This crate covers the core Foundation (`NSObject`, `NSString`, `NSArray`,
//! `NSDictionary`, `NSNumber`, `NSProcessInfo`, `NSNotification*`, `NSBundle`,
//! `NSError`, `NSURL`, `NSAutoreleasePool`), QuartzCore (`CAMetalLayer`,
//! `CAMetalDrawable`), and Metal 1–3 surface (69 Objective-C classes/protocols,
//! 84 enums, and macOS 26/27 enum variants and properties such as
//! `MTLPixelFormat::PixelFormatRGB32Float`, `MTLLanguageVersion::LanguageVersion4_1`,
//! `MTLGPUFamily::GPUFamilyMetal4`, `MTLForwardProgressUsage`, and
//! `MTLTexture::minLOD`).
//!
//! Not yet wrapped: the Metal 4 `MTL4*` command/allocator/compiler classes,
//! `MetalFX`, ray-tracing acceleration structures / intersection tables,
//! mesh-shader / indirect command buffers, residency sets, and `MTLBinaryArchive`
//! `add*` builders. The public [`objc_class!`], [`class!`], and [`sel!`] macros
//! allow downstream code to declare additional Objective-C wrappers against the
//! same ABI layer.
//!
//! ## Platform
//!
//! Apple platforms only (macOS 10.11+ / iOS 8+ APIs; Metal 4 / macOS 26–27
//! enums and properties require matching OS versions at runtime). The crate
//! links `libobjc` plus the `Foundation`, `Metal` and `QuartzCore` frameworks.
//! `cargo check` works on any host; building and running the examples requires
//! a Mac.
//!
//! ## Version
//!
//! Crate version `0.1.1` — Rust 1.100.1 stable, edition 2024
//! (`rust-version = "1.100.1"`).
//! # how Metal / C++ (metal-cpp) handles reference counting?
//! - `metal-cpp` **mirrors Objective-C Manual Retain-Release (MRR) directly in C++**,
//!   requiring explicit `retain()` and `release()` calls on Metal object pointers,
//!   alongside `NS::AutoreleasePool` for autoreleased objects.
//! - Because `metal-cpp` is a header-only C++ wrapper over Objective-C Metal classes
//!   (without Objective-C's Automatic Reference Counting), every `MTL::*`
//!   and `NS::*` pointer wraps an underlying Objective-C object.
//! ## Core Ownership Rules in 'metal-cpp'
//!
//! - **Owned objects** (`new*` / `alloc()`): Functions starting with `new` (e.g.,
//!
//! - **Base class methods**: All `MTL::*` classes inherit from `NS::Referencing<T>`,
//!   which provides `->retain()`, `->release(), ->autorelease()`, and `->retainCount()`.
//!
//! ## Managing Autorelease Pools
//!
//! - Every thread executing `metal-cpp` calls—especially your main render
//!   loop—must have an active `NS::AutoreleasePool` to prevent autoreleased objects
//!   (like `MTL::CommandBuffer` or `CA::MetalDrawable`) from leaking.
//!
//! ```cpp
//! // Create a pool per frame in your render loop
//! NS::AutoreleasePool* pool = NS::AutoreleasePool::alloc()->init();
//!
//! MTL::CommandBuffer* cmdBuffer = commandQueue->commandBuffer(); // Autoreleased
//! // ... encode commands and commit ...
//!
//! pool->release(); // Drains the pool and releases cmdBuffer
//! ```
//!
//! ## Safe RAII Wrappers (`NS::SharedPtr`)
//!
//! - To avoid manual `->release()` calls and prevent leaks during early returns
//!   or exceptions, metal-cpp provides `NS::SharedPtr<T>` (in `Foundation/NSSharedPtr.hpp`):
//!   • `NS::TransferPtr(ptr)`: Wraps an already-owned (**+1**) object (like from `newBuffer()`)
//!   without incrementing its retain count, calling `->release()` when the `SharedPtr` goes out of scope.
//!   • `NS::RetainPtr(ptr)`: Wraps an unowned/autoreleased object (like from `commandBuffer()`)
//!   by calling `->retain()` on construction and `->release()` on destruction.
//! ```cpp
//! // Automatically releases when `buffer` goes out of scope
//! NS::SharedPtr<MTL::Buffer> buffer = NS::TransferPtr(
//! device->newBuffer(1024, MTL::ResourceStorageModeShared)
//! );
//! ```
//!
//! ### AI 다른거 질문하기
//! - Would you like to see how to wrap `metal-cpp` pointers for **Rust FFI** (`Drop` / `Clone` traits),
//!   or look at a full **render loop lifecycle example**
//!
//! ## See Also
//! - The following may also be of interest:
//!  - There are similar memory management rules for Core Foundation objects
//!    (see [Memory Management Programming Guide for Core Foundation](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFMemoryMgmt/CFMemoryMgmt.html)).
//!  - [Core Foundation Design Concepts](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFDesignConcepts/CFDesignConcepts.html)
//!  - [Advanced Memory Management Programming Guide](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MemoryMgmt/Articles/MemoryMgmt.html)
//!
//! # Cocoa manages object lifetimes using object ownership
//! - **Cocoa manages object lifetimes using object ownership implemented via reference counting**.
//!   An object stays in memory as long as at least one owner claims it, and is deallocated (`dealloc`)
//!   when its reference count drops to zero.
//!
//! ## Core Ownership Rules
//!
//! - **Taking ownership**: You take ownership of an object
//!   when you create it using a method starting with `alloc`, `new`, or `copy` (or `mutableCopy`),
//!   or when you send it a `retain` message.
//! - **Relinquishing ownership**: You must balance every ownership action
//!   with a `release` or `autorelease` message when you are done with the object.
//! - **Non-owned objects**: Objects returned by convenience constructors
//!   or properties without `alloc`/`new`/`copy`/`retain` are not owned by you, though you can retain them if you need them to outlive the current scope.
//! - [Apple Developer | Memory Management Policy](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MemoryMgmt/Articles/mmRules.html)
//!
//! ## MRR vs. ARC
//!
//! - **Manual Retain-Release (MRR)**: You explicitly write `retain`, `release`, and `autorelease` calls,
//!   and release owned instance variables inside `-dealloc`. Unbalanced calls cause leaks or dangling pointers.
//! - **Automatic Reference Counting (ARC)**: Enabled by default in modern Xcode,
//!   the compiler automatically inserts `retain`, `release`,
//!   and `autorelease` calls at compile time and forbids calling them manually. As documented in Apple's [Object ownership](https://developer.apple.com/library/archive/documentation/General/Conceptual/DevPedia-CocoaCore/ObjectOwnership.html) guide, ARC relies on strong references (the default, keeping objects alive) and weak references (`__weak` or `weak`, which do not keep objects alive and automatically become `nil` upon deallocation).
//!
//! ## Common Pitfalls
//!
//! - **Strong reference cycles (retain cycles)**: Two objects holding strong references
//!   to each other prevent either from reaching a zero retain count;
//!   break cycles by making one reference `weak` (such as a delegate or parent back-reference).
//! - **Autorelease pools**: `autorelease` defers a `release` until the current `@autoreleasepool` block drains,
//!   which is useful when returning newly created objects or limiting peak memory in tight loops.
//! - **Core Foundation bridging**: Core Foundation functions follow
//!   the Create Rule (`CFRetain` / `CFRelease` for functions containing `Create` or `Copy`)
//!   and require explicit bridge casts (`__bridge`, `__bridge_retained`,` __bridge_transfer`)
//!   when crossing between Objective-C/ARC and Core Foundation.
//!   - [https://leopard-adc.pepas.com/documentation/Cocoa/Conceptual/MemoryMgmt/Articles/mmCFObjects.html](https://leopard-adc.pepas.com/documentation/Cocoa/Conceptual/MemoryMgmt/Articles/mmCFObjects.html)
//!
//! ### AI 추가 질문하기
//! - For deeper details on ownership semantics, see Apple's Memory Management Policy
//!   or community explanations on Stack Overflow.
//!
//! - Would you like to look into **ARC bridge casts** with Core Foundation,
//!   **strong reference cycles** in blocks/delegates, or how **Metal / C++ (metal-cpp)** handles reference counting?
//! - [https://stackoverflow.com/questions/6578/understanding-reference-counting-with-cocoa-and-objective-c](https://stackoverflow.com/questions/6578/understanding-reference-counting-with-cocoa-and-objective-c)
//! - [https://developer.apple.com/library/archive/documentation/General/Conceptual/DevPedia-CocoaCore/ObjectOwnership.html](https://developer.apple.com/library/archive/documentation/General/Conceptual/DevPedia-CocoaCore/ObjectOwnership.html)
//! - [https://fullonrager.github.io/rys-objective-c-tutorial-archive/memory-management.html](https://fullonrager.github.io/rys-objective-c-tutorial-archive/memory-management.html)

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(
    clippy::too_many_arguments,
    clippy::missing_safety_doc,
    clippy::new_without_default
)]

pub mod blocks;
pub mod foundation;
pub mod metal;
pub mod objc_abi;
pub mod quartz_core;

/// Everything you typically need in scope, mirroring the flat namespace of
/// `Metal/Metal.hpp` + `Foundation/Foundation.hpp` + `QuartzCore/QuartzCore.hpp`.
pub mod prelude {
    pub use crate::blocks::{Block0, Block1, Block2};
    pub use crate::foundation::*;
    pub use crate::metal::*;
    pub use crate::objc_abi::{Class, Obj, Ref, Sel, Strong, autoreleasepool};
    pub use crate::quartz_core::*;
}
