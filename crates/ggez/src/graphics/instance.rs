use crate::context::Has;

use super::{
    context::GraphicsContext,
    draw::{DrawParam, DrawUniforms, Std140DrawUniforms},
    instance_buffer::{InstanceArrayView, InstanceBuffer},
    Canvas, Draw, Drawable, Image, Mesh, Rect, WgpuContext,
};
use crevice::std140::AsStd140;
use std::cmp::Ordering;

const DEFAULT_CAPACITY: usize = 16;

/// Array of instances for fast rendering of many meshes.
///
/// Traditionally known as a "batch".
#[derive(Debug)]
pub struct InstanceArray {
    pub(crate) storage: InstanceBuffer<DrawParam, Std140DrawUniforms>,
    pub(crate) image: Image,
}

/// An instance's uniform: its transform and color (image scaling is applied in the shader).
fn instance_uniform(param: &DrawParam) -> Std140DrawUniforms {
    DrawUniforms::from_param(param, None).as_std140()
}

impl InstanceArray {
    /// Creates a new [`InstanceArray`] capable of storing up to n-`capacity` instances
    /// (this can be changed and is resized automatically when needed).
    ///
    /// If `image` is `None`, a 1x1 white image will be used which can be used to draw solid rectangles.
    ///
    /// This constructor is `unordered` meaning instances will be drawn by their push/index order. Use [`InstanceArray::new_ordered`] to order by z-value.
    pub fn new(gfx: &impl Has<GraphicsContext>, image: impl Into<Option<Image>>) -> Self {
        InstanceArray::with_order(gfx.retrieve(), image.into(), false)
    }

    /// See [`InstanceArray::new`] for details.
    ///
    /// This constructor is `ordered` meaning instances will be drawn by their z-value at a slight performance cost. Use [`InstanceArray::new`] to order by index.
    pub fn new_ordered(gfx: &impl Has<GraphicsContext>, image: impl Into<Option<Image>>) -> Self {
        InstanceArray::with_order(gfx.retrieve(), image.into(), true)
    }

    fn with_order(gfx: &GraphicsContext, image: Option<Image>, ordered: bool) -> Self {
        InstanceArray {
            storage: InstanceBuffer::new(
                &gfx.wgpu,
                gfx.instance_bind_layout.clone(),
                DEFAULT_CAPACITY,
                ordered,
                |first, second| first.z.cmp(&second.z),
                instance_uniform,
            ),
            image: image.unwrap_or_else(|| gfx.white_image.clone()),
        }
    }

    /// Resets all the instance data to a set of `DrawParam`.
    pub fn set(&mut self, instances: impl IntoIterator<Item = DrawParam>) {
        self.storage.set(instances);
    }

    /// Pushes a new instance onto the end.
    pub fn push(&mut self, instance: DrawParam) {
        self.storage.push(instance);
    }

    /// Updates an existing instance at a given index, if it is valid.
    pub fn update(&mut self, index: u32, instance: DrawParam) {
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

    /// Returns an immutable slice of all the instance data in this [`InstanceArray`].
    #[inline]
    pub fn instances(&self) -> &[DrawParam] {
        self.storage.params()
    }

    /// Changes the capacity of this `InstanceArray` while preserving instances.
    ///
    /// If `new_capacity` is less than the `len`, the instances will be truncated.
    ///
    /// # Panics
    /// Panics if `new_capacity` is 0.
    pub fn resize(&mut self, gfx: &impl Has<GraphicsContext>, new_capacity: usize) {
        let gfx: &GraphicsContext = gfx.retrieve();
        self.storage.resize(&gfx.wgpu, new_capacity);
    }

    /// Returns this `InstanceArray`'s associated `image`.
    #[inline]
    pub fn image(&self) -> Image {
        self.image.clone()
    }

    /// Returns the number of instances this [`InstanceArray`] is capable of holding.
    /// This number was specified when creating the [`InstanceArray`], or if the [`InstanceArray`]
    /// was automatically resized, the greatest length of instances.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.storage.capacity()
    }

    /// Sets the sorting function for the final draw order of the instance array.
    /// This is used upon the instance array being drawn to a canvas.
    ///
    /// By default, draws will be sorted by the Z index of [`DrawParam`].
    #[inline]
    pub fn set_sort_by(&mut self, sort_by: fn(&DrawParam, &DrawParam) -> Ordering) {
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

    /// Returns the bounds after applying instance transforms, or `None` if empty.
    /// Excludes the outer transform passed to [`Canvas::draw_instanced_mesh`].
    pub fn bounding_box(&self, mesh: &Mesh) -> Option<Rect> {
        let bounds = mesh.bounding_box();
        self.instances()
            .iter()
            .map(|param| {
                let transform = param.transform.to_bare_matrix_glam();
                let corners = [
                    [bounds.x, bounds.y],
                    [bounds.right(), bounds.y],
                    [bounds.x, bounds.bottom()],
                    [bounds.right(), bounds.bottom()],
                ];
                let mut min = glam::Vec2::splat(f32::INFINITY);
                let mut max = glam::Vec2::splat(f32::NEG_INFINITY);
                for [x, y] in corners {
                    let point = transform.transform_point3(glam::vec3(x, y, 0.0)).truncate();
                    min = min.min(point);
                    max = max.max(point);
                }
                Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
            })
            .reduce(Rect::combine_with)
    }
}

impl Drawable for InstanceArray {
    fn draw(&self, canvas: &mut Canvas, param: impl Into<DrawParam>) {
        // Only flush (and then push a draw) if there are any instances to draw.
        // This guards against attempts to create empty buffers, see #1168.
        if self.instances().is_empty() {
            return;
        }
        let instances = self.prepare_draw(&canvas.wgpu, canvas.frame_number);
        canvas.push_draw(
            Draw::MeshInstances {
                mesh: canvas.default_resources().mesh.clone(),
                instances,
                scale: true,
            },
            param.into(),
        );
    }
}
