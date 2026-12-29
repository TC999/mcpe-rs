//! 源 `JoinGameScreen`（client/gui/screens/JoinGameScreen.{h,cpp}）+ `AvailableGamesList` 的 headless 模型
//! （ADR-002 阶段 4c 后续-3，PORT-NET-120）。
//!
//! 模型覆盖：按钮状态（`bJoin`/`bBack`）、`AvailableGamesList` 的 `copiedServerList`/`selectedItem`、
//! `tick()` 的列表刷新与按地址恢复选择、按钮点击结果（Join/Back）与 `handleBackEvent`。
//! 渲染/触摸控件属 GUI 平台层，不在本卡（差异登记）。

use mc_net::raknet_instance::PingedCompatibleServer;

/// 源 `JoinGameScreen::buttonClicked` 的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinGameAction {
    /// 无动作（按钮点击无效/未选中）。
    None,
    /// `bJoin.id` 且选中有效 → 源 `minecraft->joinMultiplayer(selectedServer)`。
    Join(PingedCompatibleServer),
    /// `bBack.id` / `handleBackEvent(false)` → 源 `cancelLocateMultiplayer(); screenChooser.setScreen(SCREEN_STARTMENU)`。
    BackToStartMenu,
}

/// 源 `JoinGameScreen`（JoinGameScreen.h:45-69 + JoinGameScreen.cpp:7-167）。
#[derive(Debug, Clone)]
pub struct JoinGameScreen {
    /// 源 `gamesList->copiedServerList`（每次 tick 由 raknet 服务器列表刷新）。
    pub copied_server_list: Vec<PingedCompatibleServer>,
    /// 源 `gamesList->selectedItem`（-1 = 未选中）。
    pub selected_item: i32,
    /// 源 `bJoin.active`。
    pub join_active: bool,
    /// 源 `bBack.active`。
    pub back_active: bool,
}

impl Default for JoinGameScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl JoinGameScreen {
    /// 源 `JoinGameScreen::JoinGameScreen()`（JoinGameScreen.cpp:7-14）：`bJoin.active = false`；
    /// `bBack` 默认 active（Button 构造默认 true）；`gamesList` 为空表。
    pub fn new() -> Self {
        JoinGameScreen {
            copied_server_list: Vec::new(),
            selected_item: -1,
            join_active: false,
            back_active: true,
        }
    }

    /// 源 `JoinGameScreen::isIndexValid(int index)`（JoinGameScreen.cpp:56-59）：
    /// `gamesList && index >= 0 && index < gamesList->getNumberOfItems()`。
    pub fn is_index_valid(&self, index: i32) -> bool {
        index >= 0 && (index as usize) < self.copied_server_list.len()
    }

    /// 源 `AvailableGamesList::selectItem(int item, bool doubleClick)`（JoinGameScreen.h:32-33）：
    /// `selectedItem = item`（`doubleClick` 未使用）。`bJoin.active` 由 `tick()` 更新（源 :103）。
    pub fn select_item(&mut self, index: i32) {
        self.selected_item = index;
    }

    /// 源 `JoinGameScreen::tick()`（JoinGameScreen.cpp:61-104）：
    /// `serverList` 来自 `raknetInstance->getServerList()`，先过滤 `name.GetLength() > 0`；
    /// - size 变化：备份选中项、替换 `copiedServerList`、`selectItem(-1, false)`、按 `address` 恢复选中；
    /// - size 相同：逐 `address` 刷新 `name`（保持选择）；
    /// - 末尾 `bJoin.active = isIndexValid(selectedItem)`。
    pub fn tick(&mut self, server_list: &[PingedCompatibleServer]) {
        let visible: Vec<PingedCompatibleServer> = server_list
            .iter()
            .filter(|s| !s.name.is_empty())
            .cloned()
            .collect();
        if visible.len() != self.copied_server_list.len() {
            let selected_server = if self.is_index_valid(self.selected_item) {
                Some(self.copied_server_list[self.selected_item as usize].clone())
            } else {
                None
            };
            self.copied_server_list = visible;
            self.selected_item = -1;
            if let Some(selected) = selected_server {
                for (i, server) in self.copied_server_list.iter().enumerate() {
                    if server.address == selected.address {
                        self.selected_item = i as i32;
                        break;
                    }
                }
            }
        } else {
            for copied in self.copied_server_list.iter_mut() {
                for server in &visible {
                    if server.address == copied.address {
                        copied.name = server.name.clone();
                    }
                }
            }
        }
        self.join_active = self.is_index_valid(self.selected_item);
    }

    /// 源 `JoinGameScreen::buttonClicked(Button* button)`（JoinGameScreen.cpp:21-37）的 `bJoin.id` 分支：
    /// 选中有效 → `PingedCompatibleServer selectedServer = copiedServerList[selectedItem];
    /// minecraft->joinMultiplayer(selectedServer); bJoin.active=false; bBack.active=false;
    /// minecraft->setScreen(new ProgressScreen());`。
    pub fn click_join(&mut self) -> JoinGameAction {
        if !self.is_index_valid(self.selected_item) {
            return JoinGameAction::None;
        }
        let selected = self.copied_server_list[self.selected_item as usize].clone();
        self.join_active = false;
        self.back_active = false;
        JoinGameAction::Join(selected)
    }

    /// 源 `JoinGameScreen::buttonClicked` 的 `bBack.id` 分支（JoinGameScreen.cpp:38-42）：
    /// `cancelLocateMultiplayer(); screenChooser.setScreen(SCREEN_STARTMENU);`。
    pub fn click_back(&mut self) -> JoinGameAction {
        JoinGameAction::BackToStartMenu
    }

    /// 源 `JoinGameScreen::handleBackEvent(bool isDown)`（JoinGameScreen.cpp:45-53）：
    /// `!isDown` → `cancelLocateMultiplayer(); screenChooser.setScreen(SCREEN_STARTMENU); return true;`。
    pub fn handle_back_event(&mut self, is_down: bool) -> JoinGameAction {
        if is_down {
            JoinGameAction::None
        } else {
            JoinGameAction::BackToStartMenu
        }
    }

    /// 源 `JoinGameScreen::isInGameScreen()`（JoinGameScreen.cpp:167）：`false`。
    pub fn is_in_game_screen(&self) -> bool {
        false
    }

    /// 源 `JoinGameScreen::render`（:149-164）的扫描/禁用提示文本（非 WIN32/RPI 宏）。
    pub fn status_text(has_network: bool) -> &'static str {
        if has_network {
            "Scanning for WiFi Games..."
        } else {
            "WiFi is disabled"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mc_net::raknet_instance::SystemAddress;

    fn server(name: &str, ip: [u8; 4], port: u16) -> PingedCompatibleServer {
        PingedCompatibleServer {
            name: name.to_string(),
            address: SystemAddress {
                binary_address: u32::from_le_bytes(ip),
                port,
            },
            ping_time: 0,
            is_special: false,
        }
    }

    #[test]
    fn tick_filters_empty_names_and_join_inactive_without_selection() {
        let mut screen = JoinGameScreen::new();
        assert!(!screen.join_active);
        assert!(screen.back_active);
        screen.tick(&[
            server("A", [10, 0, 0, 1], 19132),
            server("", [10, 0, 0, 2], 19132),
        ]);
        assert_eq!(screen.copied_server_list.len(), 1);
        assert_eq!(screen.copied_server_list[0].name, "A");
        assert_eq!(screen.selected_item, -1);
        assert!(!screen.join_active);
    }

    #[test]
    fn selection_restored_by_address_when_list_size_changes() {
        let mut screen = JoinGameScreen::new();
        let a = server("A", [10, 0, 0, 1], 19132);
        let b = server("B", [10, 0, 0, 2], 19132);
        let c = server("C", [10, 0, 0, 3], 19132);
        screen.tick(&[a.clone(), b.clone()]);
        screen.select_item(0);
        screen.tick(&[a.clone(), b.clone()]);
        assert!(screen.join_active, "tick 后 bJoin.active = isIndexValid");
        // 列表 size 变化（C 加入）：原选中 A 按地址恢复 → 仍为 A（新列表 index=1）。
        screen.tick(&[c.clone(), a.clone(), b.clone()]);
        assert_eq!(screen.selected_item, 1);
        assert_eq!(screen.copied_server_list[1].address, a.address);
        assert!(screen.join_active);
        // 原选中 A 被移除 → 选择清空、join 失效。
        screen.select_item(1);
        screen.tick(&[c.clone(), b.clone()]);
        assert_eq!(screen.selected_item, -1);
        assert!(!screen.join_active);
    }

    #[test]
    fn same_size_refreshes_names_and_keeps_selection() {
        let mut screen = JoinGameScreen::new();
        let a = server("Old A", [10, 0, 0, 1], 19132);
        let b = server("B", [10, 0, 0, 2], 19132);
        screen.tick(&[a.clone(), b.clone()]);
        screen.select_item(1);
        screen.tick(&[server("New A", [10, 0, 0, 1], 19132), b.clone()]);
        assert_eq!(screen.selected_item, 1);
        assert_eq!(screen.copied_server_list[0].name, "New A");
        assert_eq!(screen.copied_server_list[1].name, "B");
        assert!(screen.join_active);
    }

    #[test]
    fn click_join_returns_selected_server_and_disables_buttons() {
        let mut screen = JoinGameScreen::new();
        let a = server("A", [10, 0, 0, 1], 19132);
        let b = server("B", [10, 0, 0, 2], 19132);
        screen.tick(&[a.clone(), b.clone()]);
        // 未选中 → None。
        assert_eq!(screen.click_join(), JoinGameAction::None);
        screen.select_item(1);
        screen.tick(&[a.clone(), b.clone()]);
        let action = screen.click_join();
        assert_eq!(action, JoinGameAction::Join(b.clone()));
        assert!(!screen.join_active);
        assert!(!screen.back_active);
        // 越界选择 → None。
        let mut screen2 = JoinGameScreen::new();
        screen2.tick(std::slice::from_ref(&a));
        screen2.select_item(1);
        screen2.tick(std::slice::from_ref(&a));
        assert!(!screen2.join_active);
        assert_eq!(screen2.click_join(), JoinGameAction::None);
    }

    #[test]
    fn back_button_and_back_event_return_to_start_menu() {
        let mut screen = JoinGameScreen::new();
        assert_eq!(screen.click_back(), JoinGameAction::BackToStartMenu);
        assert_eq!(screen.handle_back_event(true), JoinGameAction::None);
        assert_eq!(
            screen.handle_back_event(false),
            JoinGameAction::BackToStartMenu
        );
        assert!(!screen.is_in_game_screen());
        assert_eq!(
            JoinGameScreen::status_text(true),
            "Scanning for WiFi Games..."
        );
        assert_eq!(JoinGameScreen::status_text(false), "WiFi is disabled");
    }
}
