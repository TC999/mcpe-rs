//! `SharedConstants` 常量表。
//!
//! 源：`cpp/handheld/src/SharedConstants.h`（只读）。每个常量都标注源行号；
//! 未在源中出现的值不得出现在本模块（03 §1「不发明 API」）。

/// 世界生成器版本（源 `SharedConstants.h:6-9`，`enum LevelGeneratorVersion`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum LevelGeneratorVersion {
    /// `LGV_ORIGINAL = 0`（源 `SharedConstants.h:8`）
    Original = 0,
}

/// `SharedConstants::NetworkProtocolVersion = 9`（源 `SharedConstants.h:19`；:18 注释 `0.6.0 uses NPv9`）。
pub const NETWORK_PROTOCOL_VERSION: i32 = 9;
/// `SharedConstants::NetworkProtocolLowestSupportedVersion = 9`（源 `SharedConstants.h:20`）。
pub const NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION: i32 = 9;
/// `SharedConstants::GameProtocolVersion = 1`（源 `SharedConstants.h:21`）。
pub const GAME_PROTOCOL_VERSION: i32 = 1;
/// `SharedConstants::GameProtocolLowestSupportedVersion = 1`（源 `SharedConstants.h:22`）。
pub const GAME_PROTOCOL_LOWEST_SUPPORTED_VERSION: i32 = 1;
/// `SharedConstants::StorageVersion = 3`（源 `SharedConstants.h:24`）。
pub const STORAGE_VERSION: i32 = 3;
/// `SharedConstants::MaxChatLength = 100`（源 `SharedConstants.h:26`）。
pub const MAX_CHAT_LENGTH: i32 = 100;
/// `SharedConstants::TicksPerSecond = 20`（源 `SharedConstants.h:28`）。
pub const TICKS_PER_SECOND: i32 = 20;
/// `SharedConstants::GeneratorVersion = (int)LGV_ORIGINAL`（源 `SharedConstants.h:30`）。
pub const GENERATOR_VERSION: i32 = LevelGeneratorVersion::Original as i32;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_versions_match_source() {
        assert_eq!(NETWORK_PROTOCOL_VERSION, 9);
        assert_eq!(NETWORK_PROTOCOL_LOWEST_SUPPORTED_VERSION, 9);
        assert_eq!(GAME_PROTOCOL_VERSION, 1);
        assert_eq!(GAME_PROTOCOL_LOWEST_SUPPORTED_VERSION, 1);
    }

    #[test]
    fn storage_and_chat_and_tick_match_source() {
        assert_eq!(STORAGE_VERSION, 3);
        assert_eq!(MAX_CHAT_LENGTH, 100);
        assert_eq!(TICKS_PER_SECOND, 20);
    }

    #[test]
    fn generator_version_is_original() {
        assert_eq!(LevelGeneratorVersion::Original as i32, 0);
        assert_eq!(GENERATOR_VERSION, 0);
    }
}
