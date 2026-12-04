//! 工具注册表（R-TAP-07b）。
//!
//! **AI 不直接摸文件系统，也不直接 spawn 进程。** 它只能调用这里登记过的工具。
//! 这是把「AI 权限」从散落各处的 `if` 收敛成一张可审计的表。
//!
//! 四条不可绕过的硬约束（手册 §6.10.6）：
//!
//! 1. **参数校验在模型之外**。模型给的 JSON 先过 schema，不合法直接拒。
//!    把 `path: "../../etc/passwd"` 宽容地解释成合法路径，是这类系统最典型的失守方式。
//! 2. **路径必须规范化后比对前缀**。`..`、符号链接、Windows 短名三种都要处理。
//! 3. **`Forbidden` 级工具不进模型的可见列表**。不是「调了再拒」，
//!    是它根本看不到——看不见的东西无法被提示注入利用。
//! 4. **`Confirm` 的确认框由 UI 渲染**。AI 层不能自己画「已确认」，
//!    否则模型可以在文本里伪造一个确认框骗用户点。

use crate::gate::Permission;

/// 工具的危险级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Danger {
    /// 只读，无副作用。可以直接执行。
    Safe,
    /// 有副作用，必须用户点一次确认。确认框由 UI 渲染。
    Confirm,
    /// 默认不可用。**不进模型可见列表**。
    Forbidden,
}

/// 工具参数。用固定形状而不是 `serde_json::Value`，
/// 是为了让「参数校验在模型之外」这件事在类型系统里成立。
#[derive(Debug, Clone)]
pub struct ToolArgs {
    /// 参数键值。值只有字符串——AI 需要传结构化数据时用 JSON 字符串，
    /// 由工具自己解析（这样 schema 校验只有一层，不会出现两层校验不一致）。
    values: Vec<(String, String)>,
}

impl ToolArgs {
    /// 空参数。
    pub fn empty() -> Self {
        Self { values: Vec::new() }
    }

    /// 从模型给的 JSON 对象构造。**不做类型宽容**：非字符串值一律拒绝。
    ///
    /// 为什么这么严：把 `{"path": 123}` 宽容成 `"123"` 看起来友好，
    /// 实际上是在帮模型犯错的人擦屁股。
    pub fn from_json(value: &serde_json::Value) -> Result<Self, ToolError> {
        let obj = value.as_object().ok_or(ToolError::ArgsNotObject)?;
        let mut values = Vec::with_capacity(obj.len());
        for (k, v) in obj {
            let s = v
                .as_str()
                .ok_or_else(|| ToolError::ArgNotString { key: k.clone() })?;
            values.push((k.clone(), s.to_owned()));
        }
        Ok(Self { values })
    }

    /// 取一个参数。
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// 取必填参数。
    pub fn require(&self, key: &str) -> Result<&str, ToolError> {
        self.get(key).ok_or_else(|| ToolError::MissingArg {
            key: key.to_owned(),
        })
    }

    /// 全部键名。用于校验「有没有多传参数」。
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(|(k, _)| k.as_str())
    }
}

/// 工具执行结果。
#[derive(Debug, Clone)]
pub struct ToolOutput {
    /// 给模型看的内容。**会被包进 `<tool_output>` 标签并标注来源**——
    /// 这是挡提示注入的第一道。
    pub content: String,
}

/// 工具错误。
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// 参数不是对象。
    #[error("工具参数必须是 JSON 对象")]
    ArgsNotObject,

    /// 参数值不是字符串。
    #[error("参数 {key} 必须是字符串")]
    ArgNotString {
        /// 参数名。
        key: String,
    },

    /// 缺必填参数。
    #[error("缺少必填参数 {key}")]
    MissingArg {
        /// 参数名。
        key: String,
    },

    /// 多传了未声明的参数。
    ///
    /// 必须拒绝而不是忽略：模型传了 `force: "true"` 以为能跳过确认，
    /// 静默忽略会让用户以为那个参数生效了。
    #[error("工具 {tool} 没有参数 {key}")]
    UnknownArg {
        /// 工具名。
        tool: &'static str,
        /// 多传的参数名。
        key: String,
    },

    /// 路径越界。这是最重要的一类拒绝。
    #[error("路径 {path} 不在实例目录内")]
    PathEscape {
        /// 被拒绝的路径。
        path: String,
    },

    /// 权限不足。
    #[error("工具 {tool} 需要权限 {perm:?}，当前未授权")]
    PermissionDenied {
        /// 工具名。
        tool: &'static str,
        /// 缺少的权限位。
        perm: Permission,
    },

    /// 工具不存在，或存在但不可见。
    ///
    /// **两种情况返回同一个错误**：区分开会泄露「有哪些 Forbidden 工具」。
    #[error("没有这个工具")]
    UnknownTool,

    /// 文件操作失败。
    #[error("IO 错误：{path}")]
    Io {
        /// 出问题的路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
}

/// 一个工具的定义。
#[derive(Debug, Clone)]
pub struct Tool {
    /// 唯一名。LLM 看到的就是它。
    pub name: &'static str,
    /// 需要的权限位。
    pub perm: Permission,
    /// 危险级。
    pub danger: Danger,
    /// 必填参数名。空 = 无参数。
    pub required: &'static [&'static str],
    /// 可选参数名。多传的参数一律拒绝（防止模型传了以为生效了）。
    pub optional: &'static [&'static str],
    /// 说明。会原样进系统提示，所以要写「这个工具会做什么」，不写「智能处理」。
    pub description: &'static str,
}

/// 工具注册表。
#[derive(Debug, Clone)]
pub struct ToolRegistry {
    tools: Vec<Tool>,
}

impl ToolRegistry {
    /// 建一个空表。
    pub fn new() -> Self {
        Self { tools: Vec::new() }
    }

    /// 登记一个工具。
    pub fn register(&mut self, tool: Tool) {
        // 同名覆盖而不是报错：热重载时会重复登记，
        // 报错会让开发期每次改工具都要重启。
        self.tools.retain(|t| t.name != tool.name);
        self.tools.push(tool);
    }

    /// **模型能看到的工具列表**。`Forbidden` 级不出现。
    pub fn visible_tools(&self) -> Vec<&'static str> {
        self.tools
            .iter()
            .filter(|t| t.danger != Danger::Forbidden)
            .map(|t| t.name)
            .collect()
    }

    /// 查一个工具并校验参数。
    ///
    /// 找不到 / 不可见 → `UnknownTool`（同一个错误，不泄露存在性）。
    /// 参数不合法 → 具体错误，让模型自己重试。
    pub fn resolve(&self, name: &str, args: &ToolArgs) -> Result<&Tool, ToolError> {
        let tool = self
            .tools
            .iter()
            .find(|t| t.name == name)
            .filter(|t| t.danger != Danger::Forbidden)
            .ok_or(ToolError::UnknownTool)?;

        for key in tool.required {
            args.require(key)?;
        }

        // 多传的参数要拒绝：模型传了 `force: "true"` 以为能跳过确认，
        // 如果我们静默忽略，用户会以为那个参数生效了。
        for key in args.keys() {
            if !tool.required.contains(&key) && !tool.optional.contains(&key) {
                return Err(ToolError::UnknownArg {
                    key: key.to_owned(),
                    tool: tool.name,
                });
            }
        }

        Ok(tool)
    }

    /// 全部工具的只读快照，供 CLI `ai perms` 展示。
    ///
    /// **包含 Forbidden 级**：`perms` 是给用户看的权限清单，
    /// 用户有权知道自己机器上有哪些工具是「存在但默认不可见」的。
    /// 这与「模型可见列表」是两件事，别混。
    pub fn describe(&self) -> Vec<ToolSummary> {
        self.tools
            .iter()
            .map(|t| ToolSummary {
                name: t.name,
                perm_name: perm_name(t.perm),
                danger: t.danger,
            })
            .collect()
    }

    /// 工具总数（含 Forbidden）。
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// 是否空表。
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

/// 工具的一行摘要，给 CLI 与设置页展示用。
#[derive(Debug, Clone)]
pub struct ToolSummary {
    /// 工具名。
    pub name: &'static str,
    /// 权限位的可读名。用字符串而不是 `Permission` 的 Debug，
    /// 因为要稳定（Debug 输出随编译器版本变）。
    pub perm_name: &'static str,
    /// 危险级。
    pub danger: Danger,
}

/// 权限位的稳定可读名。
pub fn perm_name(p: Permission) -> &'static str {
    match p {
        Permission::ReadLogs => "ReadLogs",
        Permission::WriteInstance => "WriteInstance",
        Permission::RunBuild => "RunBuild",
        Permission::DownloadMods => "DownloadMods",
        Permission::ModifySettings => "ModifySettings",
        Permission::LaunchGame => "LaunchGame",
        Permission::StartServer => "StartServer",
        Permission::ExecuteCommand => "ExecuteCommand",
        Permission::PlayBot => "PlayBot",
        Permission::NetFetch => "NetFetch",
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// 手册 §6.10.6 那张表的代码形态。**这张表就是权限边界本身。**
pub fn default_registry() -> ToolRegistry {
    let mut r = ToolRegistry::new();

    macro_rules! tool {
        ($name:literal, $perm:expr, $danger:expr, [$($req:literal),*], [$($opt:literal),*], $desc:literal) => {
            r.register(Tool {
                name: $name,
                perm: $perm,
                danger: $danger,
                required: &[$($req),*],
                optional: &[$($opt),*],
                description: $desc,
            });
        };
    }

    tool!(
        "read_log",
        Permission::ReadLogs,
        Danger::Safe,
        ["lines"],
        [],
        "读实例的 logs/latest.log 尾部 N 行"
    );
    tool!(
        "read_instance",
        Permission::ReadLogs,
        Danger::Safe,
        [],
        [],
        "读实例配置（已脱敏）"
    );
    tool!(
        "list_mods",
        Permission::ReadLogs,
        Danger::Safe,
        [],
        [],
        "列出已装模组"
    );
    tool!(
        "search_mod",
        Permission::NetFetch,
        Danger::Safe,
        ["query"],
        [],
        "查 Modrinth 元数据，不下载"
    );
    tool!(
        "install_mod",
        Permission::DownloadMods,
        Danger::Confirm,
        ["project_id"],
        ["version"],
        "装模组。必须弹确认并显示来源、目标、大小"
    );
    tool!(
        "write_file",
        Permission::WriteInstance,
        Danger::Confirm,
        ["path", "content"],
        [],
        "写实例内文件。必须弹 diff 预览"
    );
    tool!(
        "edit_properties",
        Permission::ModifySettings,
        Danger::Confirm,
        ["path", "key", "value"],
        [],
        "改属性文件。逐项显示旧值→新值"
    );
    tool!(
        "launch_game",
        Permission::LaunchGame,
        Danger::Confirm,
        [],
        ["instance_id"],
        "启动实例"
    );
    tool!(
        "stop_game",
        Permission::LaunchGame,
        Danger::Confirm,
        [],
        ["instance_id"],
        "停进程。先发 stop 再超时 kill"
    );
    tool!(
        "start_server",
        Permission::StartServer,
        Danger::Confirm,
        [],
        ["instance_id"],
        "起服务端"
    );
    tool!(
        "run_command",
        Permission::ExecuteCommand,
        Danger::Forbidden,
        ["command"],
        [],
        "执行任意命令。默认不可见"
    );
    tool!(
        "game_action",
        Permission::PlayBot,
        Danger::Confirm,
        ["action"],
        [],
        "陪玩动作，受行为白名单二次过滤"
    );

    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_tool_is_invisible() {
        let r = default_registry();
        let visible = r.visible_tools();
        assert!(
            !visible.contains(&"run_command"),
            "run_command 不许出现在模型可见列表里"
        );
        // 但它确实登记了——只是不可见。
        assert_eq!(r.len(), 12);
    }

    #[test]
    fn forbidden_tool_cannot_be_resolved() {
        let r = default_registry();
        let args = ToolArgs::from_json(&serde_json::json!({"command": "rm -rf /"})).unwrap();
        // 和「不存在的工具」返回同一个错误，不泄露存在性。
        assert!(matches!(
            r.resolve("run_command", &args),
            Err(ToolError::UnknownTool)
        ));
        assert!(matches!(
            r.resolve("no_such_tool", &args),
            Err(ToolError::UnknownTool)
        ));
    }

    #[test]
    fn missing_required_arg_is_rejected() {
        let r = default_registry();
        let args = ToolArgs::empty();
        assert!(matches!(
            r.resolve("read_log", &args),
            Err(ToolError::MissingArg { .. })
        ));
    }

    #[test]
    fn extra_arg_is_rejected() {
        let r = default_registry();
        let args =
            ToolArgs::from_json(&serde_json::json!({"lines": "100", "force": "true"})).unwrap();
        assert!(matches!(
            r.resolve("read_log", &args),
            Err(ToolError::UnknownArg { .. })
        ));
    }

    #[test]
    fn non_string_arg_is_rejected() {
        let err = ToolArgs::from_json(&serde_json::json!({"lines": 100}));
        assert!(matches!(err, Err(ToolError::ArgNotString { .. })));
    }

    #[test]
    fn valid_call_resolves() {
        let r = default_registry();
        let args = ToolArgs::from_json(&serde_json::json!({"lines": "200"})).unwrap();
        let tool = r.resolve("read_log", &args).unwrap();
        assert_eq!(tool.danger, Danger::Safe);
    }
}
