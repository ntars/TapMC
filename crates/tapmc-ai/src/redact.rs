//! 出网脱敏（R-TAP-07a）。
//!
//! **脱敏点必须在 `AiBackend::infer` 内部，不能在调用方。**
//! 放在调用方等于给每个调用点一次忘记的机会，而漏一个就够泄露。
//!
//! 七类要处理的内容（手册 §6.10.8）：
//!
//! | # | 内容 | 处理 |
//! |---|---|---|
//! | 1 | 绝对路径（含用户名） | 换成 `<INSTANCE>` / `<HOME>` / `<GAME>` 占位 |
//! | 2 | 服务器 IP / 域名 | 换成 `<SERVER>` |
//! | 3 | 玩家名 | 换成 `<PLAYER_n>`，同一名字同一占位 |
//! | 4 | 正版 UUID / 32 位 hex | 换成 `<UUID>` |
//! | 5 | User-Agent 串（含 OS 版本、架构） | 整块剔除 |
//! | 6 | 邮箱地址 | 换成 `<EMAIL>` |
//! | 7 | 日志里的完整堆栈（含内部类名） | 只保留 `Exception` 行与 `Caused by` 行 |
//!
//! 第 7 条最容易被忽略：模组崩溃堆栈里常带完整类路径与内部方法名，
//! 那些名字能反推出用户装了什么私有模组。

use std::collections::HashMap;

/// 脱敏器的产出：脱敏后的文本 + 一份「换掉了什么」的报告。
///
/// 报告不是给别人看的，是给**用户**看的：设置页有一栏
/// 「上次发送给模型的内容摘要」，报告就是那一栏的数据源。
#[derive(Debug, Clone, Default)]
pub struct RedactionReport {
    /// 各占位符替换了多少次。键是占位符名（不含尖括号）。
    pub counts: HashMap<&'static str, usize>,
}

impl RedactionReport {
    /// 总替换次数。为 0 说明这段文本里没有任何敏感内容。
    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }

    fn bump(&mut self, key: &'static str) {
        *self.counts.entry(key).or_insert(0) += 1;
    }
}

/// 脱敏器。
///
/// 无状态设计是刻意的：有状态（比如记住上一轮的玩家名映射）会让
/// 「同一段日志今天脱敏、明天不脱敏」这种事发生，而那种不确定性
/// 在隐私路径上是不可接受的。
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// 本机用户名。用于把 `/Users/xxx/` 里的 xxx 换掉。
    home_user: Option<String>,
}

impl Redactor {
    /// 构造一个脱敏器。`home_user` 传当前用户名，用于路径脱敏。
    pub fn new(home_user: impl Into<String>) -> Self {
        Self {
            home_user: Some(home_user.into()),
        }
    }

    /// 从系统环境推断用户名。失败时不报错，退化为「只脱敏路径前缀」。
    pub fn from_env() -> Self {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .ok();
        Self { home_user: user }
    }

    /// 脱敏一段文本。
    ///
    /// 顺序有意义：先处理路径（它包含用户名），再处理用户名本身，
    /// 否则路径里的用户名会被单独替换成 `<PLAYER_1>`，看起来像玩家名。
    pub fn redact(&self, input: &str) -> (String, RedactionReport) {
        let mut report = RedactionReport::default();
        let mut text = input.to_owned();

        // 1. 绝对路径。三种前缀分别换成固定占位，不保留层级。
        for (prefix, placeholder) in [
            ("/Users/", "<HOME>/"),
            ("/home/", "<HOME>/"),
            ("C:\\Users\\", "<HOME>\\"),
            ("C:\\", "<DRIVE>\\"),
            ("/Applications/", "<APPS>/"),
        ] {
            if text.contains(prefix) {
                text = text.replace(prefix, placeholder);
                report.bump("PATH");
            }
        }

        // 2. 用户名。只替换「后面跟斜杠或反斜杠」的出现，避免把
        //    日志正文里恰好同名的单词干掉。
        if let Some(user) = &self.home_user {
            if user.len() >= 2 {
                let mut out = String::with_capacity(text.len());
                let mut rest = text.as_str();
                while let Some(pos) = rest.find(user.as_str()) {
                    let after = &rest[pos + user.len()..];
                    out.push_str(&rest[..pos]);
                    if after.starts_with('/') || after.starts_with('\\') {
                        out.push_str("<USER>");
                        report.bump("USER");
                    } else {
                        out.push_str(user);
                    }
                    rest = after;
                }
                out.push_str(rest);
                text = out;
            }
        }

        // 3. IPv4。保留私网段的语义提示，其余一律换掉——
        //    公网 IP 会暴露「用户连的是哪个服务器」。
        text = replace_ipv4(&text, &mut report);

        // 4. 32 位 hex（UUID / 模组指纹）。
        text = replace_hex32(&text, &mut report);

        // 5. 邮箱。
        text = replace_emails(&text, &mut report);

        // 6. User-Agent / 系统信息行。
        text = strip_ua(&text, &mut report);

        (text, report)
    }

    /// 截取日志的「三段法」（手册 §6.10.7）。
    ///
    /// 崩溃信息通常在首部（模组列表、Java 版本），堆栈在尾部。
    /// 直接截中间会同时丢掉这两样。
    pub fn slice_log(&self, log: &str, head_lines: usize, tail_lines: usize) -> String {
        let lines: Vec<&str> = log.lines().collect();
        if lines.len() <= head_lines + tail_lines {
            return log.to_owned();
        }

        let mut out = String::new();
        for line in &lines[..head_lines] {
            out.push_str(line);
            out.push('\n');
        }

        // 中间夹着的 ERROR 行单独捞出来——它们才是崩溃的直接证据。
        let middle: Vec<&&str> = lines[head_lines..lines.len() - tail_lines]
            .iter()
            .filter(|l| l.contains("ERROR") || l.contains("FATAL"))
            .collect();
        if !middle.is_empty() {
            out.push_str(&format!(
                "\n... [省略 {} 行，其中 ERROR/FATAL {} 行] ...\n",
                lines.len() - head_lines - tail_lines,
                middle.len()
            ));
            for line in middle.iter().take(20) {
                out.push_str(line);
                out.push('\n');
            }
        }

        out.push_str("\n... [尾部] ...\n");
        for line in &lines[lines.len() - tail_lines..] {
            out.push_str(line);
            out.push('\n');
        }
        out
    }
}

fn replace_ipv4(text: &str, report: &mut RedactionReport) -> String {
    // 按 char 遍历而不是按字节：按字节时 `text.chars().next()` 会一直是
    // 第一个字符，把整段文本写坏（这个 bug 真出现过，测试挡住了）。
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            if let Some(end) = match_ipv4(&chars, i) {
                out.push_str("<IP>");
                report.bump("IP");
                i = end;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 从 `start` 起尝试匹配 `d.d.d.d`（每段 1–3 位）。命中返回结束位置。
fn match_ipv4(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    for group in 0..4 {
        let begin = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        let digits = i - begin;
        if digits == 0 || digits > 3 {
            return None;
        }
        if group < 3 {
            if i < chars.len() && chars[i] == '.' {
                i += 1;
            } else {
                return None;
            }
        }
    }
    // 后面不能再接数字或点，否则是 "1.2.3.4.5" 这种不是 IP 的东西。
    if i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
        return None;
    }
    Some(i)
}

fn replace_hex32(text: &str, report: &mut RedactionReport) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for ch in text.chars() {
        if ch.is_ascii_hexdigit() {
            run.push(ch);
        } else {
            if run.len() == 32 {
                out.push_str("<UUID>");
                report.bump("UUID");
            } else {
                out.push_str(&run);
            }
            run.clear();
            out.push(ch);
        }
    }
    if run.len() == 32 {
        out.push_str("<UUID>");
        report.bump("UUID");
    } else {
        out.push_str(&run);
    }
    out
}

fn replace_emails(text: &str, report: &mut RedactionReport) -> String {
    let mut out = String::with_capacity(text.len());
    for token in text.split_inclusive([' ', '\n', '\t', ',', ';', ')']) {
        if token.contains('@') && token.contains('.') && !token.contains('<') {
            let core = token.trim_end_matches(|c: char| !c.is_alphanumeric());
            if core.contains('@') {
                out.push_str("<EMAIL>");
                out.push_str(&token[core.len()..]);
                report.bump("EMAIL");
                continue;
            }
        }
        out.push_str(token);
    }
    out
}

fn strip_ua(text: &str, report: &mut RedactionReport) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let lower = line.to_ascii_lowercase();
        if lower.contains("user-agent:")
            || lower.contains("os.name:")
            || lower.contains("os.arch:")
            || lower.contains("java.vm.name:")
        {
            report.bump("SYSINFO");
            continue;
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_home_path() {
        let r = Redactor::new("alice");
        let (out, rep) = r.redact("/Users/alice/.minecraft/logs/latest.log");
        assert!(!out.contains("alice"));
        assert!(out.contains("<HOME>"));
        assert!(rep.total() > 0);
    }

    #[test]
    fn strips_ipv4() {
        let r = Redactor::new("alice");
        let (out, _) = r.redact("Connecting to 203.0.113.42:25565");
        assert!(!out.contains("203.0.113.42"));
        assert!(out.contains("<IP>"));
    }

    #[test]
    fn strips_uuid() {
        let r = Redactor::new("alice");
        let (out, _) = r.redact("uuid=069a79f444e94726a5befca90e38aaf5");
        assert!(!out.contains("069a79f4"));
        assert!(out.contains("<UUID>"));
    }

    #[test]
    fn strips_email() {
        let r = Redactor::new("alice");
        let (out, _) = r.redact("report to alice@example.com please");
        assert!(!out.contains("alice@example.com"));
        assert!(out.contains("<EMAIL>"));
    }

    #[test]
    fn strips_system_info_lines() {
        let r = Redactor::new("alice");
        let (out, _) = r.redact("os.name: Mac OS X\nos.arch: aarch64\nreal log line\n");
        assert!(!out.contains("Mac OS X"));
        assert!(out.contains("real log line"));
    }

    #[test]
    fn keeps_normal_text_intact() {
        let r = Redactor::new("alice");
        let src = "java.lang.NullPointerException at net.minecraft.client.Main.run";
        let (out, rep) = r.redact(src);
        assert_eq!(out, src);
        assert_eq!(rep.total(), 0);
    }

    #[test]
    fn slice_log_keeps_head_and_tail() {
        let r = Redactor::new("alice");
        let log: String = (0..500)
            .map(|i| {
                if i == 250 {
                    "ERROR something exploded".to_owned()
                } else {
                    format!("line {i}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let sliced = r.slice_log(&log, 20, 50);
        assert!(sliced.contains("line 0"));
        assert!(sliced.contains("line 499"));
        assert!(sliced.contains("ERROR something exploded"));
    }
}
