---
id: PORT-CLIENT-119
title: "桌面指针锁定与原始鼠标增量（S1 遗留）"
status: review
owner: ai
owned_paths:
  - crates/mc-platform/src/window.rs
depends_on: [PORT-WORLD-044]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

补齐 S1 遗留「指针锁定」：窗口创建后抓取指针并隐藏光标；鼠标视角走 winit 的
原始相对增量（DeviceEvent::MouseMotion），避免窗口边界截断。

## 2. 行为规格

- 源 GrabMouse（GameRenderer.cpp）：进入游戏后鼠标锁定，Mouse.getDX/DY 为增量；
- Windows 平台仅支持 CursorGrabMode::Confined（Locked 不支持）；
- 指针锁定后 CursorMoved 的绝对坐标不再驱动视角，只记录位置备点击换算；
- DeviceEvent::MouseMotion 提供相对增量，直接送入 InputEvent::MouseMotion。

## 3. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 窗口失焦/暂停时释放指针 | 源 toggleGrabMouse | 未实现 | 屏幕栈/暂停卡后续 |
| 灵敏度曲线 | 源固定公式 | client tick 内已有 | 保持不变 |

## 4. 验收标准

- [x] 窗口创建后抓取+隐藏指针（失败静默，不影响无头环境）
- [x] 鼠标视角使用 DeviceEvent::MouseMotion 原始增量
- [x] CursorMoved 不再产生重复视角增量
- [x] fmt / clippy 全绿；s1_play 回归通过

## 5. 证据

| 项 | 结果 |
|---|---|
| 测试 | cargo test -p mc-client --test s1_play 23/23（回归） |
| clippy | cargo clippy -p mc-platform -p mc-client --all-targets -- -D warnings 全绿 |
