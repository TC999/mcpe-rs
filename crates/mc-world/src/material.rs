//! 材质体系（源 `world/level/material/`）。
//!
//! 27 种材质，行为由 4 个子类 + 基类默认值决定。
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-007.md`。

/// 材质的实现变体（源 4 个子类）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    /// 源 `Material` 基类。
    Base,
    /// 源 `GasMaterial`（`GasMaterial.h`）。
    Gas,
    /// 源 `LiquidMaterial`（`LiquidMaterial.h`）。
    Liquid,
    /// 源 `DecorationMaterial`（`DecorationMaterial.h`）。
    Decoration,
    /// 源 `WebMaterial`（`WebMaterial.h`）。
    Web,
}

/// 材质。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Material {
    pub kind: MaterialKind,
    pub flammable: bool,
    pub never_buildable: bool,
    pub always_destroyable: bool,
    pub replaceable: bool,
}

impl Material {
    /// 源 `Material::isLiquid()`。
    pub const fn is_liquid(&self) -> bool {
        matches!(self.kind, MaterialKind::Liquid)
    }

    /// 源 `Material::isSolid()`。
    pub const fn is_solid(&self) -> bool {
        !matches!(
            self.kind,
            MaterialKind::Gas | MaterialKind::Liquid | MaterialKind::Decoration
        )
    }

    /// 源 `Material::blocksLight()`。
    pub const fn blocks_light(&self) -> bool {
        !matches!(self.kind, MaterialKind::Gas | MaterialKind::Decoration)
    }

    /// 源 `Material::blocksMotion()`。
    pub const fn blocks_motion(&self) -> bool {
        matches!(self.kind, MaterialKind::Base)
    }

    /// 源 `Material::isSolidBlocking()`。
    pub const fn is_solid_blocking(&self) -> bool {
        if self.never_buildable {
            return false;
        }
        self.blocks_motion()
    }

    /// 源 `Material::letsWaterThrough()`。
    pub const fn lets_water_through(&self) -> bool {
        !self.is_liquid() && !self.is_solid()
    }
}

/// 27 种材质（源 `Material::initMaterials`，`Material.cpp:39-65`）。
pub mod materials {
    use super::{Material, MaterialKind};

    pub const AIR: Material = Material {
        kind: MaterialKind::Gas,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: true,
    };
    pub const DIRT: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const WOOD: Material = Material {
        kind: MaterialKind::Base,
        flammable: true,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const STONE: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: false,
        replaceable: false,
    };
    pub const METAL: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: false,
        replaceable: false,
    };
    pub const WATER: Material = Material {
        kind: MaterialKind::Liquid,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: true,
    };
    pub const LAVA: Material = Material {
        kind: MaterialKind::Liquid,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: true,
    };
    pub const LEAVES: Material = Material {
        kind: MaterialKind::Base,
        flammable: true,
        never_buildable: true,
        always_destroyable: true,
        replaceable: false,
    };
    pub const PLANT: Material = Material {
        kind: MaterialKind::Decoration,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const REPLACEABLE_PLANT: Material = Material {
        kind: MaterialKind::Decoration,
        flammable: true,
        never_buildable: false,
        always_destroyable: true,
        replaceable: true,
    };
    pub const SPONGE: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const CLOTH: Material = Material {
        kind: MaterialKind::Base,
        flammable: true,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const FIRE: Material = Material {
        kind: MaterialKind::Gas,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: true,
    };
    pub const SAND: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const DECORATION: Material = Material {
        kind: MaterialKind::Decoration,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const GLASS: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: true,
        always_destroyable: true,
        replaceable: false,
    };
    pub const EXPLOSIVE: Material = Material {
        kind: MaterialKind::Base,
        flammable: true,
        never_buildable: true,
        always_destroyable: true,
        replaceable: false,
    };
    pub const CORAL: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const ICE: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: true,
        always_destroyable: true,
        replaceable: false,
    };
    pub const TOP_SNOW: Material = Material {
        kind: MaterialKind::Decoration,
        flammable: false,
        never_buildable: true,
        always_destroyable: false,
        replaceable: true,
    };
    pub const SNOW: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: false,
        replaceable: false,
    };
    pub const CACTUS: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: true,
        always_destroyable: true,
        replaceable: false,
    };
    pub const CLAY: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const VEGETABLE: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const PORTAL: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const CAKE: Material = Material {
        kind: MaterialKind::Base,
        flammable: false,
        never_buildable: false,
        always_destroyable: true,
        replaceable: false,
    };
    pub const WEB: Material = Material {
        kind: MaterialKind::Web,
        flammable: false,
        never_buildable: false,
        always_destroyable: false,
        replaceable: false,
    };

    /// 按源 `initMaterials` 的声明顺序（`Material.cpp:39-65`）。
    pub const ALL: [(&str, Material); 27] = [
        ("air", AIR),
        ("dirt", DIRT),
        ("wood", WOOD),
        ("stone", STONE),
        ("metal", METAL),
        ("water", WATER),
        ("lava", LAVA),
        ("leaves", LEAVES),
        ("plant", PLANT),
        ("replaceable_plant", REPLACEABLE_PLANT),
        ("sponge", SPONGE),
        ("cloth", CLOTH),
        ("fire", FIRE),
        ("sand", SAND),
        ("decoration", DECORATION),
        ("glass", GLASS),
        ("explosive", EXPLOSIVE),
        ("coral", CORAL),
        ("ice", ICE),
        ("topSnow", TOP_SNOW),
        ("snow", SNOW),
        ("cactus", CACTUS),
        ("clay", CLAY),
        ("vegetable", VEGETABLE),
        ("portal", PORTAL),
        ("cake", CAKE),
        ("web", WEB),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gas_material_behaves_like_source() {
        let m = materials::AIR;
        assert!(!m.is_solid());
        assert!(!m.blocks_light());
        assert!(!m.blocks_motion());
        assert!(m.replaceable);
        assert!(!m.is_liquid());
    }

    #[test]
    fn liquid_material_behaves_like_source() {
        let m = materials::WATER;
        assert!(m.is_liquid());
        assert!(!m.is_solid());
        assert!(!m.blocks_motion());
        assert!(
            m.blocks_light(),
            "LiquidMaterial 未覆写 blocksLight，应为 true"
        );
        assert!(m.replaceable);
    }

    #[test]
    fn decoration_material_behaves_like_source() {
        let m = materials::PLANT;
        assert!(!m.is_solid());
        assert!(!m.blocks_light());
        assert!(!m.blocks_motion());
        assert!(!m.replaceable, "plant 未调 replaceable()");
    }

    #[test]
    fn web_material_behaves_like_source() {
        let m = materials::WEB;
        assert!(!m.blocks_motion());
        assert!(!m.always_destroyable);
        assert!(m.is_solid(), "WebMaterial 未覆写 isSolid");
        assert!(m.blocks_light(), "WebMaterial 未覆写 blocksLight");
    }

    #[test]
    fn base_material_defaults() {
        let m = materials::DIRT;
        assert!(m.is_solid());
        assert!(m.blocks_light());
        assert!(m.blocks_motion());
        assert!(m.always_destroyable);
        assert!(!m.flammable);
    }

    #[test]
    fn solid_blocking_respects_never_buildable() {
        // glass: neverBuildable → isSolidBlocking false
        assert!(!materials::GLASS.is_solid_blocking());
        // dirt: 正常 → true
        assert!(materials::DIRT.is_solid_blocking());
        // air: Gas → blocksMotion false → false
        assert!(!materials::AIR.is_solid_blocking());
    }

    #[test]
    fn lets_water_through_matches_formula() {
        assert!(!materials::WATER.lets_water_through(), "液体不让水通过");
        assert!(!materials::DIRT.lets_water_through(), "固体不让水通过");
        assert!(materials::AIR.lets_water_through(), "气体让水通过");
        assert!(materials::PLANT.lets_water_through(), "植物让水通过");
    }

    #[test]
    fn all_materials_present() {
        assert_eq!(materials::ALL.len(), 27);
    }
}
