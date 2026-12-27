//! State of the heap in internal RAM.
#![expect(
    unsafe_code,
    reason = "esp-idf-svc has no safe wrapper for the statistics of the heap"
)]

use esp_idf_svc::sys::{
    EspError, MALLOC_CAP_8BIT, MALLOC_CAP_INTERNAL, esp, heap_caps_get_free_size,
    heap_caps_get_largest_free_block, heap_caps_get_minimum_free_size,
    heap_caps_monitor_local_minimum_free_size_start,
    heap_caps_monitor_local_minimum_free_size_stop,
};

const INTERNAL_RAM: u32 = MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT;

/// Bytes of internal RAM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heap {
    /// Free now.
    pub free: usize,
    /// The least that has been free, since boot or since [`LocalMinimum::start`].
    pub minimum: usize,
    /// The largest block that can be allocated now.
    pub largest_block: usize,
}

impl Heap {
    /// Reads the current state.
    #[must_use]
    pub fn now() -> Self {
        // SAFETY: it takes a number, has no preconditions and only reads.
        let free = unsafe { heap_caps_get_free_size(INTERNAL_RAM) };
        // SAFETY: as above.
        let minimum = unsafe { heap_caps_get_minimum_free_size(INTERNAL_RAM) };
        // SAFETY: as above.
        let largest_block = unsafe { heap_caps_get_largest_free_block(INTERNAL_RAM) };
        Self {
            free,
            minimum,
            largest_block,
        }
    }
}

/// While it exists, [`Heap::minimum`] counts from its creation instead of from boot.
#[derive(Debug)]
#[must_use = "the minimum goes back to the one since boot when it is dropped"]
pub struct LocalMinimum(());

impl LocalMinimum {
    /// Starts counting.
    ///
    /// # Errors
    ///
    /// If another one exists.
    pub fn start() -> Result<Self, EspError> {
        // SAFETY: it has no preconditions, and ESP-IDF rejects a second start.
        let code = unsafe { heap_caps_monitor_local_minimum_free_size_start() };
        esp!(code).map(|()| Self(()))
    }
}

impl Drop for LocalMinimum {
    fn drop(&mut self) {
        // SAFETY: it has no preconditions. It can only fail if nothing was started, and
        // `start` is the only way to have a value of this type.
        let code = unsafe { heap_caps_monitor_local_minimum_free_size_stop() };
        debug_assert!(esp!(code).is_ok(), "the monitor was not running");
    }
}
