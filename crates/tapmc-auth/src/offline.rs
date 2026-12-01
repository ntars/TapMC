//! 离线账户与用户名规范化。
//!
//! 这两件事看起来是小事，但都是「错了很难查」的那一类：
//!
//! - 用户名里带空格/中文 → 能进单人、连服务器被踢且没有报错（服务端日志里只有一个非法
//!   profile name）。
//! - 离线 UUID 自己随便生成 → 同一个玩家每次被服务端当成新号，背包清空。
//!
//! 所以它们放在账户层，而不是散在各处让调用方自己拼。

/// 把实例名/输入洗成合法的 Minecraft 用户名。
///
/// 规则：只留 `[A-Za-z0-9_]`，截到 16 字符，短于 3 字符时退回 `Player`。
#[must_use]
pub fn clean_username(raw: &str) -> String {
    let mut cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    cleaned.truncate(16);
    if cleaned.len() < 3 {
        cleaned = "Player".to_owned();
    }
    cleaned
}

/// 离线 UUID：与 Mojang 离线模式一致，`md5("OfflinePlayer:<name>")` 格式化带横线。
///
/// 服务端就是靠这个值认人的，算法必须逐字一致。
#[must_use]
pub fn offline_uuid(username: &str) -> String {
    use md5::{Digest, Md5};
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(36);
    for (index, byte) in digest.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            hex.push('-');
        }
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// 去掉 UUID 里的横线（启动参数要的是无横线形态）。
#[must_use]
pub fn uuid_undashed(uuid: &str) -> String {
    uuid.chars().filter(|c| *c != '-').collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_username_strips_and_truncates() {
        assert_eq!(clean_username("1.20.1 原版"), "1_20_1___");
        assert_eq!(clean_username("a"), "Player");
        assert_eq!(
            clean_username("abcdefghijklmnopqrstuvwxyz"),
            "abcdefghijklmnop"
        );
    }

    #[test]
    fn offline_uuid_matches_mojang_algorithm() {
        // 已知值：md5("OfflinePlayer:Notch")
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-a141-a216-7e7d7539ba7f"
        );
        assert_eq!(offline_uuid("Steve").len(), 36);
        assert!(offline_uuid("Steve").contains('-'));
    }

    #[test]
    fn uuid_undashed_removes_dashes() {
        assert_eq!(
            uuid_undashed("b50ad385-829d-a141-a216-7e7d7539ba7f"),
            "b50ad385829da141a2167e7d7539ba7f"
        );
    }
}
