import 'package:material_ui/material_ui.dart';

/// 左侧导航的七个区。顺序**逐字**按手册 §6.1 表格：
/// 启动 / 开服 / 下载 / 模组 / 设置 / 账户 / AI。
///
/// 为什么顺序不能随手改：桌面端用户是靠位置记入口的，
/// 顺序一变，肌肉记忆就失效。手册里这张表是唯一定义处。
///
/// 注意与移动端的区别：手机底部栏按**实际使用频次**排
/// （启动 / 下载 / 模组 / AI / 更多），见 [kMobileBarPrimary]。
/// 两套顺序是有意不同的，不是抄漏了——手册 §6.1.1 明确写了理由。
enum NavSection {
  launch(label: '启动', icon: Icons.play_circle_outline),
  server(label: '开服', icon: Icons.dns_outlined),
  download(label: '下载', icon: Icons.cloud_download_outlined),
  mods(label: '模组', icon: Icons.extension_outlined),
  settings(label: '设置', icon: Icons.tune_outlined),
  account(label: '账户', icon: Icons.person_outline),
  ai(label: 'AI', icon: Icons.auto_awesome_outlined);

  const NavSection({required this.label, required this.icon});

  /// 展示名。与手册、README、CLI `--help` 必须完全一致。
  final String label;
  final IconData icon;
}

/// 手机底部栏的五个直选位（手册 §6.1.1）。
///
/// Material 的底部栏上限是 5 项，第七项要进「更多」。
/// 被收进去的是「开服」、「设置」与「AI」——手机上它们本来就是低频。
const List<NavSection> kMobileBarPrimary = <NavSection>[
  NavSection.launch,
  NavSection.download,
  NavSection.mods,
  NavSection.account,
];

/// 「更多」抽屉里的三项，**开服必须在设置之上**。
const List<NavSection> kMobileBarMore = <NavSection>[
  NavSection.server,
  NavSection.settings,
  NavSection.ai,
];
