import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/instance.dart';
import '../../rust/api/mods.dart';
import '../../state/game_provider.dart';
import '../../state/mods_provider.dart';
import '../../theme/tokens.dart';
import '../shell/app_shell.dart';
import '../shell/section_scaffold.dart';

/// 模组页：已装列表 + 启停 + 更新检测 + 冲突提示。
///
/// 判定原则来自手册 T-M3-04：冲突时给的是「怎么开」的建议，不是一键禁用——
/// 全部禁用之后玩家面对的是一个空整合包，问题反而更难定位。
class ModsPage extends ConsumerStatefulWidget {
  const ModsPage({super.key});

  @override
  ConsumerState<ModsPage> createState() => _ModsPageState();
}

class _ModsPageState extends ConsumerState<ModsPage> {
  /// 更新检测是联网操作，只在用户点按钮时跑，不用 provider 自动触发。
  bool _checking = false;
  List<UpdateRow>? _updates;
  String? _updateError;

  @override
  Widget build(BuildContext context) {
    final AsyncValue<List<InstanceSummary>> instances = ref.watch(
      instancesProvider,
    );
    // 本页没手选过就跟着「第一个实例」走——空列表时保持 null。
    final String? picked = ref.watch(modsInstanceProvider);
    final String? instanceId =
        picked ??
        (instances.value?.isEmpty ?? true ? null : instances.value!.first.id);
    final AsyncValue<ModListing>? listing = instanceId == null
        ? null
        : ref.watch(modsListingProvider(instanceId));

    return SectionScaffold(
      title: '模组',
      subtitle: _subtitle(instanceId, listing),
      actions: <Widget>[
        IconButton(
          tooltip: '刷新',
          onPressed: instanceId == null ? null : () => _refresh(instanceId),
          icon: const Icon(Icons.refresh),
        ),
        const SizedBox(width: TapSpace.sm),
        OutlinedButton.icon(
          onPressed: instanceId == null || _checking
              ? null
              : () => _checkUpdates(instanceId),
          icon: _checking
              ? const SizedBox(
                  width: 14,
                  height: 14,
                  child: CircularProgressIndicator(strokeWidth: 2),
                )
              : const Icon(Icons.system_update_alt, size: 18),
          label: Text(_checking ? '检查中…' : '检查更新'),
        ),
        const SizedBox(width: TapSpace.md),
        const ShellStatusBar(),
      ],
      child: switch (instances) {
        AsyncValue<List<InstanceSummary>>(:final value?) => _body(
          instances: value,
          instanceId: instanceId,
          listing: listing,
        ),
        AsyncValue<List<InstanceSummary>>(error: final Object error) =>
          EmptyHint(icon: Icons.error_outline, message: '读不到实例列表：\n$error'),
        _ => const Center(child: CircularProgressIndicator()),
      },
    );
  }

  String _subtitle(String? instanceId, AsyncValue<ModListing>? listing) {
    if (instanceId == null) {
      return '选一个实例，看它装了哪些模组';
    }
    return switch (listing) {
      AsyncValue<ModListing>(:final value?) =>
        '${value.enabledCount} 个启用 · ${value.entries.length} 个文件'
            '${value.failed.isEmpty ? '' : ' · ${value.failed.length} 个坏 jar'}',
      AsyncValue<ModListing>(error: final Object error) => '读模组目录失败：$error',
      _ => '正在读模组目录…',
    };
  }

  Widget _body({
    required List<InstanceSummary> instances,
    required String? instanceId,
    required AsyncValue<ModListing>? listing,
  }) {
    if (instances.isEmpty) {
      return const EmptyHint(
        icon: Icons.extension_outlined,
        message: '还没有实例。\n先去「启动」页建一个，回来这里就能装模组了。',
      );
    }
    final InstanceSummary current = instances.firstWhere(
      (item) => item.id == instanceId,
      orElse: () => instances.first,
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        _TargetPicker(
          instances: instances,
          current: current,
          onChanged: (String? id) {
            if (id == null) {
              return;
            }
            // 换实例后上一轮的更新结果不再有效，一起清掉。
            setState(() {
              _updates = null;
              _updateError = null;
            });
            ref.read(modsInstanceProvider.notifier).pick(id);
          },
        ),
        const SizedBox(height: TapSpace.md),
        if (_updateError case final String error) ...<Widget>[
          _Hint(
            icon: Icons.error_outline,
            color: TapColors.danger,
            text: '检查更新失败：$error',
          ),
          const SizedBox(height: TapSpace.sm),
        ],
        if (_updates case final List<UpdateRow> updates)
          if (updates.isEmpty)
            const _Hint(
              icon: Icons.check_circle_outline,
              color: TapColors.success,
              text: '都是最新的。',
            )
          else
            _UpdateList(updates: updates),
        if (_updates case final List<UpdateRow> updates)
          if (updates.isNotEmpty) const SizedBox(height: TapSpace.sm),
        Expanded(child: _list(current, listing)),
      ],
    );
  }

  Widget _list(InstanceSummary current, AsyncValue<ModListing>? listing) {
    if (listing == null) {
      return const EmptyHint(icon: Icons.extension_outlined, message: '选一个实例。');
    }
    return listing.when(
      data: (ModListing value) {
        if (value.entries.isEmpty && value.failed.isEmpty) {
          return EmptyHint(
            icon: Icons.extension_outlined,
            message:
                '「${current.name}」里还没有模组。\n去「下载 → 模组」搜一个装上，'
                '或者把 jar 拖进 ${current.name} 的 mods 目录。',
          );
        }
        return ListView(
          children: <Widget>[
            _ReportBanner(instanceId: current.id),
            const SizedBox(height: TapSpace.sm),
            for (final ModRow mod in value.entries)
              _ModTile(
                mod: mod,
                update: _updateFor(mod),
                onToggle: (bool enabled) => _toggle(current.id, mod, enabled),
                onDelete: () => _delete(current.id, mod),
              ),
            if (value.failed.isNotEmpty) ...<Widget>[
              const SizedBox(height: TapSpace.md),
              _Hint(
                icon: Icons.report_gmailerrorred_outlined,
                color: TapColors.warning,
                text:
                    '${value.failed.length} 个 jar 读不出元数据（可能是压缩包的伪装、'
                    '下载不完整，或版本太老）：\n'
                    '${value.failed.map((ModFailure f) => '· ${f.filename}：${f.error}').join('\n')}',
              ),
            ],
            const SizedBox(height: TapSpace.lg),
          ],
        );
      },
      error: (Object error, StackTrace stack) =>
          EmptyHint(icon: Icons.error_outline, message: '读模组目录失败：\n$error'),
      loading: () => const Center(child: CircularProgressIndicator()),
    );
  }

  UpdateRow? _updateFor(ModRow mod) {
    for (final UpdateRow row in _updates ?? const <UpdateRow>[]) {
      if (row.filename == mod.filename) {
        return row;
      }
    }
    return null;
  }

  Future<void> _refresh(String instanceId) async {
    ref.invalidate(modsListingProvider(instanceId));
    ref.invalidate(modsReportProvider(instanceId));
    if (_updates != null) {
      await _checkUpdates(instanceId);
    }
  }

  Future<void> _toggle(String instanceId, ModRow mod, bool enabled) async {
    final ScaffoldMessengerState messenger = ScaffoldMessenger.of(context);
    try {
      await modsSetEnabled(
        instanceId: instanceId,
        filename: mod.filename,
        enabled: enabled,
      );
      ref.invalidate(modsListingProvider(instanceId));
      ref.invalidate(modsReportProvider(instanceId));
    } catch (error) {
      messenger.showSnackBar(
        SnackBar(content: Text('${enabled ? '启用' : '禁用'}失败：$error')),
      );
    }
  }

  Future<void> _delete(String instanceId, ModRow mod) async {
    final bool? confirmed = await showDialog<bool>(
      context: context,
      builder: (BuildContext dialogContext) => AlertDialog(
        title: const Text('删除模组'),
        content: Text(
          '删掉「${mod.name}」？\n'
          '文件会从 mods 目录里移除。只是暂时不想让它生效的话，用左边的开关禁用就够了。',
        ),
        actions: <Widget>[
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: const Text('删除'),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) {
      return;
    }
    final ScaffoldMessengerState messenger = ScaffoldMessenger.of(context);
    try {
      await modsRemove(instanceId: instanceId, filename: mod.filename);
      if (!mounted) {
        return;
      }
      ref.invalidate(modsListingProvider(instanceId));
      ref.invalidate(modsReportProvider(instanceId));
    } catch (error) {
      messenger.showSnackBar(SnackBar(content: Text('删除失败：$error')));
    }
  }

  Future<void> _checkUpdates(String instanceId) async {
    setState(() {
      _checking = true;
      _updateError = null;
    });
    try {
      final List<UpdateRow> rows = await modsCheckUpdates(
        instanceId: instanceId,
      );
      if (!mounted) {
        return;
      }
      setState(() => _updates = rows);
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() {
        _updates = null;
        _updateError = '$error';
      });
    } finally {
      if (mounted) {
        setState(() => _checking = false);
      }
    }
  }
}

/// 顶部「装到哪个实例」。
class _TargetPicker extends StatelessWidget {
  const _TargetPicker({
    required this.instances,
    required this.current,
    required this.onChanged,
  });

  final List<InstanceSummary> instances;
  final InstanceSummary current;
  final ValueChanged<String?> onChanged;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: <Widget>[
        const Text(
          '实例',
          style: TextStyle(
            color: TapColors.textSecondary,
            fontSize: TapFont.caption,
          ),
        ),
        const SizedBox(width: TapSpace.sm),
        SizedBox(
          width: 260,
          child: DropdownButtonFormField<String>(
            initialValue: current.id,
            isDense: true,
            items: <DropdownMenuItem<String>>[
              for (final InstanceSummary item in instances)
                DropdownMenuItem<String>(
                  value: item.id,
                  child: Text(item.name),
                ),
            ],
            onChanged: onChanged,
          ),
        ),
        const SizedBox(width: TapSpace.md),
        Expanded(
          child: Text(
            '${current.gameVersion} · ${current.loader}',
            style: const TextStyle(
              color: TapColors.textTertiary,
              fontSize: TapFont.caption,
            ),
          ),
        ),
      ],
    );
  }
}

/// 一行模组。
class _ModTile extends StatelessWidget {
  const _ModTile({
    required this.mod,
    required this.update,
    required this.onToggle,
    required this.onDelete,
  });

  final ModRow mod;
  final UpdateRow? update;
  final ValueChanged<bool> onToggle;
  final VoidCallback onDelete;

  @override
  Widget build(BuildContext context) {
    final String version = mod.version.isEmpty ? '版本未知' : mod.version;
    final List<String> meta = <String>[
      version,
      mod.loader,
      _sizeText(mod.size),
      if (mod.nested) '嵌套 jar',
    ];
    return Container(
      margin: const EdgeInsets.only(bottom: TapSpace.xs),
      padding: const EdgeInsets.symmetric(
        horizontal: TapSpace.md,
        vertical: TapSpace.sm,
      ),
      decoration: BoxDecoration(
        color: TapColors.surface,
        borderRadius: BorderRadius.circular(TapRadius.sm),
      ),
      child: Row(
        children: <Widget>[
          Switch(value: mod.enabled, onChanged: onToggle),
          const SizedBox(width: TapSpace.md),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  mod.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: TapFont.body,
                    fontWeight: FontWeight.w600,
                    color: mod.enabled
                        ? TapColors.textPrimary
                        : TapColors.textTertiary,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  meta.join(' · '),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textTertiary,
                  ),
                ),
                Text(
                  mod.filename,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textTertiary.withValues(alpha: 0.7),
                  ),
                ),
              ],
            ),
          ),
          if (update case final UpdateRow row) ...<Widget>[
            const SizedBox(width: TapSpace.sm),
            Tooltip(
              message: '${row.localVersion} → ${row.latestVersion}',
              child: Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: TapSpace.sm,
                  vertical: 2,
                ),
                decoration: BoxDecoration(
                  color: TapColors.primary.withValues(alpha: 0.16),
                  borderRadius: BorderRadius.circular(TapRadius.sm),
                ),
                child: Text(
                  '可更新 ${row.latestVersion}',
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.primary,
                  ),
                ),
              ),
            ),
          ],
          IconButton(
            tooltip: '删除',
            onPressed: onDelete,
            icon: const Icon(Icons.delete_outline, size: 20),
          ),
        ],
      ),
    );
  }

  static String _sizeText(int bytes) {
    if (bytes >= 1024 * 1024) {
      return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
    }
    return '${(bytes / 1024).toStringAsFixed(0)} KB';
  }
}

/// 冲突/缺前置提示条。
class _ReportBanner extends ConsumerWidget {
  const _ReportBanner({required this.instanceId});

  final String instanceId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AsyncValue<ModReport> report = ref.watch(
      modsReportProvider(instanceId),
    );
    return report.when(
      data: (ModReport value) {
        if (value.conflicts.isEmpty && value.missing.isEmpty) {
          return const _Hint(
            icon: Icons.verified_outlined,
            color: TapColors.success,
            text: '依赖都齐了，没发现冲突。',
          );
        }
        return Container(
          padding: const EdgeInsets.all(TapSpace.md),
          decoration: BoxDecoration(
            color: TapColors.warning.withValues(alpha: 0.08),
            borderRadius: BorderRadius.circular(TapRadius.sm),
            border: Border.all(color: TapColors.warning.withValues(alpha: 0.4)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Row(
                children: <Widget>[
                  const Icon(
                    Icons.warning_amber_rounded,
                    size: 18,
                    color: TapColors.warning,
                  ),
                  const SizedBox(width: TapSpace.sm),
                  Expanded(
                    child: Text(
                      '查了 ${value.checked} 个模组：'
                      '${value.conflicts.length} 条冲突、${value.missing.length} 个缺前置',
                      style: const TextStyle(
                        fontSize: TapFont.caption,
                        color: TapColors.warning,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: TapSpace.sm),
              const Text(
                '建议：一次只关一个、其它留着跑，才知道是谁的问题。'
                '别一键全禁——空整合包下游戏照样崩，你会以为修好了。'
                '也别急着删文件：存档里用过的方块会变成空气。',
                style: TextStyle(
                  fontSize: TapFont.caption,
                  color: TapColors.textSecondary,
                  height: 1.5,
                ),
              ),
              for (final ConflictRow row in value.conflicts) ...<Widget>[
                const SizedBox(height: TapSpace.sm),
                Text(
                  '冲突 · ${row.a} ↔ ${row.b}（${row.reason}）：${row.detail}',
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textPrimary,
                  ),
                ),
              ],
              for (final MissingRow row in value.missing) ...<Widget>[
                const SizedBox(height: TapSpace.sm),
                Text(
                  '缺前置 · ${row.detail}',
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textPrimary,
                  ),
                ),
              ],
            ],
          ),
        );
      },
      error: (Object error, StackTrace stack) => _Hint(
        icon: Icons.error_outline,
        color: TapColors.danger,
        text: '依赖检查失败：$error',
      ),
      loading: () => const Padding(
        padding: EdgeInsets.symmetric(vertical: TapSpace.sm),
        child: LinearProgressIndicator(minHeight: 2),
      ),
    );
  }
}

/// 可更新列表。
class _UpdateList extends StatelessWidget {
  const _UpdateList({required this.updates});

  final List<UpdateRow> updates;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(TapSpace.md),
      decoration: BoxDecoration(
        color: TapColors.primary.withValues(alpha: 0.08),
        borderRadius: BorderRadius.circular(TapRadius.sm),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            '${updates.length} 个模组有新版（点「下载 → 模组」按名字搜最新的装上，'
            '再把旧的删掉）',
            style: const TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.primary,
            ),
          ),
          for (final UpdateRow row in updates) ...<Widget>[
            const SizedBox(height: TapSpace.xs),
            Text(
              '· ${row.filename}：${row.localVersion} → ${row.latestVersion}',
              style: const TextStyle(
                fontSize: TapFont.caption,
                color: TapColors.textSecondary,
                fontFamily: 'monospace',
              ),
            ),
          ],
        ],
      ),
    );
  }
}

/// 一条小提示。
class _Hint extends StatelessWidget {
  const _Hint({required this.icon, required this.color, required this.text});

  final IconData icon;
  final Color color;
  final String text;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(TapSpace.md),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.08),
        borderRadius: BorderRadius.circular(TapRadius.sm),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Icon(icon, size: 18, color: color),
          const SizedBox(width: TapSpace.sm),
          Expanded(
            child: Text(
              text,
              style: const TextStyle(
                fontSize: TapFont.caption,
                color: TapColors.textSecondary,
                height: 1.5,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
