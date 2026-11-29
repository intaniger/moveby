// ── Math types ────────────────────────────────────────────────────────────────

/// 3-component world-space vector.
#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    /// Component-wise subtraction: the vector pointing from `operand` to `self`.
    #[allow(clippy::should_implement_trait)]
    pub fn sub(self: Vec3, operand: Vec3) -> Vec3 {
        Vec3 {
            x: self.x - operand.x,
            y: self.y - operand.y,
            z: self.z - operand.z,
        }
    }

    /// Dot product: how far `self` reaches along `operand`'s direction.
    /// When `operand` is a unit vector, `self.dot(operand)` is the shadow
    /// (projected) length of `self` onto it.
    pub fn dot(self: Vec3, operand: Vec3) -> f32 {
        self.x * operand.x + self.y * operand.y + self.z * operand.z
    }
}
