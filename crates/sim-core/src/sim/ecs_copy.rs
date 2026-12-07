//! A copy of the world's entities, for keeping the world as it was at a tick and going back to
//! it: a replay's timeline seeks from such copies (replay.rs, the game's src/driver.rs).
//!
//! `hecs` cannot copy a world by itself, because it does not know how to copy a component, so
//! every component type is listed here. A copy keeps each entity's handle, which the world's
//! lists hold, and checks that it copied every component of every entity: a component type
//! missing from the list panics instead of quietly going missing.

use std::ops::{Deref, DerefMut};

/// The world's entities, which a copy of the world copies.
#[derive(Default)]
pub struct Ecs(pub hecs::World);

impl Deref for Ecs {
    type Target = hecs::World;
    fn deref(&self) -> &hecs::World {
        &self.0
    }
}

impl DerefMut for Ecs {
    fn deref_mut(&mut self) -> &mut hecs::World {
        &mut self.0
    }
}

impl Clone for Ecs {
    fn clone(&self) -> Self {
        let mut copy = hecs::World::new();
        let mut builder = hecs::EntityBuilderClone::new();
        for entity in self.0.iter() {
            let mut copied = 0;
            copy_components(entity, &mut builder, &mut copied);
            let had = entity.component_types().count();
            assert_eq!(copied, had, "a component of entity {:?} is not in ecs_copy's list, so the world cannot be copied", entity.entity());
            copy.spawn_at(entity.entity(), &builder.build());
            builder = hecs::EntityBuilderClone::new();
        }
        Self(copy)
    }
}

/// Every component type an entity can have, in `components.rs`.
macro_rules! components {
    ($($component:ident),* $(,)?) => {
        fn copy_components(entity: hecs::EntityRef<'_>, builder: &mut hecs::EntityBuilderClone, copied: &mut usize) {
            $(
                if let Some(component) = entity.get::<&super::components::$component>() {
                    builder.add((*component).clone());
                    *copied += 1;
                }
            )*
        }
    };
}

components!(SimId,Team,PlayerId,Kills,MoveClass,Position,Velocity,UnitStats,Health,Combat,Projectile,OrderKind,Transport,Boarding,Carried,LeavingFactory,Order,Blueprinted,Construction,Footprint,Adjacency,BuildTask,Turning,Flight,Salvo,ExtraWeapons,ExtraWeapon,Artillery,NoseGun,Setup,Scatter,AntiAir,Fused,Beam,Torpedo,BombBay,Homing,Falling,Lobbed,HighArc,Turret,DischargeWeapon,DischargeOrder,Discharged,Veterancy,VetDamage,Shield,Launcher,MissileDefense,TorpedoDefense,Missile,NuclearFlight,Upgrading,Intel,BeingCaptured,Enhancements,Enhancing,Teleporting,SelfDestructing,Paused,OrderQueue,Builder,Factory,MissileQueue,Patrol,WreckKind,Wreck,Settling,Stunned,Held,TractorBeam,StunWeapon,Stunning);
