//! SKWIR (0123): images in planes (`gpui::PaintPlanar`), a film's frames as
//! its decoder made them. Each image's luma (R8) and chroma (RG8) are
//! uploaded to textures of their own at its first draw, and kept while it is
//! drawn; the shader converts them to RGB where the image lies.
//!
//! A film draws a new image each frame: the textures of the image no frame
//! drew are kept a while (`FREE_FOR`, two at most), for the next image of
//! their size, then let go of; a frame drawn between two of a film's (the
//! pointer moved) lets go of none, and one that draws no image in planes
//! (the film is gone) lets go of all. Only a frame drawn lets go: a window
//! that draws none (a film paused) keeps them until its next. A frame
//! redrawn without a new image uploads nothing.

use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};
use collections::FxHashMap;
use gpui::{ImageId, PaintPlanar, PlanarImage, ScaledPixels};

/// What the shader reads of a planar image drawn (`PlanarParams` in
/// `shaders.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct PlanarParams {
    bounds: [f32; 4],
    content_mask: [f32; 4],
    content_mask_rounded_bounds: [f32; 4],
    content_mask_corner_radii: [f32; 4],
    corner_radii: [f32; 4],
    weights: [f32; 2],
    full_range: u32,
    pad: u32,
}

/// An image's two planes on the device.
struct Planes {
    width: u32,
    height: u32,
    luma: wgpu::Texture,
    chroma: wgpu::Texture,
    luma_view: wgpu::TextureView,
    chroma_view: wgpu::TextureView,
}

struct Held {
    planes: Planes,
    drawn: bool,
}

/// How long the planes of an image no longer drawn wait for the next image
/// of their size, as the frames drawn meanwhile see it: longer than a
/// film's slowest frame.
const FREE_FOR: Duration = Duration::from_secs(1);

/// How many images' planes wait so: a film alternates between the image
/// drawn and the one before.
const FREE_MOST: usize = 2;

#[derive(Default)]
pub(crate) struct PlanarPass {
    held: FxHashMap<ImageId, Held>,
    /// The planes of images no frame drew, for the next image of their size,
    /// each with when it was let go of, the newest last.
    free: Vec<(Planes, Instant)>,
    /// How many images' planes were made: what the tests count.
    made: usize,
    /// A uniform buffer for each image drawn in a frame, in the order drawn:
    /// an image drawn twice in a frame is drawn twice where it is.
    params: Vec<wgpu::Buffer>,
    used: usize,
    sampler: Option<wgpu::Sampler>,
}

impl PlanarPass {
    /// The bind group that draws `paint`, its planes uploaded unless they
    /// are; `None` when the image cannot be drawn (its planes not whole, or
    /// larger than a texture may be).
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        paint: &PaintPlanar,
    ) -> Option<wgpu::BindGroup> {
        let image = paint.image.planes()?;
        let largest = device.limits().max_texture_dimension_2d;
        if !image.is_whole() || image.width > largest || image.height > largest {
            return None;
        }
        let id = paint.image.id;
        if let Some(held) = self.held.get_mut(&id) {
            held.drawn = true;
        } else {
            let planes = self.planes_for(device, image.width, image.height);
            upload(queue, &planes, image);
            self.held.insert(
                id,
                Held {
                    planes,
                    drawn: true,
                },
            );
        }

        let params = params_of(paint, image);
        if self.used == self.params.len() {
            self.params
                .push(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("planar_params"),
                    size: std::mem::size_of::<PlanarParams>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
        }
        let buffer = &self.params[self.used];
        self.used += 1;
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&params));

        let sampler = self.sampler.get_or_insert_with(|| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("planar_sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        });
        let planes = &self.held[&id].planes;
        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("planar_bind_group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&planes.luma_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&planes.chroma_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        }))
    }

    /// The frame drawn: the planes of the images it did not draw wait for
    /// the next image of their size (`FREE_FOR`, `FREE_MOST`); those that
    /// waited longer are let go of, and all where it drew no image: no film
    /// is shown, and no later frame may come to let go of them.
    pub(crate) fn end_frame(&mut self) {
        self.end_frame_at(Instant::now());
    }

    fn end_frame_at(&mut self, now: Instant) {
        let undrawn: Vec<ImageId> = self
            .held
            .iter_mut()
            .filter_map(|(id, held)| (!std::mem::take(&mut held.drawn)).then_some(*id))
            .collect();
        for id in undrawn {
            if let Some(held) = self.held.remove(&id) {
                self.free.push((held.planes, now));
            }
        }
        self.free
            .retain(|(_, since)| now.saturating_duration_since(*since) < FREE_FOR);
        if self.free.len() > FREE_MOST {
            self.free.drain(..self.free.len() - FREE_MOST);
        }
        self.used = 0;
        if self.held.is_empty() {
            self.free.clear();
            self.params.clear();
        }
    }

    /// How many images' planes it holds, drawn and free.
    #[cfg(test)]
    pub(crate) fn held(&self) -> (usize, usize) {
        (self.held.len(), self.free.len())
    }

    /// How many images' planes it made.
    #[cfg(test)]
    pub(crate) fn made(&self) -> usize {
        self.made
    }

    /// [`end_frame`](Self::end_frame) as if at `now`, of a frame that drew
    /// again every image held.
    #[cfg(test)]
    pub(crate) fn end_frame_as_at(&mut self, now: Instant) {
        for held in self.held.values_mut() {
            held.drawn = true;
        }
        self.end_frame_at(now);
    }

    fn planes_for(&mut self, device: &wgpu::Device, width: u32, height: u32) -> Planes {
        if let Some(index) = self
            .free
            .iter()
            .rposition(|(planes, _)| planes.width == width && planes.height == height)
        {
            return self.free.remove(index).0;
        }
        self.made += 1;
        let texture = |label, width, height, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let luma = texture("planar_luma", width, height, wgpu::TextureFormat::R8Unorm);
        let chroma = texture(
            "planar_chroma",
            width.div_ceil(2),
            height.div_ceil(2),
            wgpu::TextureFormat::Rg8Unorm,
        );
        Planes {
            width,
            height,
            luma_view: luma.create_view(&wgpu::TextureViewDescriptor::default()),
            chroma_view: chroma.create_view(&wgpu::TextureViewDescriptor::default()),
            luma,
            chroma,
        }
    }
}

fn upload(queue: &wgpu::Queue, planes: &Planes, image: &PlanarImage) {
    let (chroma_width, chroma_height) = image.chroma_size();
    let write = |texture: &wgpu::Texture, data: &[u8], bytes_per_row, width, height| {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    };
    write(
        &planes.luma,
        image.luma(),
        image.width,
        image.width,
        image.height,
    );
    write(
        &planes.chroma,
        image.chroma(),
        chroma_width * 2,
        chroma_width,
        chroma_height,
    );
}

fn params_of(paint: &PaintPlanar, image: &PlanarImage) -> PlanarParams {
    let bounds = |bounds: &gpui::Bounds<ScaledPixels>| {
        [
            bounds.origin.x.0,
            bounds.origin.y.0,
            bounds.size.width.0,
            bounds.size.height.0,
        ]
    };
    let corners = |corners: &gpui::Corners<ScaledPixels>| {
        [
            corners.top_left.0,
            corners.top_right.0,
            corners.bottom_right.0,
            corners.bottom_left.0,
        ]
    };
    let (kr, kb) = image.matrix.weights();
    PlanarParams {
        bounds: bounds(&paint.bounds),
        content_mask: bounds(&paint.content_mask.bounds),
        content_mask_rounded_bounds: bounds(&paint.content_mask.rounded_bounds),
        content_mask_corner_radii: corners(&paint.content_mask.corner_radii),
        corner_radii: corners(&paint.corner_radii),
        weights: [kr, kb],
        full_range: u32::from(image.full_range),
        pad: 0,
    }
}
