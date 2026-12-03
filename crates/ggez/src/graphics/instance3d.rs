use crate::context::Has;

use super::{
    context::GraphicsContext,
    instance_buffer::{InstanceArrayView, InstanceBuffer},
    Canvas3d, Draw3d, DrawParam3d, DrawUniforms3d, Drawable3d, Image, Mesh3d, WgpuContext,
};
use crevice::std140::AsStd140;
use glam::{Mat4, Vec4};
use std::cmp::Ordering;

const DEFAULT_CAPACITY: usize = 16;

/// Array of instances for fast rendering of many meshes.
#[derive(Debug)]
pub struct InstanceArray3d {
    pub(crate) storage: InstanceBuffer<DrawParam3d, Std140InstanceUniforms3d>,
    pub(crate) image: Image,
    pub(crate) mesh: Mesh3d,
}

/// One instance in the instance shaders' storage buffer (`DrawParam` in `instance3d.wgsl` and
/// `instance_unordered3d.wgsl`): field order and types must match. The camera comes from the
/// draw's own uniforms, so instances don't carry one (keeping them 80 bytes instead of 144).
#[derive(crevice::std140::AsStd140)]
pub(crate) struct InstanceUniforms3d {
    color: Vec4,
    model_transform: Mat4,
}

/// An instance's uniform: its transform and color.
fn instance_uniform(param: &DrawParam3d) -> Std140InstanceUniforms3d {
    let draw_uniforms = DrawUniforms3d::from_param(param);
    InstanceUniforms3d {
        color: draw_uniforms.color,
        model_transform: draw_uniforms.model_transform,
    }
    .as_std140()
}

impl InstanceArray3d {
    /// Creates a new [`InstanceArray3d`] capable of storing up to n-`capacity` instances
    /// (this can be changed and is resized automatically when needed).
    ///
    /// If `image` is `None`, a 1x1 white image will be used to texture meshes.
    ///
    /// This constructor is `unordered` meaning instances will be drawn by their push/index order. Use [`InstanceArray3d::new_ordered`] to order by z-value.
    pub fn new(
        gfx: &impl Has<GraphicsContext>,
        image: impl Into<Option<Image>>,
        mesh: Mesh3d,
    ) -> Self {
        InstanceArray3d::with_order(gfx.retrieve(), image.into(), mesh, false)
    }

    /// See [`InstanceArray3d::new`] for details.
    ///
    /// This constructor is `ordered` meaning instances will be drawn by their z-value at a slight performance cost. Use [`InstanceArray3d::new`] to order by index.
    pub fn new_ordered(
        gfx: &impl Has<GraphicsContext>,
        image: impl Into<Option<Image>>,
        mesh: Mesh3d,
    ) -> Self {
        InstanceArray3d::with_order(gfx.retrieve(), image.into(), mesh, true)
    }

    fn with_order(
        gfx: &GraphicsContext,
        image: Option<Image>,
        mesh: Mesh3d,
        ordered: bool,
    ) -> Self {
        InstanceArray3d {
            storage: InstanceBuffer::new(
                &gfx.wgpu,
                gfx.instance_bind_layout.clone(),
                DEFAULT_CAPACITY,
                ordered,
                |first, second| first.z.cmp(&second.z),
                instance_uniform,
            ),
            image: image.unwrap_or_else(|| gfx.white_image.clone()),
            mesh,
        }
    }

    /// Resets all the instance data to a set of `DrawParam3d`.
    pub fn set(&mut self, instances: impl IntoIterator<Item = DrawParam3d>) {
        self.storage.set(instances);
    }

    /// Pushes a new instance onto the end.
    pub fn push(&mut self, instance: DrawParam3d) {
        self.storage.push(instance);
    }

    /// Updates an existing instance at a given index, if it is valid.
    pub fn update(&mut self, index: u32, instance: DrawParam3d) {
        self.storage.update(index, instance);
    }

    /// Clears all instance data.
    pub fn clear(&mut self) {
        self.storage.clear();
    }

    /// Returns whether the instance data has been changed without being flushed (i.e., uploaded to the GPU).
    #[inline]
    pub fn is_dirty(&self) -> bool {
        self.storage.is_dirty()
    }

    /// Returns an immutable slice of all the instance data in this [`InstanceArray3d`].
    #[inline]
    pub fn instances(&self) -> &[DrawParam3d] {
        self.storage.params()
    }

    /// Changes the capacity of this `InstanceArray3d` while preserving instances.
    ///
    /// If `new_capacity` is less than the `len`, the instances will be truncated.
    ///
    /// # Panics
    /// Panics if `new_capacity` is 0.
    pub fn resize(&mut self, gfx: &impl Has<GraphicsContext>, new_capacity: usize) {
        let gfx: &GraphicsContext = gfx.retrieve();
        self.storage.resize(&gfx.wgpu, new_capacity);
    }

    /// Returns this `InstanceArray3d`'s associated `image`.
    #[inline]
    pub fn image(&self) -> Image {
        self.image.clone()
    }

    /// Returns this `InstanceArray3d`'s associated `mesh`.
    #[inline]
    pub fn mesh(&self) -> Mesh3d {
        self.mesh.clone()
    }

    /// Returns the number of instances this [`InstanceArray3d`] is capable of holding.
    /// This number was specified when creating the [`InstanceArray3d`], or if the [`InstanceArray3d`]
    /// was automatically resized, the greatest length of instances.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.storage.capacity()
    }

    /// Sets the sorting function for the final draw order of the instance array.
    /// This is used upon the instance array being drawn to a canvas.
    ///
    /// By default, draws will be sorted by the Z index of [`DrawParam3d`].
    #[inline]
    pub fn set_sort_by(&mut self, sort_by: fn(&DrawParam3d, &DrawParam3d) -> Ordering) {
        self.storage.set_sort_by(sort_by);
    }

    /// Uploads changed instances and returns what a canvas draw records. `frame_number` is the
    /// drawing canvas's `GraphicsContext::frame_number`.
    pub(crate) fn prepare_draw(&self, wgpu: &WgpuContext, frame_number: u64) -> InstanceArrayView {
        // The buffer locks are only held to swap or clone a handle, which can't panic.
        self.storage
            .flush(wgpu, frame_number)
            .expect("instance buffer locks are never poisoned");
        self.storage
            .view(self.image.clone())
            .expect("instance buffer locks are never poisoned")
    }
}

impl Drawable3d for InstanceArray3d {
    fn draw(&self, canvas: &mut Canvas3d, param: impl Into<DrawParam3d>) {
        // Only flush (and then push a draw) if there are any instances to draw.
        // This guards against attempts to create empty buffers, see #1168.
        if self.instances().is_empty() {
            return;
        }
        let instances = self.prepare_draw(&canvas.wgpu, canvas.frame_number);
        canvas.push_draw(
            Draw3d::MeshInstances {
                mesh: (&self.mesh).into(),
                instances,
            },
            param.into(),
        );
    }
}
