import 'package:material_ui/material_ui.dart';

import '../shell/section_scaffold.dart';

/// 开服台。M3 落地七区（指标/控制台/玩家/世界/插件/定时/配置），M0 只有空态。
class ServerPage extends StatelessWidget {
  const ServerPage({super.key});

  @override
  Widget build(BuildContext context) {
    return const SectionScaffold(
      title: '开服台',
      subtitle: 'Vanilla / Paper / Fabric 服务端',
      actions: <Widget>[
        // M3 才实现创建流程；现在明确置灰而不是假成功。
        FilledButton(onPressed: null, child: Text('新建服务端')),
      ],
      child: EmptyHint(
        icon: Icons.dns_outlined,
        message: '没有服务端。\nM3 接入创建向导与 RCON 控制台。',
      ),
    );
  }
}
