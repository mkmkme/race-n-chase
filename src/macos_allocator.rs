use std::{
    alloc::{GlobalAlloc, Layout, System},
    ffi::{c_int, c_void},
    ptr,
};

/// The size in bytes from which blocks come straight from macOS.
const LARGE: usize = 64 * 1024;
/// Blocks from macOS start at a page. These are 16 KB, or 4 KB on Intel.
const SMALLEST_PAGE: usize = 4096;

// From sys/mman.h.
const PROT_READ: c_int = 0x01;
const PROT_WRITE: c_int = 0x02;
const MAP_PRIVATE: c_int = 0x0002;
const MAP_ANON: c_int = 0x1000;
const MAP_FAILED: *mut c_void = ptr::without_provenance_mut(usize::MAX);

extern "C" {
    fn mmap(
        address: *mut c_void,
        size: usize,
        protection: c_int,
        flags: c_int,
        file: c_int,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(address: *mut c_void, size: usize) -> c_int;
}

/// Hands large blocks back to macOS as soon as they are freed. The system's
/// allocator keeps them for later, but most of ours are only needed for loading.
pub struct Allocator;

impl Allocator {
    fn is_large(layout: Layout) -> bool {
        layout.size() >= LARGE && layout.align() <= SMALLEST_PAGE
    }
}

// SAFETY: a block's layout alone decides where it comes from, so it goes back to
// the same place. Those from `mmap` are zeroed, start at a page and are not shared.
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !Self::is_large(layout) {
            return System.alloc(layout);
        }
        let block = mmap(
            ptr::null_mut(),
            layout.size(),
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANON,
            -1,
            0,
        );
        if block == MAP_FAILED {
            ptr::null_mut()
        } else {
            block.cast()
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if Self::is_large(layout) {
            self.alloc(layout)
        } else {
            System.alloc_zeroed(layout)
        }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        if Self::is_large(layout) {
            // This can only fail for blocks that are not from `mmap`.
            munmap(block.cast(), layout.size());
        } else {
            System.dealloc(block, layout);
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_layout = Layout::from_size_align_unchecked(new_size, layout.align());
        if !Self::is_large(layout) && !Self::is_large(new_layout) {
            return System.realloc(block, layout, new_size);
        }
        let new_block = self.alloc(new_layout);
        if !new_block.is_null() {
            ptr::copy_nonoverlapping(block, new_block, layout.size().min(new_size));
            self.dealloc(block, layout);
        }
        new_block
    }
}
