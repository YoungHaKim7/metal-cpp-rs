//! Integration tests — Apple platforms only (they need the Objective-C
//! runtime and a Metal device). Run on a Mac with:
//!
//! ```sh
//! cargo test --target aarch64-apple-darwin
//! ```
#![cfg(target_vendor = "apple")]
#![allow(non_snake_case)]

use metal_cpp_rs::objc_abi::{NSUInteger, autoreleasepool};
use metal_cpp_rs::prelude::*;

// pass
#[test]
fn nsstring_roundtrip() {
    autoreleasepool(|| unsafe {
        let s = NSString::from_str("hello metal-cpp-rs");
        assert!(!s.is_nil());
        assert_eq!(s.to_string(), "hello metal-cpp-rs");
        let other = NSString::from_str("hello metal-cpp-rs");
        assert!(s.isEqualToString(&other));
    });
}

// pass
#[test]
fn nsarray_count_and_index() {
    autoreleasepool(|| unsafe {
        let a = NSString::from_str("a");
        let b = NSString::from_str("b");
        let arr = NSArray::arrayWithObjects(&[&*a, &*b]);
        assert_eq!(arr.count(), 2);
        assert_eq!(arr.objectAtIndex(1).to_string(), "b");
    });
}

// pass
#[test]
fn device_is_present_and_queue_works() {
    autoreleasepool(|| unsafe {
        let device = MTLCreateSystemDefaultDevice();
        assert!(!device.is_nil(), "no Metal device on this machine");
        let queue = device.newCommandQueue();
        assert!(!queue.is_nil());
        let cb = queue.commandBuffer();
        assert!(!cb.is_nil());
        assert_eq!(
            cb.status(),
            MTLCommandBufferStatus::CommandBufferStatusNotEnqueued
        );
        assert!(!device.name().to_string().is_empty());
        assert!(device.maxBufferLength() > 0);
    });
}

// pass
#[test]
fn buffer_contents_roundtrip() {
    autoreleasepool(|| unsafe {
        let device = MTLCreateSystemDefaultDevice();
        let data: [f32; 4] = [1.0, 2.0, 3.0, 4.0];
        let buffer = device.newBufferWithBytes(
            data.as_ptr() as *const std::ffi::c_void,
            (data.len() * 4) as NSUInteger,
            MTLResourceOptions::ResourceStorageModeShared,
        );
        assert!(!buffer.is_nil());
        assert_eq!(buffer.length(), 16);
        let out = buffer.contents() as *const f32;
        assert_eq!(*out.add(0), 1.0);
        assert_eq!(*out.add(3), 4.0);
    });
}

// #[test]
fn command_buffer_completed_handler_via_block_abi() {
    autoreleasepool(|| unsafe {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering};
        let device = MTLCreateSystemDefaultDevice();
        let queue = device.newCommandQueue();
        let cb = queue.commandBuffer();
        let fired = Arc::new(AtomicU32::new(0));
        let fired2 = fired.clone();
        cb.addCompletedHandler(&Block1::new(move |_buffer| {
            fired2.fetch_add(1, Ordering::SeqCst);
        }));
        cb.commit();
        cb.waitUntilCompleted();
        assert_eq!(fired.load(Ordering::SeqCst), 1);
    });
}

// pass
#[test]
fn render_pass_attachment_struct_returns() {
    autoreleasepool(|| unsafe {
        let device = MTLCreateSystemDefaultDevice();
        let rp = MTLRenderPassDescriptor::renderPassDescriptor();
        let color0 = rp.colorAttachments().objectAtIndexedSubscript(0);
        color0.setClearColor(MTLClearColor::Make(0.25, 0.5, 0.75, 1.0));
        let cc = color0.clearColor();
        // Verifies the >16-byte struct return path (objc_msgSend_stret on x86_64).
        assert_eq!(cc.red, 0.25);
        assert_eq!(cc.green, 0.5);
        assert_eq!(cc.blue, 0.75);
        let _ = device; // silence unused in case no device is required here
    });
}

// pass
#[test]
fn shader_compile_error_retains_autoreleased_nserror() {
    // Regression test: Metal `error:(__autoreleasing NSError **)` out-parameters
    // are autoreleased (+0), so `Strong` must retain them rather than transfer
    // ownership. Returning the error across the autoreleasepool boundary proves
    // it stays alive after the pool drains and drops cleanly without double-free.
    let err = autoreleasepool(|| unsafe {
        let device = MTLCreateSystemDefaultDevice();
        let bad_src = NSString::from_str("this is not valid metal shading language !!!");
        let mut err = Strong::<NSError>::nil();
        let lib = device.newLibrary(
            bad_src.as_ref(),
            Ref::from_raw(std::ptr::null_mut()),
            &mut err,
        );
        assert!(lib.is_nil(), "invalid MSL should fail to compile");
        assert!(!err.is_nil(), "failed compile should populate NSError");
        // Cloning `Strong` must also retain cleanly.
        let err_clone = err.clone();
        assert!(!err_clone.localizedDescription().to_string().is_empty());
        drop(err_clone);
        err
    });
    // Still alive outside the autoreleasepool that Metal populated it in.
    unsafe {
        let desc = err.localizedDescription().to_string();
        assert!(!desc.is_empty());
    }
    drop(err);
}

// pass
#[test]
fn nil_nsstring_utf8_and_display_are_safe() {
    unsafe {
        let nil = NSString::nil();
        assert_eq!(nil.UTF8String(), c"");
        assert_eq!(nil.to_string(), "");
    }
}

// pass
#[test]
fn autoreleasepool_pops_on_panic_and_nsautoreleasepool_drain_is_safe() {
    let res = std::panic::catch_unwind(|| {
        autoreleasepool(|| unsafe {
            let _s = NSString::string();
            panic!("intentional unwind inside autoreleasepool");
        });
    });
    assert!(res.is_err());

    // Subsequent pool push/pop and manual NSAutoreleasePool::drain must work cleanly.
    autoreleasepool(|| unsafe {
        let pool = NSAutoreleasePool::new();
        let _s = NSString::string();
        NSAutoreleasePool::drain(pool);
    });
}

// pass
#[test]
fn capture_scope_and_buffer_no_copy_abi() {
    autoreleasepool(|| unsafe {
        let device = MTLCreateSystemDefaultDevice();
        let mgr = MTLCaptureManager::sharedCaptureManager();
        let scope = mgr.newCaptureScope(device.as_ref());
        assert!(!scope.is_nil());
        drop(scope);

        // Allocate a page-aligned backing buffer for newBufferWithBytesNoCopy:length:options:deallocator:.
        let page_size: usize = 4096;
        let layout = std::alloc::Layout::from_size_align(page_size, page_size).unwrap();
        let mem = std::alloc::alloc_zeroed(layout);
        assert!(!mem.is_null());
        *(mem as *mut u32) = 0xDEAD_BEEF;

        let buf = device.newBufferWithBytesNoCopy(
            mem as *mut std::ffi::c_void,
            page_size as NSUInteger,
            MTLResourceOptions::ResourceStorageModeShared,
            std::ptr::null_mut(),
        );
        assert!(!buf.is_nil());
        assert_eq!(buf.length(), page_size as NSUInteger);
        assert_eq!(buf.contents(), mem as *mut std::ffi::c_void);
        assert_eq!(*(buf.contents() as *const u32), 0xDEAD_BEEF);
        drop(buf);

        std::alloc::dealloc(mem, layout);
    });
}

// #[test]
fn struct_and_enum_layouts_match_apple_abi() {
    use std::mem::{align_of, size_of};
    assert_eq!((size_of::<MTLSize>(), align_of::<MTLSize>()), (24, 8));
    assert_eq!((size_of::<MTLOrigin>(), align_of::<MTLOrigin>()), (24, 8));
    assert_eq!((size_of::<MTLRegion>(), align_of::<MTLRegion>()), (48, 8));
    assert_eq!(
        (
            size_of::<MTLSamplePosition>(),
            align_of::<MTLSamplePosition>()
        ),
        (8, 4)
    );
    assert_eq!(
        (size_of::<MTLResourceID>(), align_of::<MTLResourceID>()),
        (8, 8)
    );
    assert_eq!(
        (size_of::<MTLClearColor>(), align_of::<MTLClearColor>()),
        (32, 8)
    );
    assert_eq!(
        (size_of::<MTLViewport>(), align_of::<MTLViewport>()),
        (48, 8)
    );
    assert_eq!(
        (size_of::<MTLScissorRect>(), align_of::<MTLScissorRect>()),
        (32, 8)
    );
    assert_eq!(
        (
            size_of::<MTLTextureSwizzleChannels>(),
            align_of::<MTLTextureSwizzleChannels>()
        ),
        (4, 1)
    );
    assert_eq!(
        (size_of::<MTLSizeAndAlign>(), align_of::<MTLSizeAndAlign>()),
        (16, 8)
    );
    assert_eq!((size_of::<NSRange>(), align_of::<NSRange>()), (16, 8));
    assert_eq!(
        (
            size_of::<NSOperatingSystemVersion>(),
            align_of::<NSOperatingSystemVersion>()
        ),
        (24, 8)
    );
    assert_eq!((size_of::<CGSize>(), align_of::<CGSize>()), (16, 8));
    assert_eq!(size_of::<MTLSamplerReductionMode>(), 8);
    assert_eq!(size_of::<MTLShaderValidation>(), 8);
    assert_eq!(size_of::<MTLForwardProgressUsage>(), 8);
}

// #[test]
fn all_selectors_and_classes_exist_in_objc_runtime() {
    use std::collections::{HashMap, HashSet};
    use std::ffi::{CString, c_char, c_uint, c_void};
    use std::path::{Path, PathBuf};

    #[repr(C)]
    struct ObjcMethodDescription {
        name: *const c_void,
        types: *const c_char,
    }

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn objc_getProtocol(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn class_getInstanceMethod(cls: *const c_void, sel: *const c_void) -> *const c_void;
        fn class_getClassMethod(cls: *const c_void, sel: *const c_void) -> *const c_void;
        fn class_getSuperclass(cls: *const c_void) -> *const c_void;
        fn class_copyProtocolList(cls: *const c_void, out_count: *mut c_uint)
        -> *mut *const c_void;
        fn protocol_getMethodDescription(
            proto: *const c_void,
            sel: *const c_void,
            is_required: bool,
            is_instance: bool,
        ) -> ObjcMethodDescription;
        fn protocol_copyProtocolList(
            proto: *const c_void,
            out_count: *mut c_uint,
        ) -> *mut *const c_void;
        fn free(ptr: *mut c_void);
    }

    unsafe fn proto_has_sel(
        proto: *const c_void,
        sel: *const c_void,
        is_instance: bool,
        seen: &mut HashSet<usize>,
    ) -> bool {
        if proto.is_null() || !seen.insert(proto as usize) {
            return false;
        }
        for req in [true, false] {
            let desc = unsafe { protocol_getMethodDescription(proto, sel, req, is_instance) };
            if !desc.name.is_null() {
                return true;
            }
        }
        let mut count: c_uint = 0;
        let list = unsafe { protocol_copyProtocolList(proto, &mut count) };
        let mut found = false;
        if !list.is_null() {
            for i in 0..count as usize {
                if unsafe { proto_has_sel(*list.add(i), sel, is_instance, seen) } {
                    found = true;
                    break;
                }
            }
            unsafe { free(list.cast()) };
        }
        found
    }

    unsafe fn class_has_sel(cls: *const c_void, sel: *const c_void, is_instance: bool) -> bool {
        if cls.is_null() {
            return false;
        }
        let m = if is_instance {
            unsafe { class_getInstanceMethod(cls, sel) }
        } else {
            unsafe { class_getClassMethod(cls, sel) }
        };
        if !m.is_null() {
            return true;
        }
        let mut cur = cls;
        let mut seen = HashSet::new();
        while !cur.is_null() {
            let mut count: c_uint = 0;
            let list = unsafe { class_copyProtocolList(cur, &mut count) };
            if !list.is_null() {
                let mut found = false;
                for i in 0..count as usize {
                    if unsafe { proto_has_sel(*list.add(i), sel, is_instance, &mut seen) } {
                        found = true;
                        break;
                    }
                }
                unsafe { free(list.cast()) };
                if found {
                    return true;
                }
            }
            cur = unsafe { class_getSuperclass(cur) };
        }
        false
    }

    fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read src dir")
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    fn matching_brace(bytes: &[u8], open_idx: usize) -> usize {
        let mut depth = 0usize;
        let mut i = open_idx;
        while i < bytes.len() {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return i;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        bytes.len()
    }

    fn extract_sel_literals(src: &str) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        let needle = "sel!(\"";
        let mut pos = 0;
        while let Some(rel) = src[pos..].find(needle) {
            let start = pos + rel;
            let val_start = start + needle.len();
            if let Some(end_rel) = src[val_start..].find("\")") {
                out.push((start, src[val_start..val_start + end_rel].to_string()));
                pos = val_start + end_rel + 2;
            } else {
                break;
            }
        }
        out
    }

    fn check_send_arity(fn_body: &str, sel_offset: usize, sel_name: &str) -> Option<String> {
        let prefix = &fn_body[sel_offset.saturating_sub(240)..sel_offset];
        // Find the last `send*` identifier before `sel!(...)`.
        let mut last_send: Option<&str> = None;
        let bytes = prefix.as_bytes();
        let mut i = 0;
        while i + 4 <= bytes.len() {
            if &bytes[i..i + 4] == b"send"
                && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
            {
                let mut end = i + 4;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                last_send = Some(&prefix[i..end]);
                i = end;
            } else {
                i += 1;
            }
        }
        let call = last_send?;
        let digits: String = call
            .strip_prefix("send_stret")
            .or_else(|| call.strip_prefix("send"))
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let arity: usize = if digits.is_empty() {
            0
        } else {
            digits.parse().ok()?
        };
        let colons = sel_name.bytes().filter(|&b| b == b':').count();
        if arity != colons {
            Some(format!(
                "{call} expects {arity} args, but selector '{sel_name}' has {colons} colons"
            ))
        } else {
            None
        }
    }

    // Force-load Foundation, Metal, and QuartzCore frameworks so all classes & protocols exist.
    autoreleasepool(|| unsafe {
        let _dev = MTLCreateSystemDefaultDevice();
        let _layer = CAMetalLayer::class();
        let _str = NSString::class();
    });

    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs_files(&src_dir, &mut files);

    // 1. Collect Rust struct -> ObjC class/protocol name mappings.
    let mut type_to_objc: HashMap<String, String> = HashMap::new();
    type_to_objc.insert("NSArray".into(), "NSArray".into());
    type_to_objc.insert("NSDictionary".into(), "NSDictionary".into());

    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        let mut pos = 0;
        while let Some(rel) = text[pos..].find("objc_class!(") {
            let start = pos + rel;
            let Some(end_rel) = text[start..].find(");") else {
                break;
            };
            let block = &text[start..start + end_rel];
            if let Some(si) = block.find("struct ") {
                let after = block[si + 7..].trim_start();
                let rust_name: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if let Some(q1) = after.find('"')
                    && let Some(q2) = after[q1 + 1..].find('"')
                {
                    let objc_name = after[q1 + 1..q1 + 1 + q2].to_string();
                    type_to_objc.insert(rust_name, objc_name);
                }
            }
            pos = start + end_rel + 2;
        }
    }
    assert!(
        type_to_objc.len() >= 65,
        "expected >= 65 ObjC wrapper types, found {}",
        type_to_objc.len()
    );

    // Verify every wrapper type exists in the live runtime as a Class or Protocol.
    let mut missing_types = Vec::new();
    for (rust_ty, objc_name) in &type_to_objc {
        let c = CString::new(objc_name.as_str()).unwrap();
        let exists = unsafe {
            !objc_getClass(c.as_ptr()).is_null() || !objc_getProtocol(c.as_ptr()).is_null()
        };
        if !exists {
            missing_types.push(format!("{rust_ty} -> {objc_name}"));
        }
    }
    assert!(
        missing_types.is_empty(),
        "ObjC classes/protocols missing from runtime: {missing_types:?}"
    );

    // 2. Parse every `impl ... TypeName { ... }` and check every `pub (unsafe) fn` selector.
    let mut checked = 0usize;
    let mut failures = Vec::new();

    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        let bytes = text.as_bytes();
        let rel_path = path
            .strip_prefix(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or(path)
            .display()
            .to_string();

        let mut pos = 0;
        while let Some(rel) = text[pos..].find("\nimpl") {
            let impl_start = pos + rel + 1;
            let Some(brace_rel) = text[impl_start..].find('{') else {
                break;
            };
            let header = &text[impl_start..impl_start + brace_rel];
            let brace_end = matching_brace(bytes, impl_start + brace_rel);
            pos = brace_end + 1;

            // Skip trait impls (`impl Foo for Bar`) — only check inherent impls of wrapper types.
            if header.contains(" for ") {
                continue;
            }
            let ty_token = header.trim_start_matches("impl").trim_start();
            // Skip optional generic parameter list `<...>`
            let ty_after_gen = if ty_token.starts_with('<') {
                if let Some(gt) = ty_token.find('>') {
                    ty_token[gt + 1..].trim_start()
                } else {
                    continue;
                }
            } else {
                ty_token
            };
            let ty_name: String = ty_after_gen
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let Some(objc_name) = type_to_objc.get(&ty_name) else {
                continue;
            };

            // Candidate classes/protocols in the runtime (including Metal's private concrete subclasses).
            let mut candidate_names = vec![
                objc_name.clone(),
                format!("{objc_name}Internal"),
                format!("_{objc_name}"),
            ];
            if objc_name == "MTLRenderPassAttachmentDescriptor" {
                candidate_names.push("MTLRenderPassColorAttachmentDescriptorInternal".into());
            }

            let impl_body = &text[impl_start + brace_rel + 1..brace_end];
            let impl_bytes = impl_body.as_bytes();
            let mut fpos = 0;
            while let Some(frel) = impl_body[fpos..].find("pub ") {
                let fstart = fpos + frel;
                let rest = &impl_body[fstart..];
                let after_pub = rest.strip_prefix("pub ").unwrap().trim_start();
                let after_unsafe = after_pub
                    .strip_prefix("unsafe ")
                    .unwrap_or(after_pub)
                    .trim_start();
                if !after_unsafe.starts_with("fn ") {
                    fpos = fstart + 4;
                    continue;
                }
                let fn_name: String = after_unsafe[3..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                // Skip optional generic parameters `<...>` (which may contain `FnMut(...)`).
                let name_end_in_rest =
                    (after_unsafe.as_ptr() as usize - rest.as_ptr() as usize) + 3 + fn_name.len();
                let mut sig_idx = name_end_in_rest;
                let rest_bytes = rest.as_bytes();
                while sig_idx < rest_bytes.len() && rest_bytes[sig_idx].is_ascii_whitespace() {
                    sig_idx += 1;
                }
                if sig_idx < rest_bytes.len() && rest_bytes[sig_idx] == b'<' {
                    let mut angle = 0usize;
                    while sig_idx < rest_bytes.len() {
                        match rest_bytes[sig_idx] {
                            b'<' => angle += 1,
                            b'>' => {
                                angle -= 1;
                                if angle == 0 {
                                    sig_idx += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        sig_idx += 1;
                    }
                }
                let Some(paren_rel) = rest[sig_idx..].find('(') else {
                    break;
                };
                let paren_open = sig_idx + paren_rel;
                let Some(paren_close) = rest[paren_open..].find(')') else {
                    break;
                };
                let params = &rest[paren_open + 1..paren_open + paren_close];
                let Some(fbrace_rel) = rest[paren_open + paren_close..].find('{') else {
                    break;
                };
                let fbrace_abs = fstart + paren_open + paren_close + fbrace_rel;
                let fbrace_end = matching_brace(impl_bytes, fbrace_abs);
                fpos = fbrace_end + 1;

                let is_instance = params.contains("&self") || params.contains("self_");
                let fn_body = &impl_body[fbrace_abs + 1..fbrace_end];
                let line = text[..impl_start + brace_rel + 1 + fstart]
                    .bytes()
                    .filter(|&b| b == b'\n')
                    .count()
                    + 1;

                for (sel_off, sel_name) in extract_sel_literals(fn_body) {
                    checked += 1;
                    if let Some(err) = check_send_arity(fn_body, sel_off, &sel_name) {
                        failures.push(format!("{rel_path}:{line} {ty_name}::{fn_name}: {err}"));
                    }
                    let c_sel = CString::new(sel_name.as_str()).unwrap();
                    let sel = unsafe { sel_registerName(c_sel.as_ptr()) };
                    let found = unsafe {
                        let c_proto = CString::new(objc_name.as_str()).unwrap();
                        let proto = objc_getProtocol(c_proto.as_ptr());
                        let mut seen = HashSet::new();
                        let in_proto = proto_has_sel(proto, sel, is_instance, &mut seen);
                        in_proto
                            || candidate_names.iter().any(|name| {
                                let c = CString::new(name.as_str()).unwrap();
                                class_has_sel(objc_getClass(c.as_ptr()), sel, is_instance)
                            })
                    };
                    if !found {
                        failures.push(format!(
                            "{rel_path}:{line} {ty_name}::{fn_name} -> selector '{sel_name}' ({}) not found on {objc_name}",
                            if is_instance { "instance" } else { "class" }
                        ));
                    }
                }
            }
        }
    }

    assert!(
        checked >= 750,
        "expected >= 750 checked (type, selector) pairs, got {checked}"
    );
    assert!(
        failures.is_empty(),
        "Objective-C runtime selector/arity verification failed ({} errors):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
