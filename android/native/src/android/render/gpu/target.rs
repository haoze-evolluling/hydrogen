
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
}
