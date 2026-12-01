import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/catalog.dart';
import '../../rust/api/instance.dart';
import '../../state/catalog_provider.dart';
import '../../state/game_provider.dart';
import '../../theme/tokens.dart';
import '../launch/new_instance_dialog.dart';
import '../shell/section_scaffold.dart';

/// 下载页：版本 / 加载器 / 模组 / 资源包 / 光影，五栏各自能搜能装。
///
/// 「装」在这里有两条路：版本与加载器是「拿它新建一个实例」（走安装流），
/// 模组/资源包/光影是「往已有实例里塞文件」。两者落盘位置不同，UI 上也不该混。
class DownloadPage extends ConsumerWidget {
  const DownloadPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return const SectionScaffold(
      title: '下载',
      subtitle: '版本、加载器、模组、资源包、光影',
      child: DefaultTabController(
        length: 5,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            TabBar(
              isScrollable: true,
              tabAlignment: TabAlignment.start,
              tabs: <Widget>[
                Tab(text: '版本'),
                Tab(text: '加载器'),
                Tab(text: '模组'),
                Tab(text: '资源包'),
                Tab(text: '光影'),
              ],
            ),
            SizedBox(height: TapSpace.md),
            Expanded(
              child: TabBarView(
                children: <Widget>[
                  _VersionsTab(),
                  _LoadersTab(),
                  _ContentTab(kind: ContentTab.mod),
                  _ContentTab(kind: ContentTab.resourcePack),
                  _ContentTab(kind: ContentTab.shader),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// 版本列表。
class _VersionsTab extends ConsumerStatefulWidget {
  const _VersionsTab();

  @override
  ConsumerState<_VersionsTab> createState() => _VersionsTabState();
}

class _VersionsTabState extends ConsumerState<_VersionsTab> {
  final TextEditingController _filter = TextEditingController();

  @override
  void dispose() {
    _filter.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AsyncValue<List<VersionRow>> versions = ref.watch(
      versionListProvider,
    );
    final String keyword = _filter.text.trim().toLowerCase();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Row(
          children: <Widget>[
            Expanded(
              child: TextField(
                controller: _filter,
                decoration: const InputDecoration(
                  isDense: true,
                  hintText: '过滤版本号，例如 1.20',
                  prefixIcon: Icon(Icons.search, size: 18),
                ),
                onChanged: (_) => setState(() {}),
              ),
            ),
            const SizedBox(width: TapSpace.md),
            Row(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Checkbox(
                  value: ref.watch(showSnapshotsProvider),
                  onChanged: (bool? value) => ref
                      .read(showSnapshotsProvider.notifier)
                      .set(value ?? false),
                ),
                const Text('含快照'),
              ],
            ),
            IconButton(
              tooltip: '重新拉取清单',
              icon: const Icon(Icons.refresh),
              onPressed: () => ref.invalidate(versionListProvider),
            ),
          ],
        ),
        const SizedBox(height: TapSpace.sm),
        Expanded(
          child: switch (versions) {
            AsyncValue<List<VersionRow>>(:final List<VersionRow> value?) =>
              _buildList(context, value, keyword),
            AsyncValue<List<VersionRow>>(error: final Object error?) =>
              EmptyHint(icon: Icons.cloud_off, message: '拉不到版本清单：\n$error'),
            _ => const Center(child: CircularProgressIndicator()),
          },
        ),
      ],
    );
  }

  Widget _buildList(
    BuildContext context,
    List<VersionRow> rows,
    String keyword,
  ) {
    final List<VersionRow> shown = keyword.isEmpty
        ? rows
        : rows
              .where((VersionRow row) => row.id.toLowerCase().contains(keyword))
              .toList(growable: false);
    if (shown.isEmpty) {
      return EmptyHint(
        icon: Icons.filter_alt_off_outlined,
        message: keyword.isEmpty ? '清单是空的' : '没有匹配「$keyword」的版本',
      );
    }
    return ListView.separated(
      itemCount: shown.length,
      separatorBuilder: (_, _) => const Divider(height: 1),
      itemBuilder: (BuildContext context, int index) {
        final VersionRow row = shown[index];
        return ListTile(
          dense: true,
          title: Row(
            children: <Widget>[
              Text(row.id, style: const TextStyle(fontWeight: FontWeight.w600)),
              if (row.latestRelease) ...<Widget>[
                const SizedBox(width: TapSpace.sm),
                const _Tag('最新正式版', color: TapColors.success),
              ],
              if (row.latestSnapshot && row.kind != 'release') ...<Widget>[
                const SizedBox(width: TapSpace.sm),
                const _Tag('最新快照', color: TapColors.warning),
              ],
              if (row.kind != 'release') ...<Widget>[
                const SizedBox(width: TapSpace.sm),
                _Tag(row.kind, color: TapColors.textTertiary),
              ],
            ],
          ),
          subtitle: Text(
            _shortDate(row.released),
            style: const TextStyle(fontSize: TapFont.caption),
          ),
          trailing: TextButton(
            onPressed: () =>
                showNewInstanceDialog(context, ref, version: row.id),
            child: const Text('新建实例'),
          ),
        );
      },
    );
  }

  /// `2026-11-25T10:12:00+00:00` → `2026-11-25`。清单里的格式是固定的，不做通用解析。
  static String _shortDate(String raw) {
    if (raw.isEmpty) {
      return '发布时间未知';
    }
    return raw.length >= 10 ? raw.substring(0, 10) : raw;
  }
}

/// 加载器列表。七种加载器是写死的——加载器不是「内容」，没有可搜索的源。
class _LoadersTab extends ConsumerWidget {
  const _LoadersTab();

  /// 顺序与安装流一致：原版在最前，OptiFine 在最后（它要用户手动跑 installer）。
  static const List<(String, String, String)> _loaders =
      <(String, String, String)>[
        ('vanilla', '原版', 'Mojang 官方版本，不带任何加载器'),
        ('fabric', 'Fabric', '轻量、更新快，模组生态最大'),
        ('quilt', 'Quilt', 'Fabric 的社区分支，多数 Fabric 模组可用'),
        ('legacy-fabric', 'Legacy Fabric', '给 1.13 以前的老版本用的 Fabric'),
        ('forge', 'Forge', '老牌加载器，整合包最多'),
        ('neoforge', 'NeoForge', 'Forge 的社区分支，1.20.2 起独立'),
        ('liteloader', 'LiteLoader', '只做客户端小功能，可与 Forge 叠加'),
        ('optifine', 'OptiFine', '光影与优化。需要自己跑一次 installer'),
      ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return ListView.separated(
      itemCount: _loaders.length,
      separatorBuilder: (_, _) => const Divider(height: 1),
      itemBuilder: (BuildContext context, int index) {
        final (String id, String name, String hint) = _loaders[index];
        return ListTile(
          title: Text(
            name,
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
          subtitle: Text(hint),
          trailing: TextButton(
            onPressed: () => showNewInstanceDialog(context, ref, loader: id),
            child: const Text('新建实例'),
          ),
        );
      },
    );
  }
}

/// 模组 / 资源包 / 光影的搜索与安装。
class _ContentTab extends ConsumerStatefulWidget {
  const _ContentTab({required this.kind});

  final ContentTab kind;

  @override
  ConsumerState<_ContentTab> createState() => _ContentTabState();
}

class _ContentTabState extends ConsumerState<_ContentTab> {
  final TextEditingController _query = TextEditingController();

  List<CatalogHit>? _hits;
  String? _error;
  bool _searching = false;

  /// 用户选的目标实例；空表示「用列表里第一个」。
  String? _target;

  /// 正在装的项目 slug（同一时刻只允许一个：源上并发拉同一目录容易撞名）。
  String? _installing;
  String? _installedNote;

  @override
  void dispose() {
    _query.dispose();
    super.dispose();
  }

  Future<void> _search(String? instanceId, String? gameVersion) async {
    final String keyword = _query.text.trim();
    if (keyword.isEmpty) {
      setState(() {
        _error = '先输点关键词';
        _hits = null;
      });
      return;
    }
    setState(() {
      _searching = true;
      _error = null;
    });
    try {
      final List<CatalogHit> hits = await searchCatalog(
        kind: widget.kind.id,
        query: keyword,
        // 资源包与光影不按加载器筛；模组按目标实例的加载器筛，否则装上去也读不了。
        loader: widget.kind == ContentTab.mod ? _loaderOf(instanceId) : '',
        gameVersion: widget.kind == ContentTab.mod ? (gameVersion ?? '') : '',
        limit: 30,
      );
      if (!mounted) {
        return;
      }
      setState(() => _hits = hits);
    } on Object catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _error = '$error');
    } finally {
      if (mounted) {
        setState(() => _searching = false);
      }
    }
  }

  /// 从实例 id 反查加载器：目标实例的加载器决定搜索结果能不能用。
  String _loaderOf(String? instanceId) {
    if (instanceId == null) {
      return '';
    }
    final List<InstanceSummary> instances =
        ref.read(instancesProvider).value ?? const <InstanceSummary>[];
    for (final InstanceSummary instance in instances) {
      if (instance.id == instanceId) {
        return instance.loader;
      }
    }
    return '';
  }

  Future<void> _install(String? instanceId, CatalogHit hit) async {
    if (instanceId == null) {
      setState(() => _error = '先在上面选一个实例');
      return;
    }
    setState(() {
      _installing = hit.slug;
      _error = null;
      _installedNote = null;
    });
    try {
      final CatalogInstalled installed = await installCatalog(
        instanceId: instanceId,
        kind: widget.kind.id,
        project: hit.slug,
      );
      if (!mounted) {
        return;
      }
      setState(() => _installedNote = '已装 ${installed.filename} 到 $instanceId');
      // 模组数变了，启动页的列表要重算。
      ref.invalidate(instancesProvider);
    } on Object catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _error = '装 ${hit.slug} 失败：$error');
    } finally {
      if (mounted) {
        setState(() => _installing = null);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final AsyncValue<List<InstanceSummary>> instances = ref.watch(
      instancesProvider,
    );
    final List<InstanceSummary> list =
        instances.value ?? const <InstanceSummary>[];
    // 目标实例：没有显式选择时用第一个——「装到哪」必须始终有答案。
    // 选中的实例可能刚被删：`DropdownButtonFormField` 的 value 必须在 items 里，
    // 否则直接 assert。所以不在列表里就回落到第一个。
    final bool known =
        _target != null && list.any((InstanceSummary one) => one.id == _target);
    final String? target = known
        ? _target
        : (list.isEmpty ? null : list.first.id);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Row(
          children: <Widget>[
            SizedBox(
              width: 200,
              child: DropdownButtonFormField<String>(
                initialValue: target,
                isDense: true,
                decoration: const InputDecoration(
                  labelText: '装到',
                  isDense: true,
                ),
                items: <DropdownMenuItem<String>>[
                  for (final InstanceSummary instance in list)
                    DropdownMenuItem<String>(
                      value: instance.id,
                      child: Text(
                        instance.name,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                ],
                onChanged: (String? value) => setState(() => _target = value),
              ),
            ),
            const SizedBox(width: TapSpace.md),
            Expanded(
              child: TextField(
                controller: _query,
                decoration: const InputDecoration(
                  isDense: true,
                  hintText: '搜关键词，例如 sodium / faithful',
                  prefixIcon: Icon(Icons.search, size: 18),
                ),
                onSubmitted: (_) =>
                    unawaited(_search(target, _gameVersionOf(target, list))),
              ),
            ),
            const SizedBox(width: TapSpace.md),
            FilledButton(
              onPressed: _searching
                  ? null
                  : () => unawaited(
                      _search(target, _gameVersionOf(target, list)),
                    ),
              child: Text(_searching ? '搜索中…' : '搜索'),
            ),
          ],
        ),
        if (instances.isLoading)
          const Padding(
            padding: EdgeInsets.only(top: TapSpace.sm),
            child: LinearProgressIndicator(),
          ),
        if (_installedNote != null)
          Padding(
            padding: const EdgeInsets.only(top: TapSpace.sm),
            child: Text(
              _installedNote!,
              style: const TextStyle(
                color: TapColors.success,
                fontSize: TapFont.caption,
              ),
            ),
          ),
        if (_error != null)
          Padding(
            padding: const EdgeInsets.only(top: TapSpace.sm),
            child: Text(
              _error!,
              style: const TextStyle(
                color: TapColors.danger,
                fontSize: TapFont.caption,
              ),
            ),
          ),
        const SizedBox(height: TapSpace.sm),
        Expanded(child: _buildResults(target)),
      ],
    );
  }

  String? _gameVersionOf(String? instanceId, List<InstanceSummary> list) {
    if (instanceId == null) {
      return null;
    }
    for (final InstanceSummary instance in list) {
      if (instance.id == instanceId) {
        return instance.gameVersion;
      }
    }
    return null;
  }

  Widget _buildResults(String? target) {
    if (_hits == null) {
      return const EmptyHint(
        icon: Icons.storefront_outlined,
        message: '输个关键词搜一下。\n装的时候会挑与你实例的加载器和游戏版本都匹配的那个版本。',
      );
    }
    final List<CatalogHit> hits = _hits!;
    if (hits.isEmpty) {
      return const EmptyHint(icon: Icons.search_off, message: '没有搜到东西');
    }
    return ListView.separated(
      itemCount: hits.length,
      separatorBuilder: (_, _) => const Divider(height: 1),
      itemBuilder: (BuildContext context, int index) {
        final CatalogHit hit = hits[index];
        final bool busy = _installing == hit.slug;
        return ListTile(
          title: Text(
            hit.title,
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
          subtitle: Text(
            '${_compactNumber(hit.downloads)} 次下载 · ${hit.slug}\n${hit.description}',
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
          ),
          isThreeLine: true,
          trailing: TextButton(
            onPressed: _installing != null || target == null
                ? null
                : () => unawaited(_install(target, hit)),
            child: Text(busy ? '装…' : '安装'),
          ),
        );
      },
    );
  }

  /// `1234567` → `1.2M`。
  static String _compactNumber(BigInt value) {
    // `downloads` 在 FFI 侧是 `u64`，Dart 收到的是 `BigInt`。
    final BigInt thousand = BigInt.from(1000);
    final BigInt million = BigInt.from(1000000);
    final BigInt billion = BigInt.from(1000000000);
    if (value >= billion) {
      return '${(value / billion).toStringAsFixed(1)}B';
    }
    if (value >= million) {
      return '${(value / million).toStringAsFixed(1)}M';
    }
    if (value >= thousand) {
      return '${(value / thousand).toStringAsFixed(1)}K';
    }
    return '$value';
  }
}

/// 小标签。
class _Tag extends StatelessWidget {
  const _Tag(this.text, {required this.color});

  final String text;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.16),
        borderRadius: const BorderRadius.all(Radius.circular(TapRadius.sm)),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: TapSpace.sm,
          vertical: 2,
        ),
        child: Text(
          text,
          style: TextStyle(color: color, fontSize: TapFont.caption),
        ),
      ),
    );
  }
}
