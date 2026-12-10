//! 熔炉燃烧/熔炼 tick（源 world/level/tile/entity/FurnaceTileEntity.cpp）。
//! 对应 PORT-CLIENT-052：点燃/燃烧/熔炼进度。

pub const BURN_INTERVAL: i32 = 200;
pub const SLOT_FUEL: usize = 1;
pub const SLOT_RESULT: usize = 2;

pub struct FurnaceEntity {
    pub lit_time: i32,
    pub lit_duration: i32,
    pub tick_count: i32,
    pub fuel_count: i32,
}

impl FurnaceEntity {
    pub fn tick(&mut self, can_burn: bool, burn_duration: i32) -> (bool, bool, i32) {
        let was_lit = self.lit_time > 0;
        let mut changed = false;
        if self.lit_time > 0 {
            self.lit_time -= 1;
        }
        if self.lit_time == 0 && can_burn {
            self.lit_duration = burn_duration;
            self.lit_time = burn_duration;
            if self.lit_time > 0 {
                changed = true;
                if self.fuel_count > 0 {
                    self.fuel_count -= 1;
                }
            }
        }
        if self.is_lit() && can_burn {
            self.tick_count += 1;
            if self.tick_count == BURN_INTERVAL {
                self.tick_count = 0;
                changed = true;
            }
        } else {
            self.tick_count = 0;
        }
        if was_lit != (self.lit_time > 0) {
            changed = true;
        }
        (changed, was_lit, self.lit_time)
    }

    fn is_lit(&self) -> bool {
        self.lit_time > 0
    }
}
