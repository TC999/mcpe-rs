//! 开关按钮（源 gui/components/ImageButton.cpp 的 OptionButton）。
//!
//! 对应 PORT-CLIENT-031：浮点选项（如声音开关映射到 0/1）与布尔选项的切换语义，
//! 以及贴图第二帧状态的推导。

use crate::options::Options;

/// 源 OptionButton::ButtonId。
pub const OPTION_BUTTON_ID: i32 = 9_999_999;

/// 源 OptionButton 的状态。
#[derive(Debug, Clone, PartialEq)]
pub struct OptionButton {
    pub option_index: usize,
    pub is_float: bool,
    pub on_value: f32,
    pub off_value: f32,
    pub current: f32,
    pub second_image: bool,
}

impl OptionButton {
    /// 源构造器（布尔选项）。
    pub fn new_bool(option_index: usize) -> Self {
        OptionButton {
            option_index,
            is_float: false,
            on_value: 0.0,
            off_value: 0.0,
            current: 0.0,
            second_image: false,
        }
    }

    /// 源构造器（浮点选项，如 SOUND 的 1/0）。
    pub fn new_float(option_index: usize, on_value: f32, off_value: f32) -> Self {
        OptionButton {
            option_index,
            is_float: true,
            on_value,
            off_value,
            current: 0.0,
            second_image: false,
        }
    }

    /// 源 isSecondImage：直接返回内部状态（忽略 hovered）。
    pub fn is_second_image(&self) -> bool {
        self.second_image
    }

    /// 源 toggle(options)：浮点按阈值切换，布尔走 toggle(index, 1)，随后刷新贴图状态。
    pub fn toggle(&mut self, options: &mut Options) {
        if self.is_float {
            let value = if (self.current - self.on_value).abs() < 0.01 {
                self.off_value
            } else {
                self.on_value
            };
            options.set_float(self.option_index, value);
        } else {
            options.toggle(self.option_index, 1);
        }
        self.update_image(options);
    }

    /// 源 updateImage(options)。
    pub fn update_image(&mut self, options: &Options) {
        if self.is_float {
            self.current = options.get_progress_value(self.option_index);
            self.second_image = (self.current - self.on_value).abs() < 0.01;
        } else {
            self.second_image = options.get_boolean_value(self.option_index);
        }
    }
}
