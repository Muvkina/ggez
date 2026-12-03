//! The GPU side `InstanceArray` (2D) and `InstanceArray3d` share: the instances' draw params and
//! their uniforms, the storage buffers the instance shaders read, re-uploading them when
//! changed, and the z-ordered index buffer of ordered arrays.

use std::cmp::Ordering;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst},
    Mutex,
};

use super::{gpu::bind_group::BindGroupBuilder, Image, WgpuContext};
use crate::{GameError, GameResult};

/// Instances' draw params (`Param`: `DrawParam` or `DrawParam3d`) and their uniforms (`Uniform`,
/// the std140 form the instance shaders read from a storage buffer).
#[derive(Debug)]
pub(crate) struct InstanceBuffer<Param, Uniform> {
    // `Mutex` and atomics because `flush` re-uploads through `&self`: drawing only borrows the
    // array, and `InstanceArray` stays `Sync`.
    buffer: Mutex<wgpu::Buffer>,
    indices: Mutex<wgpu::Buffer>,
    bind_group: Mutex<wgpu::BindGroup>,
    bind_layout: wgpu::BindGroupLayout,
    ordered: bool,
    dirty: AtomicBool,
    capacity: AtomicUsize,
    /// The frame (`GraphicsContext::frame_number`) of the last upload.
    last_upload_frame: AtomicU64,
    uniforms: Vec<Uniform>,
    params: Vec<Param>,
    sort_by: fn(&Param, &Param) -> Ordering,
    to_uniform: fn(&Param) -> Uniform,
}

/// The GPU buffers for `capacity` instances.
struct GpuBuffers {
    buffer: wgpu::Buffer,
    indices: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl<Param, Uniform: bytemuck::Pod> InstanceBuffer<Param, Uniform> {
    /// Creates storage for `capacity` instances. `ordered` arrays draw by `sort_by` (z by
    /// default) instead of insertion order. `to_uniform` turns a draw param into its uniform.
    ///
    /// # Panics
    ///
    /// Panics if `capacity` is 0 (wgpu can't create empty buffers).
    pub fn new(
        wgpu: &WgpuContext,
        bind_layout: wgpu::BindGroupLayout,
        capacity: usize,
        ordered: bool,
        sort_by: fn(&Param, &Param) -> Ordering,
        to_uniform: fn(&Param) -> Uniform,
    ) -> Self {
        let buffers = Self::create_buffers(wgpu, &bind_layout, capacity, ordered);
        InstanceBuffer {
            buffer: Mutex::new(buffers.buffer),
            indices: Mutex::new(buffers.indices),
            bind_group: Mutex::new(buffers.bind_group),
            bind_layout,
            ordered,
            dirty: AtomicBool::new(false),
            capacity: AtomicUsize::new(capacity),
            last_upload_frame: AtomicU64::new(u64::MAX),
            uniforms: Vec::with_capacity(capacity),
            params: Vec::with_capacity(capacity),
            sort_by,
            to_uniform,
        }
    }

    fn create_buffers(
        wgpu: &WgpuContext,
        bind_layout: &wgpu::BindGroupLayout,
        capacity: usize,
        ordered: bool,
    ) -> GpuBuffers {
        assert!(capacity > 0);
        let buffer = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Uniform>() as u64 * capacity as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let indices = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: if ordered {
                std::mem::size_of::<u32>() as u64 * capacity as u64
            } else {
                4 // the smallest buffer the layout accepts
            },
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entries = BindGroupBuilder::new()
            .buffer(
                &buffer,
                0,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                false,
                None,
            )
            .buffer(
                &indices,
                0,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                false,
                None,
            );
        let bind_group = wgpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: bind_layout,
            entries: entries.entries(),
        });
        GpuBuffers {
            buffer,
            indices,
            bind_group,
        }
    }

    pub fn set(&mut self, instances: impl IntoIterator<Item = Param>) {
        self.dirty.store(true, SeqCst);
        self.params.clear();
        self.params.extend(instances);
        self.uniforms.clear();
        let to_uniform = self.to_uniform;
        self.uniforms.extend(self.params.iter().map(to_uniform));
    }

    pub fn push(&mut self, instance: Param) {
        self.dirty.store(true, SeqCst);
        self.uniforms.push((self.to_uniform)(&instance));
        self.params.push(instance);
    }

    pub fn update(&mut self, index: u32, instance: Param) {
        let index = index as usize;
        if index < self.params.len() {
            self.dirty.store(true, SeqCst);
            self.uniforms[index] = (self.to_uniform)(&instance);
            self.params[index] = instance;
        }
    }

    pub fn clear(&mut self) {
        // Nothing to upload: an empty array isn't drawn.
        self.uniforms.clear();
        self.params.clear();
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(SeqCst)
    }

    pub fn params(&self) -> &[Param] {
        &self.params
    }

    pub fn capacity(&self) -> usize {
        self.capacity.load(SeqCst)
    }

    pub fn set_sort_by(&mut self, sort_by: fn(&Param, &Param) -> Ordering) {
        self.sort_by = sort_by;
    }

    /// Uploads the instances if they changed since the last upload. `frame_number` is the
    /// current `GraphicsContext::frame_number`.
    ///
    /// The existing buffers are reused when they're big enough, except for a second upload in
    /// the same frame: `queue.write_buffer` lands when the frame is submitted, so overwriting
    /// would change what a draw recorded earlier in this frame shows. Those get new buffers.
    ///
    /// # Errors
    ///
    /// `LockError` if a buffer lock was poisoned.
    pub fn flush(&self, wgpu: &WgpuContext, frame_number: u64) -> GameResult {
        if !self.dirty.swap(false, SeqCst) {
            return Ok(());
        }
        let length = self.uniforms.len();
        let uploaded_this_frame = self.last_upload_frame.swap(frame_number, SeqCst) == frame_number;
        if length > self.capacity() || uploaded_this_frame {
            let capacity = length.max(self.capacity()).max(1);
            let buffers = Self::create_buffers(wgpu, &self.bind_layout, capacity, self.ordered);
            *self.buffer.lock().map_err(|_| GameError::LockError)? = buffers.buffer;
            *self.indices.lock().map_err(|_| GameError::LockError)? = buffers.indices;
            *self.bind_group.lock().map_err(|_| GameError::LockError)? = buffers.bind_group;
            self.capacity.store(capacity, SeqCst);
        }

        // Cloned out (a cheap handle) so no lock is held while wgpu works.
        let buffer = self
            .buffer
            .lock()
            .map_err(|_| GameError::LockError)?
            .clone();
        wgpu.queue
            .write_buffer(&buffer, 0, bytemuck::cast_slice(self.uniforms.as_slice()));
        if self.ordered {
            let indices = self
                .indices
                .lock()
                .map_err(|_| GameError::LockError)?
                .clone();
            let mut sorted: Vec<_> = self.params.iter().enumerate().collect();
            sorted.sort_by(|(_, first), (_, second)| (self.sort_by)(first, second));
            let order: Vec<u32> = sorted.iter().map(|(index, _)| *index as u32).collect();
            wgpu.queue
                .write_buffer(&indices, 0, bytemuck::cast_slice(order.as_slice()));
        }
        Ok(())
    }

    /// Replaces the buffers with ones for `new_capacity` instances, keeping (or truncating) the
    /// instances. They're uploaded on the next draw.
    ///
    /// # Panics
    ///
    /// Panics if `new_capacity` is 0.
    pub fn resize(&mut self, wgpu: &WgpuContext, new_capacity: usize) {
        let buffers = Self::create_buffers(wgpu, &self.bind_layout, new_capacity, self.ordered);
        self.buffer = Mutex::new(buffers.buffer);
        self.indices = Mutex::new(buffers.indices);
        self.bind_group = Mutex::new(buffers.bind_group);
        self.capacity.store(new_capacity, SeqCst);
        self.dirty.store(true, SeqCst);
        self.uniforms.truncate(new_capacity);
        self.params.truncate(new_capacity);
        self.uniforms
            .reserve(new_capacity.saturating_sub(self.uniforms.len()));
        self.params
            .reserve(new_capacity.saturating_sub(self.params.len()));
    }

    /// What a draw needs to bind these instances.
    ///
    /// # Errors
    ///
    /// `LockError` if the bind group lock was poisoned.
    pub fn view(&self, image: Image) -> GameResult<InstanceArrayView> {
        Ok(InstanceArrayView {
            bind_group: self
                .bind_group
                .lock()
                .map_err(|_| GameError::LockError)?
                .clone(),
            image,
            len: self.params.len() as u32,
            ordered: self.ordered,
        })
    }
}

/// An instance array as recorded in a canvas draw: its bind group, image and length when drawn.
#[derive(Debug)]
pub(crate) struct InstanceArrayView {
    pub bind_group: wgpu::BindGroup,
    pub image: Image,
    pub len: u32,
    pub ordered: bool,
}
