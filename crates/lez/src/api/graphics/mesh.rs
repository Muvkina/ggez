//! `LMesh`. Constructors (`ctx:new_circle`, `ctx:new_rectangle`, ...) are added here.

use ggez::graphics::Mesh;

/// A ggez `Mesh`. Cloning is cheap: clones share the same GPU buffers.
#[derive(Clone)]
pub struct LMesh(pub Mesh);
