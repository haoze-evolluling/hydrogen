//! Lazily allocated off-screen render target backed by `TextureStore`.
//!
//! Replaces the per-feature GL framebuffer objects: a target owns exactly one
//! `Rgba8Unorm` texture and reallocates it only when its size changes.

use super::log_error;
use super::texture::{TextureHandle, TextureStore};
use crate::geometry::Size;

#[derive(Default)]
pub struct RenderTarget {
    handle: TextureHandle,
    size: Option<Size>,
}

impl RenderTarget {
    pub fn handle(&self) -> TextureHandle {
        self.handle
    }

    pub fn size(&self) -> Option<Size> {
        self.size
    }

    /// Make sure the target exists at `size`, reusing the allocation when the
    /// size is unchanged. Returns false (and logs) on allocation failure.
    pub fn ensure(&mut self, store: &mut TextureStore, size: Size) -> bool {
        if self.handle != 0 && self.size == Some(size) {
            return true;
        }
        if size.width <= 0 || size.height <= 0 {
            return false;
        }
        match store.create_target(size) {
            Ok(handle) => {
                if self.handle != 0 {
                    store.delete(&[self.handle]);
                }
                self.handle = handle;
                self.size = Some(size);
                true
            }
            Err(error) => {
                log_error(&format!(
                    "glass target {}x{}: {error}",
                    size.width, size.height
                ));
                false
            }
        }
    }

    pub fn release(&mut self, store: &mut TextureStore) {
        if self.handle != 0 {
            store.delete(&[self.handle]);
        }
        self.handle = 0;
        self.size = None;
    }
}
