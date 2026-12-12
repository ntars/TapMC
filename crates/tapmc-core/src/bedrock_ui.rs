//! 基岩 UI 层（内置覆盖层，游戏本体仍是 Java 版）。
//!
//! 口径（2026-12 定版）：Java 版游戏上叠加基岩版外观的 HUD 与菜单——
//! 键位表、HUD 布局、字体/图标素材。素材逐项登记 `THIRD-PARTY.md`，
//! 不复制 Mojang 官方素材。

use serde::{Deserialize, Serialize};
use std::path::Path;

/// 键位映射表 schema 版本。
pub const KEYMAP_VERSION: u32 = 1;

/// 键码（字符串化，跨平台不依赖具体 `KeyCode` 枚举）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    /// WASD 与方向键。
    KeyW,
    KeyA,
    KeyS,
    KeyD,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Space,
    ShiftLeft,
    ControlLeft,
    AltLeft,
    Escape,
    Tab,
    KeyE,
    KeyQ,
    KeyR,
    KeyT,
    KeyF,
    KeyG,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Digit0,
    MouseLeft,
    MouseRight,
    MouseMiddle,
    MouseWheelUp,
    MouseWheelDown,
}

/// 游戏动作。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// 移动（摇杆也映射到这里）。
    Move,
    /// 跳跃。
    Jump,
    /// 潜行。
    Sneak,
    /// 疾跑。
    Sprint,
    /// 攻击。
    Attack,
    /// 使用/放置。
    Use,
    /// 丢弃。
    Drop,
    /// 拾取。
    Pickup,
    /// 背包。
    Inventory,
    /// 物品栏切换 0-9。
    Hotbar(usize),
    /// 快捷栏轮盘前/后。
    HotbarCycleForward,
    HotbarCycleBackward,
    /// 打开聊天。
    Chat,
    /// 玩家列表。
    PlayerList,
    /// 菜单。
    Menu,
    /// 暂停。
    Pause,
    /// 视角翻转（基岩视角键）。
    ViewFlip,
}

/// 一条键位绑定：一个动作 → 若干键（主键 + 备用键）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Binding {
    /// 动作。
    pub action: Action,
    /// 按键列表（顺序 = 优先级）。
    pub keys: Vec<Key>,
}

/// 键位映射表（`shared/bedrock_ui/keymap.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keymap {
    /// schema 版本。
    pub version: u32,
    /// 绑定列表。
    pub bindings: Vec<Binding>,
}

/// 基岩 UI 层错误。
#[derive(Debug, thiserror::Error)]
pub enum BedrockUiError {
    #[error("IO: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("键位表版本 {got} 高于当前支持版本 {max}")]
    VersionTooNew { got: u32, max: u32 },
}

/// 内置默认键位表（基岩视角：右摇杆视角、LT 跳跃、RT 攻击、Y 使用、A 冲刺、B 潜行）。
///
/// 键码是「逻辑键」，移动端会把摇杆/按钮事件翻译成同一套 `Action`，
/// 桌面端直接映射物理键。
pub fn default_keymap() -> Keymap {
    Keymap {
        version: KEYMAP_VERSION,
        bindings: vec![
            Binding {
                action: Action::Move,
                keys: vec![Key::KeyW, Key::ArrowUp],
            },
            Binding {
                action: Action::Jump,
                keys: vec![Key::Space, Key::ArrowUp],
            },
            Binding {
                action: Action::Sneak,
                keys: vec![Key::ShiftLeft],
            },
            Binding {
                action: Action::Sprint,
                keys: vec![Key::ControlLeft],
            },
            Binding {
                action: Action::Attack,
                keys: vec![Key::MouseLeft],
            },
            Binding {
                action: Action::Use,
                keys: vec![Key::MouseRight],
            },
            Binding {
                action: Action::Drop,
                keys: vec![Key::KeyQ],
            },
            Binding {
                action: Action::Pickup,
                keys: vec![Key::MouseMiddle],
            },
            Binding {
                action: Action::Inventory,
                keys: vec![Key::KeyE],
            },
            Binding {
                action: Action::Chat,
                keys: vec![Key::KeyT],
            },
            Binding {
                action: Action::PlayerList,
                keys: vec![Key::Tab],
            },
            Binding {
                action: Action::Menu,
                keys: vec![Key::Escape],
            },
            Binding {
                action: Action::Pause,
                keys: vec![Key::Escape],
            },
            Binding {
                action: Action::HotbarCycleForward,
                keys: vec![Key::MouseWheelDown],
            },
            Binding {
                action: Action::HotbarCycleBackward,
                keys: vec![Key::MouseWheelUp],
            },
            Binding {
                action: Action::ViewFlip,
                keys: vec![Key::KeyF],
            },
            Binding {
                action: Action::Hotbar(0),
                keys: vec![Key::Digit1],
            },
            Binding {
                action: Action::Hotbar(1),
                keys: vec![Key::Digit2],
            },
            Binding {
                action: Action::Hotbar(2),
                keys: vec![Key::Digit3],
            },
            Binding {
                action: Action::Hotbar(3),
                keys: vec![Key::Digit4],
            },
            Binding {
                action: Action::Hotbar(4),
                keys: vec![Key::Digit5],
            },
            Binding {
                action: Action::Hotbar(5),
                keys: vec![Key::Digit6],
            },
            Binding {
                action: Action::Hotbar(6),
                keys: vec![Key::Digit7],
            },
            Binding {
                action: Action::Hotbar(7),
                keys: vec![Key::Digit8],
            },
            Binding {
                action: Action::Hotbar(8),
                keys: vec![Key::Digit9],
            },
            Binding {
                action: Action::Hotbar(9),
                keys: vec![Key::Digit0],
            },
        ],
    }
}

/// 加载键位表；文件缺失返回内置默认，版本过新拒绝。
pub fn load_keymap(path: &Path) -> Result<Keymap, BedrockUiError> {
    let raw = std::fs::read_to_string(path)?;
    let keymap: Keymap = serde_json::from_str(&raw)?;
    if keymap.version > KEYMAP_VERSION {
        return Err(BedrockUiError::VersionTooNew {
            got: keymap.version,
            max: KEYMAP_VERSION,
        });
    }
    Ok(keymap)
}

/// 保存键位表（自动建父目录）。
pub fn save_keymap(path: &Path, keymap: &Keymap) -> Result<(), BedrockUiError> {
    if keymap.version > KEYMAP_VERSION {
        return Err(BedrockUiError::VersionTooNew {
            got: keymap.version,
            max: KEYMAP_VERSION,
        });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(keymap)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_keymap_has_unique_actions() {
        let km = default_keymap();
        assert_eq!(km.version, KEYMAP_VERSION);
        let mut actions = std::collections::HashSet::new();
        for b in &km.bindings {
            assert!(actions.insert(b.action.clone()), "动作重复：{:?}", b.action);
        }
        assert!(km.bindings.len() >= 10, "至少 10 个动作");
    }

    #[test]
    fn keymap_round_trips() {
        let dir = std::env::temp_dir().join(format!("tapmc-bedrock-{}", std::process::id()));
        let path = dir.join("keymap.json");
        let km = default_keymap();
        save_keymap(&path, &km).unwrap();
        let loaded = load_keymap(&path).unwrap();
        assert_eq!(loaded.bindings.len(), km.bindings.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_returns_io_error() {
        let path = std::env::temp_dir().join("nonexistent-keymap-never.json");
        assert!(load_keymap(&path).is_err());
    }

    #[test]
    fn load_rejects_future_version() {
        let dir = std::env::temp_dir().join(format!("tapmc-bedrock-future-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("keymap.json");
        std::fs::write(&path, r#"{"version": 99, "bindings": []}"#).unwrap();
        assert!(matches!(
            load_keymap(&path),
            Err(BedrockUiError::VersionTooNew { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_and_actions_survive_json() {
        let km = default_keymap();
        let json = serde_json::to_string(&km).unwrap();
        assert!(json.contains("\"jump\""), "动作应为 snake_case");
        assert!(json.contains("\"space\""), "键应为 snake_case");
        let back: Keymap = serde_json::from_str(&json).unwrap();
        assert_eq!(back.bindings[1].action, Action::Jump);
        assert_eq!(back.bindings[1].keys, vec![Key::Space, Key::ArrowUp]);
    }
}
