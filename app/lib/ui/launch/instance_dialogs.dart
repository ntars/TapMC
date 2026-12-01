import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/game.dart';
import '../../rust/api/instance.dart';
import '../../state/game_provider.dart';
import '../../theme/tokens.dart';

/// 编辑实例：改名与内存。其余字段（版本、加载器）改起来等于重装，
/// 这版不做——重装走「新建」，界面里只提示一句。
Future<void> showEditInstanceDialog(
  BuildContext context,
  WidgetRef ref,
  InstanceSummary instance,
) {
  return showDialog<void>(
    context: context,
    builder: (BuildContext context) => _EditInstanceDialog(instance: instance),
  );
}

class _EditInstanceDialog extends ConsumerStatefulWidget {
  const _EditInstanceDialog({required this.instance});

  final InstanceSummary instance;

  @override
  ConsumerState<_EditInstanceDialog> createState() =>
      _EditInstanceDialogState();
}

class _EditInstanceDialogState extends ConsumerState<_EditInstanceDialog> {
  late final TextEditingController _name = TextEditingController(
    text: widget.instance.name,
  );
  late final TextEditingController _memory = TextEditingController(
    text: widget.instance.memoryAuto ? '' : '${widget.instance.memoryMb}',
  );
  String? _error;
  bool _saving = false;

  @override
  void dispose() {
    _name.dispose();
    _memory.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('编辑实例'),
      content: SizedBox(
        width: 420,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            TextField(
              controller: _name,
              decoration: const InputDecoration(labelText: '实例名'),
            ),
            const SizedBox(height: TapSpace.md),
            TextField(
              controller: _memory,
              keyboardType: TextInputType.number,
              decoration: const InputDecoration(
                labelText: '内存 MB',
                helperText: '留空自动；范围 512–65536',
              ),
            ),
            const SizedBox(height: TapSpace.md),
            Text(
              '版本与加载器：${widget.instance.gameVersion} · '
              '${widget.instance.loader}。要换加载器请新建一个实例（等于重装）。',
              style: const TextStyle(
                fontSize: TapFont.caption,
                color: TapColors.textSecondary,
              ),
            ),
            if (_error != null) ...<Widget>[
              const SizedBox(height: TapSpace.sm),
              Text(
                _error!,
                style: const TextStyle(
                  color: TapColors.danger,
                  fontSize: TapFont.caption,
                ),
              ),
            ],
          ],
        ),
      ),
      actions: <Widget>[
        TextButton(
          onPressed: _saving ? null : () => Navigator.of(context).pop(),
          child: const Text('取消'),
        ),
        FilledButton(
          onPressed: _saving ? null : _save,
          child: Text(_saving ? '保存中…' : '保存'),
        ),
      ],
    );
  }

  Future<void> _save() async {
    final String name = _name.text.trim();
    if (name.isEmpty) {
      setState(() => _error = '名称不能为空');
      return;
    }
    final String memoryRaw = _memory.text.trim();
    int? memory;
    if (memoryRaw.isNotEmpty) {
      memory = int.tryParse(memoryRaw);
      if (memory == null) {
        setState(() => _error = '内存要填数字（MB）');
        return;
      }
    }

    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      if (name != widget.instance.name) {
        await renameInstance(instanceId: widget.instance.id, name: name);
      }
      if (memory != widget.instance.memoryMb || memory == null) {
        await setInstanceMemory(instanceId: widget.instance.id, mb: memory);
      }
      ref.invalidate(instancesProvider);
      if (mounted) Navigator.of(context).pop();
    } catch (error) {
      if (mounted) {
        setState(() {
          _error = '$error';
          _saving = false;
        });
      }
    }
  }
}
