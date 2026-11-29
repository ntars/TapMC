//! 校验和。
//!
//! Mojang 的元数据混用两种算法：库与资源用 SHA1，`piston-data` 下少数文件给 SHA256。
//! 校验失败一律当作“这个字节是错的”处理——重下，不猜测。

use std::fmt;

use sha1::Digest as _;

/// 摘要算法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HashAlgo {
    /// SHA-1（Mojang 元数据主流用法）。
    Sha1,
    /// SHA-256（新版元数据）。
    Sha256,
}

impl HashAlgo {
    /// 十六进制摘要的字符数。
    #[must_use]
    pub const fn hex_len(self) -> usize {
        match self {
            Self::Sha1 => 40,
            Self::Sha256 => 64,
        }
    }

    /// 稳定的短名（日志与 `instance.json` 用）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
        }
    }
}

impl fmt::Display for HashAlgo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 一个期望的摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hash {
    algo: HashAlgo,
    hex: String,
}

/// 摘要字符串格式错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HashError {
    /// 长度不对。
    #[error("{algo} 摘要应为 {expected} 个十六进制字符，实际 {actual}")]
    BadLength {
        /// 算法名。
        algo: &'static str,
        /// 期望长度。
        expected: usize,
        /// 实际长度。
        actual: usize,
    },
    /// 含非十六进制字符。
    #[error("{algo} 摘要含非十六进制字符")]
    NotHex {
        /// 算法名。
        algo: &'static str,
    },
}

impl Hash {
    /// 从十六进制串构造 SHA1 摘要。
    ///
    /// # Errors
    /// 长度或字符集不合法。
    pub fn sha1(hex: impl AsRef<str>) -> Result<Self, HashError> {
        Self::parse(HashAlgo::Sha1, hex.as_ref())
    }

    /// 从十六进制串构造 SHA256 摘要。
    ///
    /// # Errors
    /// 长度或字符集不合法。
    pub fn sha256(hex: impl AsRef<str>) -> Result<Self, HashError> {
        Self::parse(HashAlgo::Sha256, hex.as_ref())
    }

    /// 通用构造。
    ///
    /// # Errors
    /// 长度或字符集不合法。
    pub fn parse(algo: HashAlgo, hex: &str) -> Result<Self, HashError> {
        let trimmed = hex.trim();
        if trimmed.len() != algo.hex_len() {
            return Err(HashError::BadLength {
                algo: algo.as_str(),
                expected: algo.hex_len(),
                actual: trimmed.len(),
            });
        }
        if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(HashError::NotHex {
                algo: algo.as_str(),
            });
        }
        Ok(Self {
            algo,
            hex: trimmed.to_ascii_lowercase(),
        })
    }

    /// 算法。
    #[must_use]
    pub const fn algo(&self) -> HashAlgo {
        self.algo
    }

    /// 小写十六进制串。
    #[must_use]
    pub fn hex(&self) -> &str {
        &self.hex
    }

    /// 是否为空摘要（Mojang 少数 maven 条目的 sha1 是空串，视为“未提供”）。
    #[must_use]
    pub fn is_unset(&self) -> bool {
        self.hex.is_empty()
    }

    /// 校验一段内存。
    #[must_use]
    pub fn verify_slice(&self, bytes: &[u8]) -> bool {
        let mut hasher = Hasher::new(self.algo);
        hasher.update(bytes);
        hasher.finish() == self.hex
    }

    /// 校验磁盘文件。读不到文件返回 `Ok(false)`：读不到等于校验不过。
    ///
    /// # Errors
    /// 只有 I/O 错误（权限、文件被占用）才返回错误。
    pub async fn verify_file(&self, path: &std::path::Path) -> std::io::Result<bool> {
        use tokio::io::AsyncReadExt as _;
        let mut file = match tokio::fs::File::open(path).await {
            Ok(file) => file,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(err) => return Err(err),
        };
        let mut hasher = Hasher::new(self.algo);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buf).await?;
            if read == 0 {
                break;
            }
            hasher.update(&buf[..read]);
        }
        Ok(hasher.finish() == self.hex)
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algo, self.hex)
    }
}

/// 增量摘要器。
pub(crate) enum Hasher {
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
}

impl Hasher {
    pub(crate) fn new(algo: HashAlgo) -> Self {
        match algo {
            HashAlgo::Sha1 => Self::Sha1(sha1::Sha1::new()),
            HashAlgo::Sha256 => Self::Sha256(sha2::Sha256::new()),
        }
    }

    pub(crate) fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sha1(inner) => inner.update(bytes),
            Self::Sha256(inner) => inner.update(bytes),
        }
    }

    /// 收尾并返回小写十六进制摘要。消费 `self`，重复调用不会再产生第二个值。
    pub(crate) fn finish(self) -> String {
        match self {
            Self::Sha1(inner) => hex::encode(inner.finalize()),
            Self::Sha256(inner) => hex::encode(inner.finalize()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_of_empty_input_matches_known_digest() {
        let hash = Hash::sha1("da39a3ee5e6b4b0d3255bfef95601890afd80709").expect("合法");
        assert!(hash.verify_slice(b""));
        assert!(!hash.verify_slice(b"x"));
    }

    #[test]
    fn sha1_of_hello_world() {
        let hash = Hash::sha1("2aae6c35c94fcfb415dbe95f408b9ce91ee846ed").expect("合法");
        assert!(hash.verify_slice(b"hello world"));
    }

    #[test]
    fn sha256_of_empty_input() {
        let hash = Hash::sha256("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
            .expect("合法");
        assert!(hash.verify_slice(b""));
    }

    #[test]
    fn uppercase_hex_is_normalised() {
        let hash = Hash::sha1("2AAE6C35C94FCFB415DBE95F408B9CE91EE846ED").expect("合法");
        assert_eq!(hash.hex(), "2aae6c35c94fcfb415dbe95f408b9ce91ee846ed");
        assert!(hash.verify_slice(b"hello world"));
    }

    #[test]
    fn bad_length_and_non_hex_are_rejected() {
        assert!(matches!(
            Hash::sha1("abc"),
            Err(HashError::BadLength { actual: 3, .. })
        ));
        let not_hex = "z".repeat(40);
        assert!(matches!(Hash::sha1(not_hex), Err(HashError::NotHex { .. })));
    }
}
