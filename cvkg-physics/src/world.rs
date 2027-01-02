//! PhysicsWorld: owns all bodies, runs simulation steps, triggers callbacks.

use std::collections::HashMap;

use glam::{Quat, Vec2, Vec3};

use crate::collider::Collider;
use crate::constraint::Constraint;
use crate::integration::{semi_implicit_euler, semi_implicit_euler_3d, update_sleep, wake};
use crate::narrowphase::{
    Contact3D, ContactManifold, ContactManifold3D, collide_3d_at, collide_at,
};
use crate::solver::ImpulseSolver;
use crate::{BodyId, CcdResult3D, Contact, OnSleepCallback, RigidBody, gjk_ccd, gjk_ccd_3d};

/// Collision event types for callbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionEventType {
    /// Two bodies started colliding this frame.
    Enter,
    /// Two bodies are still colliding (were colliding last frame too).
    Stay,
    /// Two bodies stopped colliding this frame.
    Exit,
}

/// A collision event between two bodies.
#[derive(Debug, Clone)]
pub struct CollisionEvent {
    /// The type of collision event.
    pub event_type: CollisionEventType,
    /// First body involved in the collision.
    pub body_a: BodyId,
    /// Second body involved in the collision.
    pub body_b: BodyId,
    /// Contact manifold data (only for Enter and Stay events).
    pub manifold: Option<ContactManifold>,
}

/// Callback for collision events.
///
/// Use this to trigger sound effects, particle systems, haptic feedback, etc.
pub type CollisionCallback = Box<dyn Fn(&CollisionEvent) + Send + Sync>;

/// Callback fired when a constraint breaks due to exceeding its strain threshold.
pub type ConstraintBrokenCallback = Box<dyn Fn(BodyId, BodyId) + Send + Sync>;

/// Physics world configuration.
#[derive(Debug, Clone)]
pub struct WorldConfig {
    /// Gravity vector (pixels/s²) for 2D simulation.
    pub gravity: Vec2,
    /// Gravity vector (pixels/s²) for 3D simulation.
    pub gravity_3d: Vec3,
    /// Number of substeps per simulation tick.
    pub substeps: u32,
    /// Sleep delay: number of steps below threshold before sleeping.
    pub sleep_delay: u32,
    /// Default linear damping.
    pub default_linear_damping: f32,
    /// Default angular damping.
    pub default_angular_damping: f32,
    /// Baumgarte factor for position correction.
    pub baumgarte: f32,
    /// Maximum velocity a body can travel per substep (pixels).
    /// Bodies exceeding this are clamped to prevent tunneling.
    pub max_velocity_per_substep: f32,
    /// Fixed timestep for deterministic simulation (seconds).
    /// If Some(dt), the accumulator pattern is used: dt is accumulated and
    /// simulation steps at fixed intervals. Remainder is interpolated.
    /// If None, variable timestep is used (legacy behavior).
    pub fixed_timestep: Option<f32>,
    /// Maximum number of fixed steps per frame to prevent spiral of death.
    pub max_steps_per_frame: u32,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            gravity: Vec2::new(0.0, 500.0),
            gravity_3d: Vec3::new(0.0, -9.81, 0.0),
            substeps: 4,
            sleep_delay: 60,
            default_linear_damping: 0.01,
            default_angular_damping: 0.01,
            baumgarte: 0.2,
            max_velocity_per_substep: 200.0,
            fixed_timestep: None,
            max_steps_per_frame: 8,
        }
    }
}

/// The physics world: owns all bodies, colliders, and constraints.
///
/// Example:
/// ```
/// use cvkg_physics::{PhysicsWorld, WorldConfig, RigidBody, Shape, Collider};
/// let mut world = PhysicsWorld::new(WorldConfig::default());
/// let body = world.add_body(RigidBody::new(1.0, &Shape::circle(16.0)));
/// world.add_collider(Collider::new(body, Shape::circle(16.0)));
/// world.step(1.0 / 60.0);
/// ```
pub struct PhysicsWorld {
    config: WorldConfig,
    bodies: Vec<RigidBody>,
    colliders: Vec<Collider>,
    constraints: Vec<Constraint>,
    body_id_map: HashMap<BodyId, usize>,
    next_body_id: u64,
    spatial_hash: crate::broadphase::SpatialHash,
    solver: ImpulseSolver,
    /// Callback fired when a body goes to sleep.
    pub on_sleep: Option<OnSleepCallback>,
    /// Callback fired for collision events (enter, stay, exit).
    pub on_collision: Option<CollisionCallback>,
    /// Callback fired when a constraint breaks.
    pub on_constraint_broken: Option<ConstraintBrokenCallback>,
    /// Previous frame's contact pairs for collision event detection.
    /// Key: (BodyId, BodyId) sorted, Value: ContactManifold
    prev_contacts: HashMap<(BodyId, BodyId), ContactManifold>,
    /// Scene bridge for syncing physics transforms to the scene graph.
    /// When present, each step automatically syncs 3D body transforms.
    pub scene_bridge: crate::scene_bridge::SceneBridge,
    /// Accumulated time for fixed-timestep simulation.
    accumulator: f32,
    /// Current simulation tick count.
    tick: u64,
    // Scratch buffers to avoid per-substep allocations
    scratch_ccd_manifolds: Vec<ContactManifold>,
    scratch_manifolds: Vec<ContactManifold>,
    scratch_sensor_manifolds: Vec<ContactManifold>,
    scratch_ccd_manifolds_3d: Vec<ContactManifold3D>,
    scratch_manifolds_3d: Vec<ContactManifold3D>,
    scratch_slept: Vec<BodyId>,
}

/// The result of a simulation step, exposed for application consumption.
#[derive(Debug, Default)]
pub struct StepResult {
    /// Number of collision pairs detected this step.
    pub collision_pairs: u32,
    /// Bodies that went to sleep this step.
    pub slept_bodies: Vec<BodyId>,
    /// Bodies that woke up this step.
    pub woke_bodies: Vec<BodyId>,
}

/// Project a 3D manifold to the 2D event representation used by callbacks.
fn manifold_3d_to_2d(manifold: &ContactManifold3D) -> ContactManifold {
    ContactManifold {
        body_a: manifold.body_a,
        body_b: manifold.body_b,
        contacts: manifold
            .contacts
            .iter()
            .map(|c| Contact {
                point: c.point.truncate(),
                normal: c.normal.truncate(),
                depth: c.depth,
            })
            .collect(),
    }
}

impl PhysicsWorld {
    /// Create a new physics world with the given configuration.
    pub fn new(config: WorldConfig) -> Self {
        Self {
            config,
            bodies: Vec::new(),
            colliders: Vec::new(),
            constraints: Vec::new(),
            body_id_map: HashMap::new(),
            next_body_id: 1,
            spatial_hash: crate::broadphase::SpatialHash::new(),
            solver: ImpulseSolver::new().with_iterations(8).with_baumgarte(0.2),
            on_sleep: None,
            on_collision: None,
            on_constraint_broken: None,
            prev_contacts: HashMap::new(),
            scene_bridge: crate::scene_bridge::SceneBridge::new(),
            accumulator: 0.0,
            tick: 0,
            scratch_ccd_manifolds: Vec::new(),
            scratch_manifolds: Vec::new(),
            scratch_sensor_manifolds: Vec::new(),
            scratch_ccd_manifolds_3d: Vec::new(),
            scratch_manifolds_3d: Vec::new(),
            scratch_slept: Vec::new(),
        }
    }

    /// Add a rigid body and return its ID.
    pub fn add_body(&mut self, body: RigidBody) -> BodyId {
        let id = BodyId(self.next_body_id);
        self.next_body_id += 1;
        self.body_id_map.insert(id, self.bodies.len());
        self.bodies.push(body);
        id
    }

    /// Remove a body by ID.
    ///
    /// Properly removes the body from the bodies vector using swap-remove
    /// for O(1) removal, updates the body_id_map for the swapped entry,
    /// and cleans up associated colliders and constraints.
    pub fn remove_body(&mut self, id: BodyId) {
        let idx = match self.body_id_map.remove(&id) {
            Some(idx) => idx,
            None => return,
        };

        // Remove associated colliders and constraints
        self.colliders.retain(|c| c.body_id != id);
        self.constraints
            .retain(|c| c.body_a != id && c.body_b != id);

        // Swap-remove the body from the vec for O(1) removal
        let last_idx = self.bodies.len() - 1;
        if idx != last_idx {
            // Move the last body into the removed slot
            self.bodies.swap_remove(idx);
            // Update the mapping for the moved body
            let moved_body_id = self
                .body_id_map
                .iter()
                .find_map(|(bid, &i)| if i == last_idx { Some(*bid) } else { None });
            if let Some(moved_id) = moved_body_id {
                self.body_id_map.insert(moved_id, idx);
            }
        } else {
            // Removing the last element, just pop
            self.bodies.pop();
        }
    }

    /// Get a reference to a body.
    pub fn body(&self, id: BodyId) -> Option<&RigidBody> {
        self.body_id_map.get(&id).map(|&i| &self.bodies[i])
    }

    /// Get a mutable reference to a body. Wakes it if sleeping.
    pub fn body_mut(&mut self, id: BodyId) -> Option<&mut RigidBody> {
        if let Some(&idx) = self.body_id_map.get(&id) {
            let body = &mut self.bodies[idx];
            if body.is_sleeping {
                wake(body);
            }
            Some(body)
        } else {
            None
        }
    }

    /// Add a collider to the world.
    pub fn add_collider(&mut self, collider: Collider) {
        self.colliders.push(collider);
    }

    /// Add a constraint to the world.
    pub fn add_constraint(&mut self, constraint: Constraint) {
        self.constraints.push(constraint);
    }

    /// Get all body IDs.
    pub fn body_ids(&self) -> Vec<BodyId> {
        self.body_id_map.keys().copied().collect()
    }

    /// Get the number of bodies.
    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    /// Get the number of colliders.
    pub fn collider_count(&self) -> usize {
        self.colliders.len()
    }

    /// Get the number of constraints.
    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    /// Run one simulation step.
    pub fn step(&mut self, dt: f32) -> StepResult {
        let mut result = StepResult::default();
        // Reject stalled or bogus frame deltas instead of poisoning the
        // accumulator (a NaN would stick forever).
        if !dt.is_finite() || dt <= 0.0 {
            return result;
        }
        let substeps = self.config.substeps.max(1) as f32;

        if let Some(fixed_dt) = self.config.fixed_timestep.filter(|dt| *dt > 0.0) {
            // Fixed timestep with accumulator pattern
            self.accumulator += dt;
            let max_steps = self.config.max_steps_per_frame;
            let mut steps_taken = 0;

            while self.accumulator >= fixed_dt && steps_taken < max_steps {
                let sub_dt = fixed_dt / substeps;
                for _ in 0..self.config.substeps {
                    self.step_substep(sub_dt, &mut result);
                }
                self.accumulator -= fixed_dt;
                self.tick += 1;
                steps_taken += 1;
            }

            // Clamp accumulator to prevent unbounded growth
            if self.accumulator > fixed_dt * max_steps as f32 {
                self.accumulator = 0.0;
            }
        } else {
            // Variable timestep (legacy): clamp dt to avoid numerical blow-up on frame hitches.
            const MAX_VARIABLE_DT: f32 = 0.1;
            let clamped_dt = dt.min(MAX_VARIABLE_DT);
            let sub_dt = clamped_dt / substeps;
            for _ in 0..self.config.substeps {
                self.step_substep(sub_dt, &mut result);
            }
            self.tick += 1;
        }

        result
    }

    /// Get the current interpolation alpha for fixed-timestep rendering.
    /// Returns a value in [0, 1) representing the fraction of time between
    /// the most recent and next fixed step. Use this to interpolate body
    /// transforms for smooth rendering.
    pub fn interpolation_alpha(&self) -> f32 {
        match self.config.fixed_timestep {
            Some(fixed_dt) if fixed_dt > 0.0 => (self.accumulator / fixed_dt).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// Get the current simulation tick count.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Get a reference to all colliders.
    pub fn colliders(&self) -> &[Collider] {
        &self.colliders
    }

    /// Get a reference to all bodies.
    pub fn bodies(&self) -> &[RigidBody] {
        &self.bodies
    }

    /// Get a reference to the body ID map.
    pub fn body_id_map(&self) -> &HashMap<BodyId, usize> {
        &self.body_id_map
    }

    /// Get a reference to all constraints.
    pub fn constraints(&self) -> &[Constraint] {
        &self.constraints
    }

    /// Capture a complete snapshot of the physics world state.
    ///
    /// Use `restore()` to return to this state later. Snapshots support
    /// undo/redo, save/load, and deterministic replay.
    ///
    /// # Example
    /// ```
    /// use cvkg_physics::{PhysicsWorld, WorldConfig};
    /// let mut world = PhysicsWorld::new(WorldConfig::default());
    /// let saved = world.snapshot();
    /// // ... modify world ...
    /// world.restore(&saved).unwrap();
    /// ```
    pub fn snapshot(&self) -> crate::snapshot::PhysicsSnapshot {
        use crate::snapshot::{BodySnapshot, ColliderSnapshot, PhysicsSnapshot};

        let mut bodies = std::collections::HashMap::new();
        for (body_id, &idx) in &self.body_id_map {
            if let Some(body) = self.bodies.get(idx) {
                bodies.insert(
                    *body_id,
                    BodySnapshot {
                        position: body.position,
                        position_3d: body.position_3d,
                        velocity: body.velocity,
                        velocity_3d: body.velocity_3d,
                        angle: body.angle,
                        rotation: body.rotation,
                        angular_velocity: body.angular_velocity,
                        angular_velocity_3d: body.angular_velocity_3d,
                        mass: body.mass,
                        inertia: body.inertia,
                        force: body.force,
                        force_3d: body.force_3d,
                        torque: body.torque,
                        torque_3d: body.torque_3d,
                        sleep_counter: body.sleep_counter,
                        target_transform_3d: body.target_transform_3d,
                        spring_params_3d: body.spring_params_3d,
                        inv_mass: body.inv_mass,
                        inv_inertia: body.inv_inertia,
                        inv_inertia_3d: body.inv_inertia_3d,
                        is_3d: body.is_3d,
                        is_static: body.is_static,
                        is_sleeping: body.is_sleeping,
                        linear_damping: body.linear_damping,
                        angular_damping: body.angular_damping,
                        restitution: body.restitution,
                        friction: body.friction,
                        gravity_scale: body.gravity_scale,
                        sleep_threshold: body.sleep_threshold,
                        category: 0,
                        collides_with: 0,
                    },
                );
            }
        }

        let colliders: Vec<_> = self
            .colliders
            .iter()
            .map(|c| ColliderSnapshot {
                body_id: c.body_id,
                shape_kind: crate::snapshot::shape_to_snapshot(&c.shape),
                offset: c.offset,
                offset_3d: c.offset_3d,
                rotation_offset: c.rotation_offset,
                user_data: c.user_data,
                is_sensor: c.is_sensor,
                category: c.category,
                collides_with: c.collides_with,
            })
            .collect();

        PhysicsSnapshot {
            bodies,
            colliders,
            constraints: self.constraints.clone(),
            config: self.config.clone(),
            accumulator: self.accumulator,
            tick: self.tick,
        }
    }

    /// Restore the physics world to a previously captured state.
    ///
    /// Rebuilds all bodies, colliders, and constraints from the snapshot.
    /// The body ID map is reconstructed to match the snapshot exactly.
    ///
    /// Returns an error if the snapshot references inconsistent data.
    pub fn restore(
        &mut self,
        snap: &crate::snapshot::PhysicsSnapshot,
    ) -> Result<(), crate::snapshot::SnapshotError> {
        snap.validate()?;

        self.bodies.clear();
        self.body_id_map.clear();
        self.colliders.clear();
        self.constraints.clear();

        // Rebuild bodies
        let mut sorted_ids: Vec<_> = snap.bodies.keys().collect();
        sorted_ids.sort_by_key(|id| id.0);

        for body_id in sorted_ids {
            let body_snap = &snap.bodies[body_id];
            let mut body = if body_snap.is_3d {
                crate::RigidBody::new_3d(
                    1.0 / body_snap.inv_mass.max(1e-10),
                    &crate::Shape::sphere(1.0),
                )
            } else {
                crate::RigidBody::new(
                    1.0 / body_snap.inv_mass.max(1e-10),
                    &crate::Shape::circle(1.0),
                )
            };

            body.position = body_snap.position;
            body.position_3d = body_snap.position_3d;
            body.velocity = body_snap.velocity;
            body.velocity_3d = body_snap.velocity_3d;
            body.angle = body_snap.angle;
            body.rotation = body_snap.rotation;
            body.angular_velocity = body_snap.angular_velocity;
            body.angular_velocity_3d = body_snap.angular_velocity_3d;
            body.mass = body_snap.mass;
            body.inertia = body_snap.inertia;
            body.force = body_snap.force;
            body.force_3d = body_snap.force_3d;
            body.torque = body_snap.torque;
            body.torque_3d = body_snap.torque_3d;
            body.sleep_counter = body_snap.sleep_counter;
            body.target_transform_3d = body_snap.target_transform_3d;
            body.spring_params_3d = body_snap.spring_params_3d;
            body.inv_mass = body_snap.inv_mass;
            body.inv_inertia = body_snap.inv_inertia;
            body.inv_inertia_3d = body_snap.inv_inertia_3d;
            body.is_3d = body_snap.is_3d;
            body.is_static = body_snap.is_static;
            body.is_sleeping = body_snap.is_sleeping;
            body.linear_damping = body_snap.linear_damping;
            body.angular_damping = body_snap.angular_damping;
            body.restitution = body_snap.restitution;
            body.friction = body_snap.friction;
            body.gravity_scale = body_snap.gravity_scale;
            body.sleep_threshold = body_snap.sleep_threshold;

            if body_id.0 >= self.next_body_id {
                self.next_body_id = body_id.0.saturating_add(1);
            }
            let idx = self.bodies.len();
            self.bodies.push(body);
            self.body_id_map.insert(*body_id, idx);
        }

        // Rebuild colliders (shapes restored as circles/spheres -- full shape
        // reconstruction would require dynamic lifetime management)
        for col_snap in &snap.colliders {
            let shape = match &col_snap.shape_kind {
                crate::snapshot::ShapeSnapshot::Circle { radius } => crate::Shape::circle(*radius),
                crate::snapshot::ShapeSnapshot::Aabb { half_extents } => {
                    crate::Shape::aabb(*half_extents)
                }
                crate::snapshot::ShapeSnapshot::Capsule {
                    half_height,
                    radius,
                } => crate::Shape::capsule(*radius, *half_height),
                crate::snapshot::ShapeSnapshot::Sphere { radius } => crate::Shape::sphere(*radius),
                crate::snapshot::ShapeSnapshot::Box3D { half_extents } => {
                    crate::Shape::box3d(*half_extents)
                }
                crate::snapshot::ShapeSnapshot::Capsule3D {
                    half_height,
                    radius,
                } => crate::Shape::capsule3d(*radius, *half_height),
                crate::snapshot::ShapeSnapshot::ConvexHull { vertices } => {
                    // ConvexHull requires &'static [Vec2]; restore as AABB approximation
                    // since we can't reconstruct the static lifetime
                    if vertices.len() >= 2 {
                        let min = vertices
                            .iter()
                            .copied()
                            .reduce(|a, b| a.min(b))
                            .unwrap_or(glam::Vec2::ZERO);
                        let max = vertices
                            .iter()
                            .copied()
                            .reduce(|a, b| a.max(b))
                            .unwrap_or(glam::Vec2::ZERO);
                        let half_extents = (max - min) * 0.5;
                        crate::Shape::aabb(half_extents)
                    } else {
                        crate::Shape::circle(16.0)
                    }
                }
                crate::snapshot::ShapeSnapshot::Compound2D { children } => {
                    // Compound shapes require &'static children; restore as AABB
                    // encompassing all child offsets
                    if !children.is_empty() {
                        let max_dist = children
                            .iter()
                            .map(|(offset, _)| offset.length())
                            .fold(0.0f32, f32::max);
                        crate::Shape::circle(max_dist + 16.0)
                    } else {
                        crate::Shape::circle(16.0)
                    }
                }
                crate::snapshot::ShapeSnapshot::Compound3D { .. } => crate::Shape::sphere(16.0),
                crate::snapshot::ShapeSnapshot::ConvexHull3D { vertices } => {
                    crate::Shape::convex_hull_3d(vertices)
                }
                crate::snapshot::ShapeSnapshot::Heightmap {
                    heights,
                    width,
                    depth,
                    world_size,
                    ..
                } => crate::Shape::heightmap(heights.clone(), *width, *depth, *world_size),
            };
            let collider = crate::Collider {
                body_id: col_snap.body_id,
                shape,
                offset: col_snap.offset,
                offset_3d: col_snap.offset_3d,
                rotation_offset: col_snap.rotation_offset,
                is_sensor: col_snap.is_sensor,
                category: col_snap.category,
                collides_with: col_snap.collides_with,
                user_data: col_snap.user_data,
            };
            self.colliders.push(collider);
        }

        // Rebuild constraints
        self.constraints = snap.constraints.clone();

        // Restore config and timing
        self.config = snap.config.clone();
        self.accumulator = snap.accumulator;
        self.tick = snap.tick;

        // Reset collision tracking
        self.prev_contacts.clear();

        Ok(())
    }

    /// Collect 3D transforms from all bodies for scene graph sync.
    /// Returns a map of BodyId → (position, rotation) for all bodies with is_3d=true.
    pub fn collect_3d_transforms(
        &self,
    ) -> std::collections::HashMap<BodyId, crate::scene_bridge::Body3DTransform> {
        let mut transforms = std::collections::HashMap::new();
        for (body_id, &idx) in &self.body_id_map {
            if let Some(body) = self.bodies.get(idx)
                && body.is_3d
            {
                transforms.insert(
                    *body_id,
                    crate::scene_bridge::Body3DTransform {
                        position: body.position_3d,
                        rotation: body.rotation,
                    },
                );
            }
        }
        transforms
    }

    /// Process collision events by comparing current frame contacts with previous frame.
    /// Fires callbacks for Enter, Stay, and Exit events.
    fn process_collision_events(&mut self, current_manifolds: &[ContactManifold]) {
        // Build current contacts map with sorted body IDs as keys
        let mut current_contacts: HashMap<(BodyId, BodyId), ContactManifold> = HashMap::new();
        for manifold in current_manifolds {
            let body_a_id = self.colliders[manifold.body_a].body_id;
            let body_b_id = self.colliders[manifold.body_b].body_id;
            let key = if body_a_id.0 < body_b_id.0 {
                (body_a_id, body_b_id)
            } else {
                (body_b_id, body_a_id)
            };
            current_contacts.insert(key, manifold.clone());
        }

        // Detect Enter and Stay events
        for (key, manifold) in &current_contacts {
            let event_type = if self.prev_contacts.contains_key(key) {
                CollisionEventType::Stay
            } else {
                CollisionEventType::Enter
            };

            if let Some(ref callback) = self.on_collision {
                let event = CollisionEvent {
                    event_type,
                    body_a: key.0,
                    body_b: key.1,
                    manifold: Some(manifold.clone()),
                };
                callback(&event);
            }
        }

        // Detect Exit events (in prev but not in current)
        for key in self.prev_contacts.keys() {
            if !current_contacts.contains_key(key)
                && let Some(ref callback) = self.on_collision
            {
                let event = CollisionEvent {
                    event_type: CollisionEventType::Exit,
                    body_a: key.0,
                    body_b: key.1,
                    manifold: None,
                };
                callback(&event);
            }
        }

        // Update prev_contacts for next frame
        self.prev_contacts = current_contacts;
    }

    fn step_substep(&mut self, dt: f32, result: &mut StepResult) {
        // 1. Integrate velocities and positions with velocity clamping
        for body in &mut self.bodies {
            if body.is_3d {
                // Apply spring-settle force/torque if set
                if let (Some(target), Some(params)) =
                    (body.target_transform_3d, body.spring_params_3d)
                {
                    // Position spring force: F = -k * (x - x_target) - d * v
                    let pos_diff = body.position_3d - target.position;
                    let spring_force =
                        -params.stiffness * pos_diff - params.damping * body.velocity_3d;
                    body.force_3d += spring_force;

                    // Rotation spring torque: T = -k * theta * axis - d * omega
                    let q_error = target.rotation * body.rotation.inverse();
                    let q_error = if q_error.w < 0.0 {
                        glam::Quat::from_xyzw(-q_error.x, -q_error.y, -q_error.z, -q_error.w)
                    } else {
                        q_error
                    };

                    let w = q_error.w.clamp(-1.0, 1.0);
                    let angle = 2.0 * w.acos();
                    let sin_half = (1.0 - w * w).sqrt();
                    let axis = if sin_half > 1e-5 {
                        glam::Vec3::new(q_error.x, q_error.y, q_error.z) / sin_half
                    } else {
                        glam::Vec3::X
                    };
                    let error_rot_vec = axis * angle;
                    let spring_torque = -params.stiffness * error_rot_vec
                        - params.damping * body.angular_velocity_3d;
                    body.torque_3d += spring_torque;
                }

                semi_implicit_euler_3d(body, dt, self.config.gravity_3d);

                // Static floor plane collision response (Y = 0.0 is the floor plane)
                let floor_y = 0.0f32;
                let radius = 1.0f32;
                let bottom_y = body.position_3d.y - radius;
                if bottom_y < floor_y {
                    let penetration = floor_y - bottom_y;
                    body.position_3d.y += penetration;
                    if body.velocity_3d.y < 0.0 {
                        body.velocity_3d.y = -body.velocity_3d.y * body.restitution;
                    }
                    body.velocity_3d.x *= 1.0 - body.friction;
                    body.velocity_3d.z *= 1.0 - body.friction;
                }
            } else {
                semi_implicit_euler(body, dt, self.config.gravity);
            }
            // Clamp velocity to prevent tunneling (continuous collision prevention)
            let max_v = self.config.max_velocity_per_substep;
            if body.is_3d {
                if body.velocity_3d.length_squared() > max_v * max_v {
                    body.velocity_3d = body.velocity_3d.normalize() * max_v;
                }
                let ang_speed = body.angular_velocity_3d.length();
                if ang_speed > max_v {
                    body.angular_velocity_3d = body.angular_velocity_3d / ang_speed * max_v;
                }
            } else {
                if body.velocity.length_squared() > max_v * max_v {
                    body.velocity = body.velocity.normalize() * max_v;
                }
                if body.angular_velocity.abs() > max_v {
                    body.angular_velocity = body.angular_velocity.signum() * max_v;
                }
            }
        }

        // 2. Broad phase: find candidate collision pairs
        self.spatial_hash.clear();
        for (i, collider) in self.colliders.iter().enumerate() {
            let body = match self.body_id_map.get(&collider.body_id) {
                Some(&idx) => &self.bodies[idx],
                None => continue,
            };
            // The spatial hash is 2D; for 3D bodies project their 3D AABB to
            // XY and let the 3D narrow-phase reject false pairs along Z.
            let (min, max) = if body.is_3d {
                let (min3, max3) = collider.world_aabb_3d(body.position_3d, body.rotation);
                (min3.truncate(), max3.truncate())
            } else {
                collider.world_aabb(body.position, body.angle)
            };
            self.spatial_hash.insert(BodyId(i as u64), min, max);
        }

        // 2b. CCD pass: detect collisions for fast-moving bodies
        // Run CCD for bodies with velocity exceeding a threshold
        let ccd_velocity_threshold = self.config.max_velocity_per_substep * 0.5;
        self.scratch_ccd_manifolds.clear();
        self.scratch_manifolds.clear();
        self.scratch_sensor_manifolds.clear();
        self.scratch_ccd_manifolds_3d.clear();
        self.scratch_manifolds_3d.clear();

        for (i, collider_a) in self.colliders.iter().enumerate() {
            let body_a = match self.body_id_map.get(&collider_a.body_id) {
                Some(&idx) => &self.bodies[idx],
                None => continue,
            };

            // Skip if body is not fast enough for CCD
            let speed_a = if body_a.is_3d {
                body_a.velocity_3d.length()
            } else {
                body_a.velocity.length()
            };
            if speed_a < ccd_velocity_threshold {
                continue;
            }

            // Check against all other colliders
            for (j, collider_b) in self.colliders.iter().enumerate() {
                if i >= j {
                    continue;
                } // Avoid duplicate checks

                if !collider_a.can_collide_with(collider_b) {
                    continue;
                }
                if collider_a.is_sensor || collider_b.is_sensor {
                    continue;
                }

                let body_b = match self.body_id_map.get(&collider_b.body_id) {
                    Some(&idx) => &self.bodies[idx],
                    None => continue,
                };

                if body_a.is_sleeping && body_b.is_sleeping {
                    continue;
                }

                // Run CCD
                let vel_a = if body_a.is_3d {
                    body_a.velocity_3d
                } else {
                    body_a.velocity.extend(0.0)
                };
                let vel_b = if body_b.is_3d {
                    body_b.velocity_3d
                } else {
                    body_b.velocity.extend(0.0)
                };
                let pos_a = if body_a.is_3d {
                    body_a.position_3d
                } else {
                    body_a.position.extend(0.0)
                };
                let pos_b = if body_b.is_3d {
                    body_b.position_3d
                } else {
                    body_b.position.extend(0.0)
                };
                let rot_a = if body_a.is_3d {
                    body_a.rotation
                } else {
                    Quat::from_rotation_z(body_a.angle)
                };
                let rot_b = if body_b.is_3d {
                    body_b.rotation
                } else {
                    Quat::from_rotation_z(body_b.angle)
                };

                let radius_a = collider_a.shape.bounding_radius();
                let radius_b = collider_b.shape.bounding_radius();

                if let Some(ccd_result) = if body_a.is_3d || body_b.is_3d {
                    let shape_a = crate::narrowphase::CcdShape3D {
                        shape: &collider_a.shape,
                        position: pos_a,
                        rotation: &rot_a,
                        velocity: vel_a,
                        bounding_radius: radius_a,
                    };
                    let shape_b = crate::narrowphase::CcdShape3D {
                        shape: &collider_b.shape,
                        position: pos_b,
                        rotation: &rot_b,
                        velocity: vel_b,
                        bounding_radius: radius_b,
                    };
                    gjk_ccd_3d(&shape_a, &shape_b)
                } else {
                    let shape_a = crate::narrowphase::CcdShape2D {
                        shape: &collider_a.shape,
                        position: pos_a.truncate(),
                        angle: body_a.angle,
                        velocity: vel_a.truncate(),
                        bounding_radius: radius_a,
                    };
                    let shape_b = crate::narrowphase::CcdShape2D {
                        shape: &collider_b.shape,
                        position: pos_b.truncate(),
                        angle: body_b.angle,
                        velocity: vel_b.truncate(),
                        bounding_radius: radius_b,
                    };
                    gjk_ccd(&shape_a, &shape_b).map(|(toi, point, normal)| CcdResult3D {
                        toi,
                        point: point.extend(0.0),
                        normal: normal.extend(0.0),
                    })
                } {
                    // Convert CCD result to a manifold in the pair's space.
                    if body_a.is_3d && body_b.is_3d {
                        self.scratch_ccd_manifolds_3d.push(ContactManifold3D {
                            body_a: i,
                            body_b: j,
                            contacts: vec![Contact3D {
                                point: ccd_result.point,
                                normal: ccd_result.normal,
                                depth: 0.0, // CCD contacts have zero penetration at TOI
                            }],
                        });
                    } else {
                        self.scratch_ccd_manifolds.push(ContactManifold {
                            body_a: i,
                            body_b: j,
                            contacts: vec![Contact {
                                point: ccd_result.point.truncate(),
                                normal: ccd_result.normal.truncate(),
                                depth: 0.0, // CCD contacts have zero penetration at TOI
                            }],
                        });
                    }

                    // Wake sleeping bodies
                    if let Some(&idx_a) = self.body_id_map.get(&collider_a.body_id)
                        && self.bodies[idx_a].is_sleeping
                    {
                        // Note: we can't mutate here, will wake in contact resolution
                    }
                    if let Some(&idx_b) = self.body_id_map.get(&collider_b.body_id)
                        && self.bodies[idx_b].is_sleeping
                    {
                        // Note: we can't mutate here
                    }
                }
            }
        }

        // 3. Narrow phase: generate contact manifolds
        let pairs = self.spatial_hash.candidate_pairs();
        // Include conservative-advancement CCD manifolds produced above.
        if !self.scratch_ccd_manifolds.is_empty() {
            self.scratch_manifolds
                .append(&mut self.scratch_ccd_manifolds);
        }
        if !self.scratch_ccd_manifolds_3d.is_empty() {
            self.scratch_manifolds_3d
                .append(&mut self.scratch_ccd_manifolds_3d);
        }
        let _manifolds = &mut self.scratch_manifolds;
        let _sensor_manifolds = &mut self.scratch_sensor_manifolds;

        for (id_a, id_b) in pairs {
            let idx_a = id_a.0 as usize;
            let idx_b = id_b.0 as usize;

            if idx_a >= self.colliders.len() || idx_b >= self.colliders.len() {
                continue;
            }

            let col_a = &self.colliders[idx_a];
            let col_b = &self.colliders[idx_b];

            // Category filter
            if !col_a.can_collide_with(col_b) {
                continue;
            }

            let body_a = match self.body_id_map.get(&col_a.body_id) {
                Some(&i) => &self.bodies[i],
                None => continue,
            };
            let body_b = match self.body_id_map.get(&col_b.body_id) {
                Some(&i) => &self.bodies[i],
                None => continue,
            };

            if body_a.is_sleeping && body_b.is_sleeping {
                continue;
            }

            let is_sensor_pair = col_a.is_sensor || col_b.is_sensor;

            if body_a.is_3d && body_b.is_3d {
                let pos_a = body_a.position_3d + body_a.rotation * col_a.offset_3d;
                let pos_b = body_b.position_3d + body_b.rotation * col_b.offset_3d;
                let rot_a = body_a.rotation * Quat::from_rotation_z(col_a.rotation_offset);
                let rot_b = body_b.rotation * Quat::from_rotation_z(col_b.rotation_offset);
                if let Some(manifold) = collide_3d_at(
                    idx_a,
                    &col_a.shape,
                    pos_a,
                    &rot_a,
                    idx_b,
                    &col_b.shape,
                    pos_b,
                    &rot_b,
                ) {
                    if is_sensor_pair {
                        self.scratch_sensor_manifolds
                            .push(manifold_3d_to_2d(&manifold));
                    } else {
                        self.scratch_manifolds_3d.push(manifold);
                        result.collision_pairs += 1;
                        if let Some(&i) = self.body_id_map.get(&col_a.body_id)
                            && self.bodies[i].is_sleeping
                        {
                            wake(&mut self.bodies[i]);
                        }
                        if let Some(&i) = self.body_id_map.get(&col_b.body_id)
                            && self.bodies[i].is_sleeping
                        {
                            wake(&mut self.bodies[i]);
                        }
                    }
                }
                continue;
            }

            // 2D path: apply the collider's local offset (rotating with the
            // body) and local rotation offset before narrow-phase testing.
            let cos_a = body_a.angle.cos();
            let sin_a = body_a.angle.sin();
            let offset_a = Vec2::new(
                cos_a * col_a.offset.x - sin_a * col_a.offset.y,
                sin_a * col_a.offset.x + cos_a * col_a.offset.y,
            );
            let cos_b = body_b.angle.cos();
            let sin_b = body_b.angle.sin();
            let offset_b = Vec2::new(
                cos_b * col_b.offset.x - sin_b * col_b.offset.y,
                sin_b * col_b.offset.x + cos_b * col_b.offset.y,
            );
            if let Some(manifold) = collide_at(
                idx_a,
                &col_a.shape,
                body_a.position + offset_a,
                body_a.angle + col_a.rotation_offset,
                idx_b,
                &col_b.shape,
                body_b.position + offset_b,
                body_b.angle + col_b.rotation_offset,
            ) {
                if is_sensor_pair {
                    self.scratch_sensor_manifolds.push(manifold);
                } else {
                    self.scratch_manifolds.push(manifold);
                    result.collision_pairs += 1;

                    // Wake sleeping bodies
                    if let Some(&i) = self.body_id_map.get(&col_a.body_id)
                        && self.bodies[i].is_sleeping
                    {
                        wake(&mut self.bodies[i]);
                    }
                    if let Some(&i) = self.body_id_map.get(&col_b.body_id)
                        && self.bodies[i].is_sleeping
                    {
                        wake(&mut self.bodies[i]);
                    }
                }
            }
        }

        // Process collision events for BOTH regular and sensor collisions
        let mut all_manifolds = self.scratch_manifolds.clone();
        all_manifolds.extend(self.scratch_sensor_manifolds.iter().cloned());
        all_manifolds.extend(self.scratch_manifolds_3d.iter().map(manifold_3d_to_2d));
        self.process_collision_events(&all_manifolds);

        // 4. Solve contacts (apply contact impulses) - ONLY for non-sensor collisions
        let manifolds_copy = self.scratch_manifolds.clone();
        for manifold in &manifolds_copy {
            // ContactManifold.body_a/body_b are collider indices (from the
            // broad-phase/narrow-phase), not BodyIds.
            let Some(col_a) = self.colliders.get(manifold.body_a) else {
                continue;
            };
            let Some(col_b) = self.colliders.get(manifold.body_b) else {
                continue;
            };
            let Some(&idx_a) = self.body_id_map.get(&col_a.body_id) else {
                continue;
            };
            let Some(&idx_b) = self.body_id_map.get(&col_b.body_id) else {
                continue;
            };
            self.resolve_contact(idx_a, idx_b, &manifold.contacts);
        }

        // Resolve 3D contacts using the 3D body poses and velocities.
        let manifolds_3d_copy = self.scratch_manifolds_3d.clone();
        for manifold in &manifolds_3d_copy {
            let Some(col_a) = self.colliders.get(manifold.body_a) else {
                continue;
            };
            let Some(col_b) = self.colliders.get(manifold.body_b) else {
                continue;
            };
            let Some(&idx_a) = self.body_id_map.get(&col_a.body_id) else {
                continue;
            };
            let Some(&idx_b) = self.body_id_map.get(&col_b.body_id) else {
                continue;
            };
            self.resolve_contact_3d(idx_a, idx_b, &manifold.contacts);
        }

        // 5. Solve constraints
        let broken = self.solver.solve(
            &mut self.constraints,
            &mut self.bodies,
            &self.body_id_map,
            dt,
        );

        if !broken.is_empty()
            && let Some(ref cb) = self.on_constraint_broken
        {
            for (body_a, body_b) in broken {
                cb(body_a, body_b);
            }
        }

        // 6. Update sleep states
        self.scratch_slept.clear();
        for (id, &idx) in &self.body_id_map {
            let body = &mut self.bodies[idx];
            if update_sleep(body, body.sleep_threshold, self.config.sleep_delay) {
                self.scratch_slept.push(*id);
            }
        }

        // Fire sleep callbacks
        if let Some(ref callback) = self.on_sleep {
            for id in &self.scratch_slept {
                callback(*id);
            }
        }
        result.slept_bodies = std::mem::take(&mut self.scratch_slept);
    }

    fn resolve_contact_3d(&mut self, idx_a: usize, idx_b: usize, contacts: &[Contact3D]) {
        if contacts.is_empty() || idx_a == idx_b {
            return;
        }
        let normal =
            contacts.iter().fold(Vec3::ZERO, |acc, c| acc + c.normal) / contacts.len() as f32;
        let depth = contacts.iter().map(|c| c.depth).fold(0.0, f32::max);
        let inv_mass_a = self.bodies[idx_a].inv_mass;
        let inv_mass_b = self.bodies[idx_b].inv_mass;
        let total_inv_mass = inv_mass_a + inv_mass_b;
        if total_inv_mass < 1e-10 || normal.length_squared() < 1e-12 {
            return;
        }
        // EPA 3D reports normals pointing from B toward A; flip to the
        // solver's A-to-B convention used for relative velocity and impulses.
        let normal = -normal.normalize();
        let is_static_a = self.bodies[idx_a].is_static;
        let is_static_b = self.bodies[idx_b].is_static;
        let restitution = self.bodies[idx_a]
            .restitution
            .min(self.bodies[idx_b].restitution);
        let friction = (self.bodies[idx_a].friction + self.bodies[idx_b].friction) * 0.5;
        let baumgarte = self.config.baumgarte;

        let correction = normal * (depth / total_inv_mass * baumgarte);
        if !is_static_a {
            self.bodies[idx_a].position_3d += correction * inv_mass_a;
        }
        if !is_static_b {
            self.bodies[idx_b].position_3d -= correction * inv_mass_b;
        }

        let vel_a = self.bodies[idx_a].velocity_3d;
        let vel_b = self.bodies[idx_b].velocity_3d;
        let rel_vel = vel_b - vel_a;
        let vel_along_normal = rel_vel.dot(normal);
        if vel_along_normal > 0.0 {
            return;
        }
        let impulse_scalar = -(1.0 + restitution) * vel_along_normal / total_inv_mass;
        let impulse = normal * impulse_scalar;
        if !is_static_a {
            self.bodies[idx_a].velocity_3d -= impulse * inv_mass_a;
        }
        if !is_static_b {
            self.bodies[idx_b].velocity_3d += impulse * inv_mass_b;
        }

        // Friction impulse in the contact tangent plane.
        let tangent = rel_vel - normal * vel_along_normal;
        let tangent_len = tangent.length();
        if tangent_len > 1e-10 {
            let tangent_dir = tangent / tangent_len;
            let friction_mag = (-rel_vel.dot(tangent_dir) / total_inv_mass)
                .abs()
                .min(impulse_scalar.abs() * friction);
            if !is_static_a {
                self.bodies[idx_a].velocity_3d -= tangent_dir * friction_mag * inv_mass_a;
            }
            if !is_static_b {
                self.bodies[idx_b].velocity_3d += tangent_dir * friction_mag * inv_mass_b;
            }
        }
    }

    fn resolve_contact(
        &mut self,
        idx_a: usize,
        idx_b: usize,
        contacts: &[crate::narrowphase::Contact],
    ) {
        if contacts.is_empty() {
            return;
        }

        // Use the average contact normal and depth
        let normal =
            contacts.iter().fold(Vec2::ZERO, |acc, c| acc + c.normal) / contacts.len() as f32;
        let depth = contacts.iter().map(|c| c.depth).fold(0.0, f32::max);

        // Read all scalar values before mutable borrows
        let inv_mass_a = self.bodies[idx_a].inv_mass;
        let inv_mass_b = self.bodies[idx_b].inv_mass;
        let total_inv_mass = inv_mass_a + inv_mass_b;
        if total_inv_mass < 1e-10 || normal.length_squared() < 1e-12 {
            return;
        }

        let is_static_a = self.bodies[idx_a].is_static;
        let is_static_b = self.bodies[idx_b].is_static;
        let restitution_a = self.bodies[idx_a].restitution;
        let restitution_b = self.bodies[idx_b].restitution;
        let friction_a = self.bodies[idx_a].friction;
        let friction_b = self.bodies[idx_b].friction;
        let baumgarte = self.config.baumgarte;

        // Position correction (Baumgarte stabilization)
        let correction = normal * (depth / total_inv_mass * baumgarte);

        if !is_static_a {
            self.bodies[idx_a].position += correction * inv_mass_a;
        }
        if !is_static_b {
            self.bodies[idx_b].position -= correction * inv_mass_b;
        }

        // Velocity correction (impulse-based bounce)
        let vel_a = self.bodies[idx_a].velocity;
        let vel_b = self.bodies[idx_b].velocity;
        let rel_vel = vel_b - vel_a;
        let vel_along_normal = rel_vel.dot(normal);

        // Only resolve if bodies are approaching
        if vel_along_normal > 0.0 {
            return;
        }

        let restitution = restitution_a.min(restitution_b);
        let impulse_scalar = -(1.0 + restitution) * vel_along_normal / total_inv_mass;
        let impulse = normal * impulse_scalar;

        if !is_static_a {
            self.bodies[idx_a].velocity -= impulse * inv_mass_a;
        }
        if !is_static_b {
            self.bodies[idx_b].velocity += impulse * inv_mass_b;
        }

        // Friction impulse
        let tangent = rel_vel - normal * rel_vel.dot(normal);
        let tangent_len = tangent.length();
        if tangent_len > 1e-10 {
            let tangent_dir = tangent / tangent_len;
            let friction_impulse = tangent_dir * (-rel_vel.dot(tangent_dir) / total_inv_mass);
            let friction_mag = friction_impulse
                .length()
                .min(impulse_scalar.abs() * (friction_a + friction_b) * 0.5);

            if !is_static_a {
                self.bodies[idx_a].velocity -= tangent_dir * friction_mag * inv_mass_a;
            }
            if !is_static_b {
                self.bodies[idx_b].velocity += tangent_dir * friction_mag * inv_mass_b;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Shape;

    #[test]
    fn test_create_world() {
        let world = PhysicsWorld::new(WorldConfig::default());
        assert_eq!(world.body_count(), 0);
    }

    #[test]
    fn test_add_body() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let shape = Shape::circle(16.0);
        let id = world.add_body(RigidBody::new(1.0, &shape));
        assert_eq!(world.body_count(), 1);

        let body = world.body(id).unwrap();
        assert!(!body.is_static);
        assert_eq!(body.mass, 1.0);
    }

    #[test]
    fn test_remove_body() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let shape = Shape::circle(16.0);
        let id1 = world.add_body(RigidBody::new(1.0, &shape));
        let id2 = world.add_body(RigidBody::new(2.0, &shape));
        let id3 = world.add_body(RigidBody::new(3.0, &shape));
        assert_eq!(world.body_count(), 3);

        // Remove middle body
        world.remove_body(id2);
        assert_eq!(world.body_count(), 2);
        assert!(world.body(id2).is_none());
        assert!(world.body(id1).is_some());
        assert!(world.body(id3).is_some());

        // Remove first body
        world.remove_body(id1);
        assert_eq!(world.body_count(), 1);
        assert!(world.body(id1).is_none());
        assert!(world.body(id3).is_some());

        // Remove last body
        world.remove_body(id3);
        assert_eq!(world.body_count(), 0);
    }

    #[test]
    fn test_remove_body_updates_indices() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let shape = Shape::circle(10.0);
        let id1 = world.add_body(RigidBody::new(1.0, &shape));
        let id2 = world.add_body(RigidBody::new(1.0, &shape));
        let id3 = world.add_body(RigidBody::new(1.0, &shape));

        // Remove middle body -- the last body should be swapped into its place
        world.remove_body(id2);
        assert_eq!(world.body_count(), 2);

        // Both remaining bodies should still be accessible
        let b1 = world.body(id1).unwrap();
        let b3 = world.body(id3).unwrap();
        assert_eq!(b1.mass, 1.0);
        assert_eq!(b3.mass, 1.0);

        // Verify the bodies can be mutated through the world
        let b1_mut = world.body_mut(id1).unwrap();
        b1_mut.apply_impulse(Vec2::new(10.0, 0.0));
        assert!((b1_mut.velocity.x - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_falling_body() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let shape = Shape::circle(16.0);
        let body_id = world.add_body(RigidBody::new(1.0, &shape));

        // Step for 1 second
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }

        let body = world.body(body_id).unwrap();
        assert!(body.position.y > 0.0); // Should have fallen
        assert!(body.velocity.y > 0.0); // Moving downward
    }

    #[test]
    fn test_static_body_immovable() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let id = world.add_body(RigidBody::static_body());

        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }

        let body = world.body(id).unwrap();
        assert_eq!(body.position, Vec2::ZERO);
        assert_eq!(body.velocity, Vec2::ZERO);
    }

    #[test]
    fn test_apply_impulse() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let shape = Shape::circle(16.0);
        let id = world.add_body(RigidBody::new(1.0, &shape));

        if let Some(body) = world.body_mut(id) {
            body.apply_impulse(Vec2::new(100.0, -200.0));
        }

        let body = world.body(id).unwrap();
        assert!((body.velocity.x - 100.0).abs() < 0.001);
        assert!((body.velocity.y - (-200.0)).abs() < 0.001);
    }

    #[test]
    fn test_breakable_constraint() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let shape = Shape::circle(16.0);
        let id1 = world.add_body(RigidBody::static_body());
        let mut b2 = RigidBody::new(1.0, &shape);
        b2.position = Vec2::new(10.0, 0.0);
        let id2 = world.add_body(b2);

        // Connect them with a distance constraint (target dist 10)
        // Strain is |current_dist - 10|
        let constraint = Constraint::distance(id1, id2, Vec2::ZERO, Vec2::ZERO, 10.0)
            .with_breaking_threshold(2.0);
        world.add_constraint(constraint);

        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let broke = Arc::new(AtomicBool::new(false));
        let broke_clone = broke.clone();
        world.on_constraint_broken = Some(Box::new(move |_, _| {
            broke_clone.store(true, Ordering::SeqCst);
        }));

        // Apply a small impulse, shouldn't break
        if let Some(body) = world.body_mut(id2) {
            body.apply_impulse(Vec2::new(1.0, 0.0));
        }
        world.step(1.0 / 60.0);
        assert!(!broke.load(Ordering::SeqCst));
        assert!(world.constraints[0].enabled);

        // Apply a massive impulse that forces displacement beyond 2.0
        if let Some(body) = world.body_mut(id2) {
            body.apply_impulse(Vec2::new(1000.0, 0.0));
        }
        world.step(1.0 / 60.0);

        // The constraint should have broken
        assert!(broke.load(Ordering::SeqCst));
        assert!(!world.constraints[0].enabled);
    }

    #[test]
    fn test_spring_stiffness_is_iteration_count_independent() {
        // Regression B4: solve_spring applied its force on every Gauss-Seidel
        // iteration, so the effective stiffness scaled with `iterations`. The
        // same spring at two different iteration counts must settle to the same
        // rest length.
        fn settle_rest_length(iterations: usize) -> f32 {
            let config = WorldConfig {
                substeps: 1,
                gravity: Vec2::ZERO, // isolate the spring from gravity sag
                ..Default::default()
            };
            let mut world = PhysicsWorld::new(config);
            world.solver = ImpulseSolver::new()
                .with_iterations(iterations)
                .with_baumgarte(0.2);

            let fixed = world.add_body(RigidBody::static_body());
            let shape = Shape::circle(8.0);
            let mut b = RigidBody::new(1.0, &shape);
            // Start 100px away; rest length is 50, so it should pull in to 50.
            b.position = Vec2::new(100.0, 0.0);
            let free = world.add_body(b);

            world.add_constraint(Constraint::spring(
                fixed,
                free,
                Vec2::ZERO,
                Vec2::ZERO,
                50.0,
                200.0,
                1.0,
            ));

            for _ in 0..600 {
                world.step(1.0 / 60.0);
            }

            let a = world.body(fixed).unwrap().position;
            let c = world.body(free).unwrap().position;
            (c - a).length()
        }

        let lo = settle_rest_length(2);
        let hi = settle_rest_length(20);
        assert!(
            (lo - hi).abs() < 1.0,
            "spring rest length must not depend on iteration count: {} vs {}",
            lo,
            hi
        );
        // And it should actually have settled near the rest length.
        assert!((lo - 50.0).abs() < 2.0, "expected ~50, got {}", lo);
    }
}

#[cfg(test)]
mod step_guard_tests {
    use super::*;

    #[test]
    fn non_finite_dt_is_ignored() {
        let mut world = PhysicsWorld::new(WorldConfig::default());
        let tick = world.tick();
        world.step(f32::NAN);
        world.step(f32::INFINITY);
        world.step(-1.0);
        world.step(0.0);
        assert_eq!(world.tick(), tick);
        assert_eq!(world.interpolation_alpha(), 0.0);
    }

    #[test]
    fn zero_substeps_does_not_produce_non_finite_state() {
        let mut world = PhysicsWorld::new(WorldConfig {
            substeps: 0,
            ..WorldConfig::default()
        });
        world.step(1.0 / 60.0);
        assert!(world.interpolation_alpha().is_finite());
    }
}

#[cfg(test)]
mod audit_regression_tests {
    use super::*;
    use crate::shape::Shape;

    fn zero_gravity_world() -> PhysicsWorld {
        PhysicsWorld::new(WorldConfig {
            gravity: Vec2::ZERO,
            gravity_3d: Vec3::ZERO,
            substeps: 1,
            ..WorldConfig::default()
        })
    }

    #[test]
    fn collision_response_applies_to_approaching_bodies() {
        let mut world = zero_gravity_world();
        let shape = Shape::circle(10.0);
        let id_a = world.add_body(RigidBody::new(1.0, &shape));
        let id_b = world.add_body(RigidBody::new(1.0, &shape));
        world.add_collider(Collider::new(id_a, shape.clone()));
        world.add_collider(Collider::new(id_b, shape));
        if let Some(b) = world.body_mut(id_a) {
            b.position = Vec2::new(0.0, 0.0);
            b.velocity = Vec2::new(100.0, 0.0);
            b.restitution = 1.0;
        }
        if let Some(b) = world.body_mut(id_b) {
            b.position = Vec2::new(15.0, 0.0);
            b.velocity = Vec2::new(-100.0, 0.0);
            b.restitution = 1.0;
        }
        world.step(1.0 / 60.0);
        let va = world.body(id_a).map(|b| b.velocity.x).unwrap_or(0.0);
        let vb = world.body(id_b).map(|b| b.velocity.x).unwrap_or(0.0);
        assert!(va < -50.0, "body A should reverse, vx={va}");
        assert!(vb > 50.0, "body B should reverse, vx={vb}");
    }

    #[test]
    fn collider_offset_is_respected_in_world_collision() {
        let mut world = zero_gravity_world();
        let shape = Shape::circle(5.0);
        let id_a = world.add_body(RigidBody::new(1.0, &shape));
        let id_b = world.add_body(RigidBody::new(1.0, &shape));
        // Body A's shape is offset +10 along X; B sits at the collider's center.
        world.add_collider(Collider::new(id_a, shape.clone()).with_offset(Vec2::new(10.0, 0.0)));
        world.add_collider(Collider::new(id_b, shape));
        if let Some(b) = world.body_mut(id_a) {
            b.position = Vec2::new(0.0, 0.0);
            b.velocity = Vec2::new(50.0, 0.0);
        }
        if let Some(b) = world.body_mut(id_b) {
            b.position = Vec2::new(13.0, 0.0);
            b.velocity = Vec2::ZERO;
        }
        world.step(1.0 / 60.0);
        let vb = world.body(id_b).map(|b| b.velocity.x).unwrap_or(0.0);
        assert!(vb > 0.0, "offset collider should push body B, got vx={vb}");
    }

    #[test]
    fn world_3d_collision_uses_3d_positions() {
        let mut world = zero_gravity_world();
        let shape = Shape::sphere(10.0);
        let id_a = world.add_body(RigidBody::new_3d(1.0, &shape));
        let id_b = world.add_body(RigidBody::new_3d(1.0, &shape));
        world.add_collider(Collider::new(id_a, shape.clone()));
        world.add_collider(Collider::new(id_b, shape));
        if let Some(b) = world.body_mut(id_a) {
            b.position_3d = Vec3::new(0.0, 5.0, 0.0);
            b.velocity_3d = Vec3::new(100.0, 0.0, 0.0);
            b.restitution = 1.0;
        }
        if let Some(b) = world.body_mut(id_b) {
            b.position_3d = Vec3::new(15.0, 5.0, 0.0);
            b.velocity_3d = Vec3::new(-100.0, 0.0, 0.0);
            b.restitution = 1.0;
        }
        let res = world.step(1.0 / 60.0);
        let va = world.body(id_a).map(|b| b.velocity_3d.x).unwrap_or(0.0);
        let vb = world.body(id_b).map(|b| b.velocity_3d.x).unwrap_or(0.0);
        let pa = world.body(id_a).map(|b| b.position_3d);
        let pb = world.body(id_b).map(|b| b.position_3d);
        assert!(
            res.collision_pairs > 0,
            "no pairs; pa={pa:?} pb={pb:?} va={va} vb={vb}"
        );
        assert!(
            va < 50.0,
            "3D body A should lose forward speed after collision, va={va} vb={vb} pa={pa:?} pb={pb:?}"
        );
        assert!(vb > 20.0, "3D body B should be pushed, vx={vb}");
    }

    #[test]
    fn world_3d_bodies_separated_only_in_z_do_not_collide() {
        let mut world = zero_gravity_world();
        let shape = Shape::sphere(10.0);
        let id_a = world.add_body(RigidBody::new_3d(1.0, &shape));
        let id_b = world.add_body(RigidBody::new_3d(1.0, &shape));
        world.add_collider(Collider::new(id_a, shape.clone()));
        world.add_collider(Collider::new(id_b, shape));
        if let Some(b) = world.body_mut(id_a) {
            b.position_3d = Vec3::new(0.0, 5.0, 0.0);
            b.velocity_3d = Vec3::new(100.0, 0.0, 0.0);
        }
        if let Some(b) = world.body_mut(id_b) {
            b.position_3d = Vec3::new(10.0, 5.0, 50.0);
            b.velocity_3d = Vec2::ZERO.extend(0.0);
        }
        world.step(1.0 / 60.0);
        let va = world.body(id_a).map(|b| b.velocity_3d.x).unwrap_or(0.0);
        let vb = world.body(id_b).map(|b| b.velocity_3d.x).unwrap_or(0.0);
        assert!(va > 0.0, "body A should be unaffected along x, vx={va}");
        assert!(vb.abs() < 1e-4, "body B should not be pushed, vx={vb}");
    }

    #[test]
    fn sleep_detection_uses_3d_velocity() {
        let mut world = PhysicsWorld::new(WorldConfig {
            gravity: Vec2::ZERO,
            gravity_3d: Vec3::ZERO,
            substeps: 1,
            sleep_delay: 1,
            ..WorldConfig::default()
        });
        let body = world.add_body(RigidBody::new_3d(1.0, &Shape::sphere(1.0)));
        if let Some(b) = world.body_mut(body) {
            b.position_3d = Vec3::new(0.0, 5.0, 0.0);
            b.velocity_3d = Vec3::new(10.0, 0.0, 0.0);
        }
        world.step(1.0 / 60.0);
        let sleeping = world.body(body).map(|b| b.is_sleeping).unwrap_or(true);
        assert!(
            !sleeping,
            "moving 3D body must not sleep based on zero 2D velocity"
        );
    }

    #[test]
    fn snapshot_restores_dynamic_fields_and_next_body_id() {
        let mut world = zero_gravity_world();
        let shape = Shape::circle(4.0);
        let id = world.add_body(RigidBody::new(2.0, &shape));
        world.add_collider(
            Collider::new(id, shape.clone())
                .with_offset(Vec2::new(1.0, 2.0))
                .with_sensor(true),
        );
        if let Some(c) = world.colliders.first_mut() {
            c.offset_3d = Vec3::new(3.0, 4.0, 5.0);
            c.user_data = 99;
        }
        if let Some(b) = world.body_mut(id) {
            b.force = Vec2::new(1.0, 2.0);
            b.force_3d = Vec3::new(3.0, 4.0, 5.0);
            b.torque = 6.0;
            b.torque_3d = Vec3::new(7.0, 8.0, 9.0);
            b.sleep_counter = 12;
            b.target_transform_3d = Some(cvkg_core::Transform3D::default());
            b.spring_params_3d = Some(cvkg_core::spring::SpringParams::snappy());
        }
        let snap = world.snapshot();

        if let Some(b) = world.body_mut(id) {
            b.mass = 9.0;
            b.inertia = 9.0;
            b.force = Vec2::ZERO;
            b.force_3d = Vec3::ZERO;
            b.sleep_counter = 0;
            b.target_transform_3d = None;
        }
        if let Some(c) = world.colliders.first_mut() {
            c.offset_3d = Vec3::ZERO;
            c.user_data = 0;
        }

        world
            .restore(&snap)
            .unwrap_or_else(|e| panic!("restore failed: {e}"));
        let restored = world.body(id);
        assert!(restored.is_some());
        if let Some(b) = restored {
            assert!((b.mass - 2.0).abs() < 1e-6);
            assert!(b.inertia.is_finite());
            assert_eq!(b.force, Vec2::new(1.0, 2.0));
            assert_eq!(b.force_3d, Vec3::new(3.0, 4.0, 5.0));
            assert_eq!(b.sleep_counter, 12);
            assert!(b.target_transform_3d.is_some());
        }
        if let Some(c) = world.colliders.first() {
            assert_eq!(c.offset_3d, Vec3::new(3.0, 4.0, 5.0));
            assert_eq!(c.user_data, 99);
        }
        let new_id = world.add_body(RigidBody::new(1.0, &shape));
        assert!(new_id != id, "restored world must advance next_body_id");
    }

    #[test]
    fn variable_timestep_clamps_extreme_dt() {
        let cfg = WorldConfig {
            fixed_timestep: None,
            ..WorldConfig::default()
        };
        let mut world = PhysicsWorld::new(cfg);
        let shape = Shape::circle(1.0);
        let mut body = RigidBody::new(1.0, &shape);
        body.velocity = Vec2::new(10.0, 0.0);
        let id = world.add_body(body);

        world.step(1000.0);
        let b = world.body(id).expect("body exists");
        assert!(b.position.x.is_finite());
        assert!(
            b.position.x <= 1.5,
            "variable dt should be clamped; got x={}",
            b.position.x
        );
    }
}
