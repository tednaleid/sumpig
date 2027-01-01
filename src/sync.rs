// ABOUTME: Asks macOS whether the sync provider (Dropbox, iCloud) excludes an entry from sync.
// ABOUTME: Covers entries excluded by provider ignore rules and by per-entry markers alike.

use std::path::Path;

/// Returns true if the sync provider has excluded this entry from sync.
///
/// Returns false when macOS has no answer, which is the case for entries outside a synced
/// folder, entries inside a package (the package carries the status), and unreadable entries.
#[cfg(target_os = "macos")]
pub fn is_excluded_from_sync(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    use std::ptr;

    let bytes = path.as_os_str().as_bytes();
    let mut value: ffi::CFTypeRef = ptr::null();

    // SAFETY: `bytes` outlives the URL creation call, each CF object created or copied here
    // is released exactly once, and the pool is popped on the thread that pushed it.
    unsafe {
        // CoreFoundation autoreleases objects during the lookup, and worker threads have no
        // pool of their own, so without this one they would accumulate for the whole walk.
        let pool = ffi::objc_autoreleasePoolPush();
        let mut excluded = false;
        let url = ffi::CFURLCreateFromFileSystemRepresentation(
            ptr::null(),
            bytes.as_ptr(),
            bytes.len() as isize,
            0,
        );
        if !url.is_null() {
            let ok = ffi::CFURLCopyResourcePropertyForKey(
                url,
                ffi::kCFURLUbiquitousItemIsExcludedFromSyncKey,
                &mut value,
                ptr::null_mut(),
            );
            if ok != 0 && !value.is_null() {
                excluded = ffi::CFBooleanGetValue(value) != 0;
                ffi::CFRelease(value);
            }
            ffi::CFRelease(url);
        }
        ffi::objc_autoreleasePoolPop(pool);
        excluded
    }
}

/// Returns false: sync status is only available on macOS.
#[cfg(not(target_os = "macos"))]
pub fn is_excluded_from_sync(_path: &Path) -> bool {
    false
}

#[cfg(target_os = "macos")]
mod ffi {
    use std::ffi::c_void;

    pub type CFTypeRef = *const c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        pub static kCFURLUbiquitousItemIsExcludedFromSyncKey: CFTypeRef;

        pub fn CFURLCreateFromFileSystemRepresentation(
            allocator: CFTypeRef,
            buffer: *const u8,
            length: isize,
            is_directory: u8,
        ) -> CFTypeRef;
        pub fn CFURLCopyResourcePropertyForKey(
            url: CFTypeRef,
            key: CFTypeRef,
            value: *mut CFTypeRef,
            error: *mut CFTypeRef,
        ) -> u8;
        pub fn CFBooleanGetValue(boolean: CFTypeRef) -> u8;
        pub fn CFRelease(object: CFTypeRef);
    }

    #[link(name = "objc")]
    unsafe extern "C" {
        pub fn objc_autoreleasePoolPush() -> *mut c_void;
        pub fn objc_autoreleasePoolPop(pool: *mut c_void);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_outside_a_synced_folder_are_not_excluded() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("f.txt");
        std::fs::write(&file, "f").unwrap();

        assert!(!is_excluded_from_sync(&file));
        assert!(!is_excluded_from_sync(&dir.path().join("missing")));
    }
}
