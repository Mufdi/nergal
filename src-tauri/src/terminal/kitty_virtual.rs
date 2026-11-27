use std::collections::HashMap;
use std::sync::Arc;
use termwiz::image::{ImageData, ImageDataType};

#[derive(Debug, Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct VirtualImage {
    pub data: Arc<ImageData>,
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
}

#[derive(Debug, Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum VirtualPixels {
    Raw { bytes_per_pixel: u8, bytes: Vec<u8> },
    Png(Vec<u8>),
}

#[derive(Debug, Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum VirtualOp {
    Store {
        image_id: u32,
        width: u32,
        height: u32,
        pixels: VirtualPixels,
        columns: u32,
        rows: u32,
    },
    Place {
        image_id: u32,
        columns: u32,
        rows: u32,
    },
    Remove(u32),
    Clear,
}

/// Images Nergal itself holds for Unicode placeholders; kept out of the
/// emulator so wezterm's image caps never see them. The gate is the only
/// producer of ops and enforces the budget.
#[derive(Debug, Default)]
pub struct VirtualImages {
    images: HashMap<u32, VirtualImage>,
}

impl VirtualImages {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn apply(&mut self, op: VirtualOp) {
        match op {
            VirtualOp::Store {
                image_id,
                width,
                height,
                pixels,
                columns,
                rows,
            } => {
                let Some((data, width, height)) = build(width, height, pixels) else {
                    tracing::warn!(
                        image_id,
                        "virtual image bytes do not match their size; dropped"
                    );
                    return;
                };
                self.images.insert(
                    image_id,
                    VirtualImage {
                        data,
                        width,
                        height,
                        columns,
                        rows,
                    },
                );
            }
            VirtualOp::Place {
                image_id,
                columns,
                rows,
            } => {
                if let Some(image) = self.images.get_mut(&image_id) {
                    image.columns = columns;
                    image.rows = rows;
                }
            }
            VirtualOp::Remove(image_id) => {
                self.images.remove(&image_id);
            }
            VirtualOp::Clear => self.images.clear(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn get(&self, image_id: u32) -> Option<&VirtualImage> {
        self.images.get(&image_id)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn len(&self) -> usize {
        self.images.len()
    }
}

fn build(width: u32, height: u32, pixels: VirtualPixels) -> Option<(Arc<ImageData>, u32, u32)> {
    match pixels {
        VirtualPixels::Raw {
            bytes_per_pixel,
            bytes,
        } => {
            let count = (width as usize).checked_mul(height as usize)?;
            let rgba = match bytes_per_pixel {
                4 if bytes.len() == count.checked_mul(4)? => bytes,
                3 if bytes.len() == count.checked_mul(3)? => {
                    let mut out = Vec::with_capacity(count.checked_mul(4)?);
                    for px in bytes.as_chunks::<3>().0 {
                        out.extend_from_slice(px);
                        out.push(255);
                    }
                    out
                }
                _ => return None,
            };
            if width == 0 || height == 0 {
                return None;
            }
            // `new_single_frame` asserts the length; the checks above guarantee it.
            let data = ImageData::with_data(ImageDataType::new_single_frame(width, height, rgba));
            Some((Arc::new(data), width, height))
        }
        VirtualPixels::Png(bytes) => {
            let (width, height) = png_dimensions(&bytes)?;
            let data = ImageData::with_data(ImageDataType::EncodedFile(bytes));
            Some((Arc::new(data), width, height))
        }
    }
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

#[cfg(test)]
#[path = "kitty_virtual_tests.rs"]
mod tests;
