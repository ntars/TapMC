//! 启动 / 停止 / 删除 / 改配置的 FFI 出口。
//!
//! 关键约束：**游戏进程必须活到用户关掉它**。Flutter 侧只是发起方，
//! 用户关掉窗口不该顺带把游戏杀掉（手册 §6.2「启动后可以关闭启动器」）。
//! 所以这里不把 `GameProcess` 交给 Dart，而是自己持有、自己等，Dart 只拿 pid 与日志流。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::frb_generated::StreamSink;
use anyhow::{Context, Result};
use tapmc_core::InstanceId;
use tapmc_launch::prepare::prepare_with_identity;
use tapmc_launch::{kill_tree_by_pid, GameProcess, LogLevel};
use tapmc_paths::Root;

/// 一行游戏日志。级别用字符串而不是枚举：frb 生成 enum 后 Dart 侧还要再映射一次，
/// 而 UI 本来就只是按级别选颜色。
pub struct GameLogLine {
    /// `INFO` / `WARN` / `ERROR` / `----`（无前缀的 JVM 原生输出）。
    pub level: String,
    /// 原始行。
    pub message: String,
}

/// 正在运行的实例 → pid。
///
/// 只存 pid 不存 `GameProcess`：后者的 `wait()` 会消费等待权，而停止操作
/// 只需要一个信号目标。进程退出时由 `launch_instance` 自己清理这一格。
fn running() -> &'static Mutex<HashMap<String, u32>> {
    static RUNNING: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    RUNNING.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_running() -> std::sync::MutexGuard<'static, HashMap<String, u32>> {
    // 毒化也没关系：这张表只是缓存，重新拿一份空表比 panic 更合适。
    running().lock().unwrap_or_else(|e| e.into_inner())
}

/// 当前有游戏在跑的实例 id。
pub fn running_instances() -> Vec<String> {
    let mut ids: Vec<String> = lock_running().keys().cloned().collect();
    ids.sort();
    ids
}

/// 基础根：平台默认目录（或 `TAPMC_ROOT`），**不受设置里的根目录覆盖影响**。
///
/// 设置文件自己住在这一层（`<base>/settings.json`）：如果它跟着覆盖后的根走，
/// 用户把根目录指到外置盘之后，那块盘一拔就再也读不到「原根目录是哪个」了。
pub(crate) fn base_root() -> Result<Root> {
    let root = Root::discover().context("定位 TapMC 根目录失败")?;
    root.ensure().context("创建标准目录失败")?;
    Ok(root)
}

/// 实际使用的根：设置里的 `root_override` 优先。
pub(crate) fn open_root() -> Result<Root> {
    let base = base_root()?;
    let settings = tapmc_settings::load(&base);
    let root = settings.effective_root(&base);
    root.ensure().context("创建标准目录失败")?;
    Ok(root)
}

pub(crate) fn load(root: &Root, id: &str) -> Result<tapmc_core::Instance> {
    let id = InstanceId::new(id).map_err(|err| anyhow::anyhow!(err.to_string()))?;
    let path = root.instance_json(&id);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("读 {} 失败", path.display()))?;
    tapmc_core::Instance::from_json(&text)
        .map_err(|err| anyhow::anyhow!("{} 解析失败：{err}", path.display()))
}

/// 启动一个实例，日志逐行推给 `sink`，游戏退出后返回退出码。
///
/// 这个 future 会一直挂着直到游戏结束——这是**故意的**：Dart 侧 `await` 它
/// 就能在游戏退出后立刻刷新「上次游玩时间」，中途关掉启动器也不会中断游戏
/// （进程已 detach 到自己的进程组）。
pub async fn launch_instance(
    instance_id: String,
    offline: bool,
    sink: StreamSink<GameLogLine>,
) -> Result<i32> {
    let id = instance_id.clone();
    let root = open_root()?;
    let instance = load(&root, &id)?;

    // 身份要先算：拿到期 token 的刷新是异步的，而准备阶段是同步重活。
    // 顺序反了就只能把 async 塞进 spawn_blocking（那里没有运行时）。
    let identity = crate::api::auth::resolve_identity(&instance, offline).await;
    tracing::info!(
        instance = %id,
        user = %identity.username,
        user_type = %identity.user_type,
        online = identity.access_token != "0",
        "launching instance"
    );

    // 准备阶段是同步的重活（扫 java、读 JSON、解压 natives），
    // 直接放在 async 上下文里会堵住 frb 的 worker 线程。
    let prepared = tokio::task::spawn_blocking(move || {
        prepare_with_identity(&root, &instance, &identity, 0, 0)
    })
    .await
    .context("准备启动任务失败")??;

    let mut process = GameProcess::spawn(&prepared.java.bin(), &prepared.argv[1..], move |line| {
        let level = match line.level {
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN",
            LogLevel::Unknown => "----",
            _ => "INFO",
        };
        let _ = sink.add(GameLogLine {
            level: level.to_owned(),
            message: line.message,
        });
    })
    .map_err(|err| anyhow::anyhow!(err.to_string()))?;

    let pid = process.pid();
    lock_running().insert(id.clone(), pid);

    let status = process.wait().await;
    lock_running().remove(&id);
    let status = status.map_err(|err| anyhow::anyhow!("等待游戏进程失败：{err}"))?;
    Ok(status.code().unwrap_or(-1))
}

/// 停掉一个正在跑的实例（杀整棵进程树）。没有在跑就返回 `false`。
pub fn stop_instance(instance_id: String) -> Result<bool> {
    let pid = lock_running().get(&instance_id).copied();
    let Some(pid) = pid else {
        return Ok(false);
    };
    kill_tree_by_pid(pid);
    Ok(true)
}

/// 删除实例目录。正在运行的实例拒绝删除——文件锁在 Windows 上会失败，
/// 在 Unix 上会删到一半，两种都比直接拒绝更难解释。
pub fn delete_instance(instance_id: String) -> Result<()> {
    if lock_running().contains_key(&instance_id) {
        anyhow::bail!("这个实例正在运行，先停止再删除");
    }
    let root = open_root()?;
    let id = InstanceId::new(&instance_id).map_err(|err| anyhow::anyhow!(err.to_string()))?;
    let dir = root.instance_dir(&id);
    if !dir.is_dir() {
        anyhow::bail!("实例 {} 不存在", instance_id);
    }
    std::fs::remove_dir_all(&dir).with_context(|| format!("删 {} 失败", dir.display()))?;
    Ok(())
}

/// 改实例的展示名。
pub fn rename_instance(instance_id: String, name: String) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        anyhow::bail!("名称不能为空");
    }
    let root = open_root()?;
    let mut instance = load(&root, &instance_id)?;
    instance.name = name.to_owned();
    write_instance(&root, &instance)
}

/// 设内存；`mb == None` 表示回到自动。
pub fn set_instance_memory(instance_id: String, mb: Option<u32>) -> Result<()> {
    if let Some(mb) = mb {
        if !(512..=65536).contains(&mb) {
            anyhow::bail!("内存要给 512–65536 MB 之间的数，收到 {mb}");
        }
    }
    let root = open_root()?;
    let mut instance = load(&root, &instance_id)?;
    instance.memory_mb = match mb {
        Some(mb) => tapmc_core::MemorySpec::Fixed(mb),
        None => tapmc_core::MemorySpec::Auto,
    };
    write_instance(&root, &instance)
}

/// 把 `instance.json` 写回去（先写临时文件再改名，断电不会留下半个 JSON）。
fn write_instance(root: &Root, instance: &tapmc_core::Instance) -> Result<()> {
    let path = root.instance_json(&instance.id);
    let text = instance
        .to_json_pretty()
        .map_err(|err| anyhow::anyhow!("序列化实例失败：{err}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("写 {} 失败", tmp.display()))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("改名 {} 失败", path.display()))?;
    Ok(())
}

/// 保存触控布局（T-M4-08）。
///
/// 布局文件存储在 `<root>/instances/<id>/touch-layouts/` 下，
/// 每个布局一个 JSON 文件。
pub fn save_touch_layout(instance_id: String, name: String, layout_json: String) -> Result<()> {
    let root = open_root()?;
    // 验证实例存在。
    load(&root, &instance_id)?;

    let layouts_dir = root
        .instance_dir(&InstanceId::new(&instance_id).map_err(|e| anyhow::anyhow!(e.to_string()))?)
        .join("touch-layouts");
    std::fs::create_dir_all(&layouts_dir)
        .with_context(|| "创建 touch-layouts 目录失败".to_string())?;

    let filename = format!("{name}.json");
    let filepath = layouts_dir.join(&filename);

    // 验证 JSON 格式。
    serde_json::from_str::<serde_json::Value>(&layout_json)
        .with_context(|| "布局 JSON 格式无效")?;

    std::fs::write(&filepath, layout_json)
        .with_context(|| format!("写入布局文件失败: {filename}"))?;
    Ok(())
}

/// 加载触控布局（T-M4-08）。
///
/// 返回最近保存的布局 JSON 字符串，没有则返回 `None`。
pub fn load_touch_layout(instance_id: String) -> Result<Option<String>> {
    let root = open_root()?;
    // 验证实例存在。
    load(&root, &instance_id)?;

    let layouts_dir = root
        .instance_dir(&InstanceId::new(&instance_id).map_err(|e| anyhow::anyhow!(e.to_string()))?)
        .join("touch-layouts");

    if !layouts_dir.is_dir() {
        return Ok(None);
    }

    let mut files: Vec<std::fs::DirEntry> = std::fs::read_dir(&layouts_dir)
        .with_context(|| "读取 touch-layouts 目录失败")?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
        .collect();

    // 按文件名排序，取最后一个（最新保存）。
    files.sort_by_key(|e| e.file_name());

    if files.is_empty() {
        return Ok(None);
    }

    let latest = files.last().unwrap();
    let content =
        std::fs::read_to_string(latest.path()).with_context(|| "读取布局文件失败".to_string())?;

    Ok(Some(content))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tapmc_core::{Instance, InstanceId as Id};
    use time::OffsetDateTime;

    fn with_temp_root() -> (tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
        let guard = crate::api::env_lock();
        let dir = tempfile::tempdir().expect("临时目录");
        std::env::set_var("TAPMC_ROOT", dir.path());
        (dir, guard)
    }

    fn write_one(root: &std::path::Path, id: &str) {
        let inst = Instance::new_vanilla(
            Id::new(id).expect("id"),
            "1.20.1",
            OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("time"),
        );
        let dir = root.join("instances").join(id);
        std::fs::create_dir_all(&dir).expect("目录");
        std::fs::write(
            dir.join("instance.json"),
            inst.to_json_pretty().expect("json"),
        )
        .expect("写");
    }

    #[test]
    fn rename_and_memory_round_trip_through_disk() {
        let (root, _guard) = with_temp_root();
        write_one(root.path(), "alpha");

        rename_instance("alpha".to_owned(), "我的整合包".to_owned()).expect("改名");
        set_instance_memory("alpha".to_owned(), Some(8192)).expect("设内存");

        let r = Root::new(root.path());
        let inst = load(&r, "alpha").expect("读回");
        assert_eq!(inst.name, "我的整合包");
        assert_eq!(inst.memory_mb, tapmc_core::MemorySpec::Fixed(8192));

        set_instance_memory("alpha".to_owned(), None).expect("回自动");
        let inst = load(&r, "alpha").expect("读回");
        assert_eq!(inst.memory_mb, tapmc_core::MemorySpec::Auto);
    }

    #[test]
    fn memory_out_of_range_is_rejected_before_writing() {
        let (root, _guard) = with_temp_root();
        write_one(root.path(), "alpha");
        let err = set_instance_memory("alpha".to_owned(), Some(64)).expect_err("64MB 应被拒");
        assert!(err.to_string().contains("512"), "{err}");
    }

    #[test]
    fn delete_removes_the_directory_and_refuses_missing() {
        let (root, _guard) = with_temp_root();
        write_one(root.path(), "alpha");
        delete_instance("alpha".to_owned()).expect("删除");
        assert!(!root.path().join("instances/alpha").exists());
        let err = delete_instance("alpha".to_owned()).expect_err("再删应报不存在");
        assert!(err.to_string().contains("不存在"), "{err}");
    }

    #[test]
    fn stop_unknown_instance_reports_false_instead_of_error() {
        let (_root, _guard) = with_temp_root();
        assert!(!stop_instance("nobody".to_owned()).expect("查询"));
    }

    #[test]
    fn touch_layout_round_trip() {
        let (root, _guard) = with_temp_root();
        write_one(root.path(), "alpha");

        let layout_json = serde_json::json!({
            "hotbarSlot": 3,
            "joystickAngle": 1.57,
            "joystickMagnitude": 0.8
        });

        save_touch_layout(
            "alpha".to_owned(),
            "test_layout".to_owned(),
            layout_json.to_string(),
        )
        .expect("保存布局");

        let loaded = load_touch_layout("alpha".to_owned()).expect("读取布局");
        assert!(loaded.is_some());

        let loaded_obj: serde_json::Value =
            serde_json::from_str(loaded.unwrap().as_str()).expect("解析");
        assert_eq!(loaded_obj["hotbarSlot"].as_i64(), Some(3));
    }

    #[test]
    fn save_layout_refuses_missing_instance() {
        let (root, _guard) = with_temp_root();
        // 先写一个实例 "alpha"，再尝试为不存在的 "missing" 保存布局。
        write_one(root.path(), "alpha");

        let err = save_touch_layout("missing".to_owned(), "layout".to_owned(), "{}".to_owned())
            .expect_err("应拒绝");
        // 错误信息包含实例路径即可。
        assert!(err.to_string().contains("missing"), "{err}");
    }

    #[test]
    fn load_layout_returns_none_for_existing_instance_without_layouts() {
        let (root, _guard) = with_temp_root();

        // 有实例但没有布局目录 → 应返回 None。
        write_one(root.path(), "alpha");

        let result = load_touch_layout("alpha".to_owned()).expect("查询");
        assert!(result.is_none());

        // 保存一个布局后，应能读取。
        save_touch_layout(
            "alpha".to_owned(),
            "test".to_owned(),
            r#"{"hotbarSlot":3}"#.to_string(),
        )
        .expect("保存布局");

        let result = load_touch_layout("alpha".to_owned()).expect("查询");
        assert!(result.is_some());
        let json: serde_json::Value = serde_json::from_str(result.unwrap().as_str()).expect("解析");
        assert_eq!(json["hotbarSlot"].as_i64(), Some(3));
    }
}
