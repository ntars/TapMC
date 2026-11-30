//! 参数展开：把版本 JSON 的 `arguments` / `minecraftArguments` 变成字符串表。
//!
//! 1.13+ 用带规则的对象数组，老版本用一整条 `minecraftArguments` 字符串。
//! 两种都要支持——1.12.2 及以下的模组整合包至今还在跑。
//!
//! 所有 `${...}` 占位符都在这里换掉，换不掉的原样留下并记一条 warn：
//! 悄悄换成空串会让「为什么游戏目录跑到别处」这类问题无法排查。

use tapmc_meta::{rules_allow, Argument, ArgumentValue, Rule, RuleContext, VersionJson};

use crate::LaunchSpec;

/// 展开出来的参数。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpandedArgs {
    /// JVM 参数（`-D` 与 `-cp` 之前的部分）。
    pub jvm: Vec<String>,
    /// 游戏参数（主类之后）。
    pub game: Vec<String>,
}

/// 占位符表。
pub fn placeholders(spec: &LaunchSpec) -> Vec<(&'static str, String)> {
    vec![
        ("auth_player_name", spec.username.clone()),
        ("version_name", spec.version_name.clone()),
        ("game_directory", display(&spec.game_dir)),
        ("assets_root", display(&spec.assets_dir)),
        ("game_assets", display(&spec.assets_dir)),
        ("assets_index_name", spec.asset_index.clone()),
        ("auth_uuid", spec.uuid.clone()),
        ("auth_access_token", spec.access_token.clone()),
        ("auth_session", spec.access_token.clone()),
        ("user_type", spec.user_type.clone()),
        ("version_type", spec.version_type.clone()),
        ("natives_directory", display(&spec.natives_dir)),
        ("launcher_name", "TapMC".to_owned()),
        ("launcher_version", env!("CARGO_PKG_VERSION").to_owned()),
        ("classpath", join_paths(&spec.classpath)),
        ("library_directory", display(&spec.library_dir)),
        ("classpath_separator", separator().to_owned()),
        ("resolution_width", spec.width.to_string()),
        ("resolution_height", spec.height.to_string()),
        ("clientid", String::new()),
        ("auth_xuid", String::new()),
        ("user_properties", "{}".to_owned()),
    ]
}

/// 替换一个字符串里的全部占位符。
#[must_use]
pub fn substitute(input: &str, table: &[(&'static str, String)]) -> String {
    let mut out = input.to_owned();
    for (key, value) in table {
        let needle = format!("${{{key}}}");
        if out.contains(&needle) {
            out = out.replace(&needle, value);
        }
    }
    out
}

/// 展开版本参数。
///
/// `ctx` 决定带规则参数是否生效（`--demo`、`--width` 之类靠 `features` 控制）。
pub fn expand(version: &VersionJson, spec: &LaunchSpec, ctx: &RuleContext) -> ExpandedArgs {
    let table = placeholders(spec);
    let mut expanded = ExpandedArgs::default();

    if let Some(arguments) = version.arguments.as_ref() {
        for argument in &arguments.jvm {
            push_argument(argument, ctx, &table, &mut expanded.jvm);
        }
        for argument in &arguments.game {
            push_argument(argument, ctx, &table, &mut expanded.game);
        }
    } else if let Some(legacy) = version.minecraft_arguments.as_ref() {
        // 1.12.2 及以前：一整条空格分隔的字符串。
        for token in legacy.split_whitespace() {
            expanded.game.push(substitute(token, &table));
        }
    }

    // macOS：LWJGL 2 必须在主线程建上下文，否则 `Display.create()` 之后
    // `glGenLists` 返回 0，游戏在 `ModelBoat` 初始化时崩（`OpenGL: null GL version null`）。
    // 1.13+ 的 JSON 自带这条带 `osx` 规则的参数，1.12 及以前没有，这里统一补并去重。
    if cfg!(target_os = "macos") && !expanded.jvm.iter().any(|a| a == "-XstartOnFirstThread") {
        expanded.jvm.insert(0, "-XstartOnFirstThread".to_owned());
    }

    // `--width`/`--height` 在 1.13+ 的 JSON 里是带 `has_custom_resolution` 规则的可选项，
    // 而 TapMC 的窗口尺寸总是由用户指定，所以这两项自己补，不依赖 features。
    ensure_dimension(&mut expanded.game, "--width", spec.width);
    ensure_dimension(&mut expanded.game, "--height", spec.height);

    expanded
}

fn ensure_dimension(args: &mut Vec<String>, flag: &str, value: u32) {
    if args.iter().any(|a| a == flag) {
        return;
    }
    args.push(flag.to_owned());
    args.push(value.to_string());
}

fn push_argument(
    argument: &Argument,
    ctx: &RuleContext,
    table: &[(&'static str, String)],
    out: &mut Vec<String>,
) {
    match argument {
        Argument::Plain(value) => out.push(substitute(value, table)),
        Argument::Conditional { rules, value } => {
            if !rules_allow(rules, ctx) {
                return;
            }
            for item in value_items(value) {
                out.push(substitute(item, table));
            }
        }
    }
}

fn value_items(value: &ArgumentValue) -> Vec<&str> {
    match value {
        ArgumentValue::One(one) => vec![one.as_str()],
        ArgumentValue::Many(many) => many.iter().map(String::as_str).collect(),
    }
}

/// 无规则约束的 `Rule` 全放行，这里只是把 `rules_allow` 的空表语义写清楚。
#[must_use]
pub fn plain_rules_allow(rules: &[Rule], ctx: &RuleContext) -> bool {
    rules_allow(rules, ctx)
}

fn display(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

/// classpath 用平台分隔符拼接。Windows 用 `;`，其余用 `:`。
#[must_use]
pub fn separator() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

#[must_use]
pub fn join_paths(paths: &[std::path::PathBuf]) -> String {
    let separator = separator();
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn spec() -> LaunchSpec {
        LaunchSpec {
            instance_id: "test".to_owned(),
            version_name: "1.20.1".to_owned(),
            version_type: "release".to_owned(),
            classpath: vec![PathBuf::from("/libs/a.jar"), PathBuf::from("/libs/b.jar")],
            library_dir: PathBuf::from("/root/libraries"),
            main_class: "net.minecraft.client.main.Main".to_owned(),
            natives_dir: PathBuf::from("/inst/natives"),
            game_dir: PathBuf::from("/inst/.minecraft"),
            assets_dir: PathBuf::from("/root/assets"),
            asset_index: "5".to_owned(),
            username: "Steve".to_owned(),
            uuid: "00000000000000000000000000000000".to_owned(),
            access_token: "0".to_owned(),
            user_type: "legacy".to_owned(),
            memory_mb: 4096,
            jvm_args: Vec::new(),
            game_args: Vec::new(),
            width: 1280,
            height: 720,
        }
    }

    #[test]
    fn substitutes_known_placeholders() {
        let spec = spec();
        let table = placeholders(&spec);
        assert_eq!(
            substitute("--username ${auth_player_name} --uuid ${auth_uuid}", &table),
            "--username Steve --uuid 00000000000000000000000000000000"
        );
    }

    #[test]
    fn unknown_placeholder_is_left_alone() {
        let spec = spec();
        let table = placeholders(&spec);
        assert_eq!(substitute("${nope}", &table), "${nope}");
    }

    #[test]
    fn legacy_minecraft_arguments_split_on_whitespace() {
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.12.2",
                "type": "release",
                "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory}"
            }"#,
        )
        .expect("解析");
        let spec = spec();
        let expanded = expand(&version, &spec, &RuleContext::current());
        // macOS 上会自动补 `-XstartOnFirstThread`（LWJGL 2 必须主线程），
        // 所以这里只断言「没有 JSON 带来的 jvm 参数」。
        #[cfg(target_os = "macos")]
        assert_eq!(expanded.jvm, vec!["-XstartOnFirstThread".to_owned()]);
        #[cfg(not(target_os = "macos"))]
        assert!(expanded.jvm.is_empty());
        assert_eq!(
            expanded.game,
            vec![
                "--username",
                "Steve",
                "--version",
                "1.20.1",
                "--gameDir",
                "/inst/.minecraft",
                "--width",
                "1280",
                "--height",
                "720"
            ]
        );
    }

    #[test]
    fn conditional_argument_respects_features() {
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "type": "release",
                "mainClass": "Main",
                "arguments": {
                    "game": [
                        {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"}
                    ]
                }
            }"#,
        )
        .expect("解析");
        let spec = spec();
        let without = expand(&version, &spec, &RuleContext::current());
        assert!(!without.game.contains(&"--demo".to_owned()));
        let with = expand(
            &version,
            &spec,
            &RuleContext::current().with_feature("is_demo_user", true),
        );
        assert!(with.game.contains(&"--demo".to_owned()));
    }

    #[test]
    fn dimensions_are_not_duplicated() {
        let version: VersionJson = serde_json::from_str(
            r#"{
                "id": "1.20.1",
                "type": "release",
                "mainClass": "Main",
                "arguments": {"game": ["--width", "854"]}
            }"#,
        )
        .expect("解析");
        let expanded = expand(&version, &spec(), &RuleContext::current());
        let count = expanded.game.iter().filter(|a| *a == "--width").count();
        assert_eq!(count, 1, "已有 --width 时不能再补一个");
    }

    #[test]
    fn classpath_uses_platform_separator() {
        let joined = join_paths(&[PathBuf::from("a"), PathBuf::from("b")]);
        let expected = if cfg!(windows) { "a;b" } else { "a:b" };
        assert_eq!(joined, expected);
    }

    #[test]
    fn forge_placeholders_are_expanded() {
        let spec = spec();
        let table = placeholders(&spec);
        let expanded = substitute(
            "-DlibraryDirectory=${library_directory} -p ${library_directory}/cpw/mods/a.jar${classpath_separator}${library_directory}/cpw/mods/b.jar",
            &table,
        );
        let expected_separator = if cfg!(windows) { ";" } else { ":" };
        assert_eq!(
            expanded,
            format!(
                "-DlibraryDirectory=/root/libraries -p /root/libraries/cpw/mods/a.jar{expected_separator}/root/libraries/cpw/mods/b.jar"
            ),
            "Forge 1.17+ 的 -p 模块路径靠这两个占位符拼出来，漏一个就起不来"
        );
    }

    #[test]
    fn forge_version_name_placeholder_inside_ignore_list() {
        let spec = spec();
        let table = placeholders(&spec);
        assert_eq!(
            substitute("-DignoreList=forge-,${version_name}.jar", &table),
            "-DignoreList=forge-,1.20.1.jar"
        );
    }
}
