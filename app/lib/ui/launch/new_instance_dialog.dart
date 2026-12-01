import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/install.dart';
import '../../state/game_provider.dart';
import '../../state/settings_provider.dart';
import '../../theme/tokens.dart';

/// 新建实例对话框：填表 → 装（进度直接显示在对话框里）→ 关掉并刷新列表。
///
/// 安装是长任务（原版十几秒、带资源几分钟），所以对话框在装的过程中不能关：
/// 关掉只是把这个 stream 丢掉，Rust 侧还在下，用户会以为失败了。
/// [version] 与 [loader] 是预填值：下载页点某个版本/某个加载器的「装」时带进来，
/// 免得用户再手打一遍。
Future<void> showNewInstanceDialog(
  BuildContext context,
  WidgetRef ref, {
  String? version,
  String? loader,
}) {
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (BuildContext context) =>
        _NewInstanceDialog(version: version, loader: loader),
  );
}

class _NewInstanceDialog extends ConsumerStatefulWidget {
  const _NewInstanceDialog({this.version, this.loader});

  /// 预填的游戏版本。
  final String? version;

  /// 预填的加载器（`vanilla` / `fabric` / …）。
  final String? loader;

  @override
  ConsumerState<_NewInstanceDialog> createState() => _NewInstanceDialogState();
}

class _NewInstanceDialogState extends ConsumerState<_NewInstanceDialog> {
  late final TextEditingController _name = TextEditingController(
    text: widget.version ?? '1.20.1',
  );
  late final TextEditingController _version = TextEditingController(
    text: widget.version ?? '1.20.1',
  );
  final TextEditingController _loaderVersion = TextEditingController();

  /// 内存初值来自设置页（「新建实例的默认内存」）。
  ///
  /// 自动推算开着就留空——空值在 Rust 侧就是「按版本与物理内存推算」，
  /// 填一个数字等于替用户关掉了自动。两条路径不能同时存在，否则
  /// 用户改设置会看不出任何变化。
  late final TextEditingController _memory = TextEditingController(
    text: _initialMemory(),
  );

  String _initialMemory() {
    final Settings settings = ref.read(settingsProvider);
    return settings.autoMemory ? '' : '${settings.defaultMemoryMb}';
  }

  late String _loader = widget.loader ?? 'vanilla';
  bool _skipAssets = false;
  bool _installing = false;

  String _stage = '';
  double? _percent;
  String? _error;
  String? _instructions;

  StreamSubscription<InstallEvent>? _subscription;

  @override
  void dispose() {
    unawaited(_subscription?.cancel());
    _name.dispose();
    _version.dispose();
    _loaderVersion.dispose();
    _memory.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('新建实例'),
      content: SizedBox(
        width: 520,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: _installing ? _buildProgress() : _buildForm(),
          ),
        ),
      ),
      actions: _installing
          ? <Widget>[
              TextButton(
                onPressed: () => setState(() {
                  _installing = false;
                  _error = null;
                }),
                child: const Text('收起'),
              ),
            ]
          : <Widget>[
              TextButton(
                onPressed: () => Navigator.of(context).pop(),
                child: const Text('取消'),
              ),
              FilledButton(onPressed: _submit, child: const Text('开始安装')),
            ],
    );
  }

  List<Widget> _buildForm() {
    return <Widget>[
      TextField(
        controller: _name,
        decoration: const InputDecoration(
          labelText: '实例名',
          helperText: '同时作为目录名，只能用字母、数字、- 和 _',
        ),
      ),
      const SizedBox(height: TapSpace.md),
      TextField(
        controller: _version,
        decoration: const InputDecoration(
          labelText: '游戏版本',
          helperText: '例如 1.20.1、1.12.2、1.8.9',
        ),
      ),
      const SizedBox(height: TapSpace.md),
      DropdownButtonFormField<String>(
        initialValue: _loader,
        decoration: const InputDecoration(labelText: '加载器'),
        items: const <DropdownMenuItem<String>>[
          DropdownMenuItem<String>(value: 'vanilla', child: Text('原版')),
          DropdownMenuItem<String>(value: 'fabric', child: Text('Fabric')),
          DropdownMenuItem<String>(value: 'quilt', child: Text('Quilt')),
          DropdownMenuItem<String>(value: 'forge', child: Text('Forge')),
          DropdownMenuItem<String>(value: 'neoforge', child: Text('NeoForge')),
          DropdownMenuItem<String>(
            value: 'liteloader',
            child: Text('LiteLoader'),
          ),
          DropdownMenuItem<String>(value: 'optifine', child: Text('OptiFine')),
        ],
        onChanged: (String? value) {
          if (value != null) setState(() => _loader = value);
        },
      ),
      if (_loader != 'vanilla') ...<Widget>[
        const SizedBox(height: TapSpace.md),
        TextField(
          controller: _loaderVersion,
          decoration: const InputDecoration(
            labelText: '加载器版本（可空）',
            helperText: '留空取最新稳定版',
          ),
        ),
      ],
      const SizedBox(height: TapSpace.md),
      TextField(
        controller: _memory,
        keyboardType: TextInputType.number,
        decoration: const InputDecoration(
          labelText: '内存 MB（可空）',
          helperText: '留空自动按版本推算；一般 4096–8192',
        ),
      ),
      const SizedBox(height: TapSpace.sm),
      SwitchListTile(
        contentPadding: EdgeInsets.zero,
        value: _skipAssets,
        onChanged: (bool value) => setState(() => _skipAssets = value),
        title: const Text('跳过资源下载'),
        subtitle: const Text('只装一个能启动的骨架，游戏里没声音、没语言文件'),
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
    ];
  }

  List<Widget> _buildProgress() {
    return <Widget>[
      Text(_stage, style: const TextStyle(fontSize: TapFont.body)),
      const SizedBox(height: TapSpace.md),
      LinearProgressIndicator(value: _percent == null ? null : _percent! / 100),
      const SizedBox(height: TapSpace.sm),
      Text(
        _percent == null ? '这一步没有总量，稍等' : '${_percent!.toStringAsFixed(0)}%',
        style: const TextStyle(
          fontSize: TapFont.caption,
          color: TapColors.textSecondary,
        ),
      ),
      if (_instructions != null) ...<Widget>[
        const SizedBox(height: TapSpace.md),
        SelectableText(
          _instructions!,
          style: const TextStyle(
            fontSize: TapFont.caption,
            fontFamily: 'monospace',
          ),
        ),
        const SizedBox(height: TapSpace.sm),
        const Text(
          '装完点「收起」，再点一次「开始安装」就会自动接管。',
          style: TextStyle(
            fontSize: TapFont.caption,
            color: TapColors.textSecondary,
          ),
        ),
      ],
      if (_error != null) ...<Widget>[
        const SizedBox(height: TapSpace.md),
        Text(
          _error!,
          style: const TextStyle(
            color: TapColors.danger,
            fontSize: TapFont.caption,
          ),
        ),
      ],
    ];
  }

  void _submit() {
    final String name = _name.text.trim();
    final String version = _version.text.trim();
    if (name.isEmpty || version.isEmpty) {
      setState(() => _error = '实例名和游戏版本都要填');
      return;
    }
    int? memory;
    final String memoryRaw = _memory.text.trim();
    if (memoryRaw.isNotEmpty) {
      memory = int.tryParse(memoryRaw);
      if (memory == null) {
        setState(() => _error = '内存要填数字（MB）');
        return;
      }
    }

    setState(() {
      _installing = true;
      _error = null;
      _instructions = null;
      _stage = '正在准备…';
      _percent = null;
    });

    unawaited(_subscription?.cancel());
    _subscription =
        installInstance(
          params: InstallParams(
            gameVersion: version,
            instanceId: name,
            name: name,
            loader: _loader,
            loaderVersion: _loaderVersion.text.trim().isEmpty
                ? null
                : _loaderVersion.text.trim(),
            memoryMb: memory,
            skipAssets: _skipAssets,
          ),
        ).listen(
          _onEvent,
          onError: (Object error) {
            setState(() {
              _error = '$error';
              _installing = false;
            });
          },
        );
  }

  void _onEvent(InstallEvent event) {
    if (!mounted) return;
    switch (event.status) {
      case 'progress':
        setState(() {
          _stage = event.stage;
          _percent = event.percent;
        });
      case 'ready':
        ref.invalidate(instancesProvider);
        ref.read(selectedIdProvider.notifier).select(event.instanceId);
        Navigator.of(context).pop();
      case 'needs_user':
        setState(() {
          _stage = 'OptiFine 需要你自己跑一次 installer';
          _instructions = event.instructions;
          _percent = null;
          _installing = false;
        });
      case 'failed':
        setState(() {
          _error = event.error;
          _installing = false;
        });
    }
  }
}
