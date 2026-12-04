/// Simple buffer sub-allocation helper.
///
/// In short, the allocator is:
/// - linear: i.e., just a moving cursor into each buffer -- individual deallocations are not possible
/// - growing: When the allocator is unable to find a buffer with enough free space for an allocation, it creates a new buffer
/// - aligned: This is particularly important for uniform buffers as GPUs have a restriction on min alignment for dynamic offsets into UBOs
#[derive(Debug)]
pub struct GrowingBufferArena {
    buffers: Vec<(wgpu::Buffer, u64)>,
    alignment: u64,
    desc: wgpu::BufferDescriptor<'static>,
}

impl GrowingBufferArena {
    pub fn new(
        device: &wgpu::Device,
        alignment: u64,
        desc: wgpu::BufferDescriptor<'static>,
    ) -> Self {
        GrowingBufferArena {
            buffers: vec![(device.create_buffer(&desc), 0)],
            alignment,
            desc,
        }
    }

    /// Allocates `size` bytes (rounded up to the alignment). An allocation bigger than the
    /// arena's buffer size gets a buffer of its own size, which later allocations reuse.
    pub fn allocate(&mut self, device: &wgpu::Device, size: u64) -> ArenaAllocation {
        let size = align(self.alignment, size);

        for (buffer, cursor) in &mut self.buffers {
            if size <= buffer.size() - *cursor {
                let offset = *cursor;
                *cursor += size;
                return ArenaAllocation {
                    buffer: buffer.clone(),
                    offset,
                };
            }
        }

        self.grow(device, size);
        self.allocate(device, size)
    }

    /// This frees **all** the allocations at once. A buffer bigger than the arena's usual size
    /// (made for one big allocation) is dropped if nothing used it since the last `free`, so a
    /// single huge frame doesn't keep its memory for the rest of the program.
    pub fn free(&mut self) {
        let usual_size = self.desc.size;
        self.buffers
            .retain(|(buffer, cursor)| buffer.size() <= usual_size || *cursor > 0);
        for (_, cursor) in &mut self.buffers {
            *cursor = 0;
        }
    }

    /// Adds a buffer that fits at least `size` bytes.
    fn grow(&mut self, device: &wgpu::Device, size: u64) {
        let descriptor = wgpu::BufferDescriptor {
            size: self.desc.size.max(size),
            ..self.desc.clone()
        };
        self.buffers.push((device.create_buffer(&descriptor), 0));
    }
}

#[derive(Debug, Clone)]
pub struct ArenaAllocation {
    pub buffer: wgpu::Buffer,
    pub offset: u64,
}

fn align(alignment: u64, size: u64) -> u64 {
    (size + alignment - 1) & !(alignment - 1)
}
