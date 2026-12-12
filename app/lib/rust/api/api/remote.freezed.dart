// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'remote.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RemoteMessage {





@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'RemoteMessage()';
}


}

/// @nodoc
class $RemoteMessageCopyWith<$Res>  {
$RemoteMessageCopyWith(RemoteMessage _, $Res Function(RemoteMessage) __);
}


/// Adds pattern-matching-related methods to [RemoteMessage].
extension RemoteMessagePatterns on RemoteMessage {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( RemoteMessage_PairRequest value)?  pairRequest,TResult Function( RemoteMessage_PairSuccess value)?  pairSuccess,TResult Function( RemoteMessage_PairFailed value)?  pairFailed,TResult Function( RemoteMessage_ListInstances value)?  listInstances,TResult Function( RemoteMessage_Instances value)?  instances,TResult Function( RemoteMessage_Launch value)?  launch,TResult Function( RemoteMessage_LaunchResult value)?  launchResult,TResult Function( RemoteMessage_InstallMod value)?  installMod,TResult Function( RemoteMessage_InstallResult value)?  installResult,TResult Function( RemoteMessage_Ping value)?  ping,TResult Function( RemoteMessage_Pong value)?  pong,TResult Function( RemoteMessage_Disconnect value)?  disconnect,TResult Function( RemoteMessage_ListServers value)?  listServers,TResult Function( RemoteMessage_Servers value)?  servers,TResult Function( RemoteMessage_ServerControl value)?  serverControl,TResult Function( RemoteMessage_ServerControlResult value)?  serverControlResult,TResult Function( RemoteMessage_ConsoleCommand value)?  consoleCommand,TResult Function( RemoteMessage_ConsoleOutput value)?  consoleOutput,TResult Function( RemoteMessage_PlayerList value)?  playerList,TResult Function( RemoteMessage_Players value)?  players,required TResult orElse(),}){
final _that = this;
switch (_that) {
case RemoteMessage_PairRequest() when pairRequest != null:
return pairRequest(_that);case RemoteMessage_PairSuccess() when pairSuccess != null:
return pairSuccess(_that);case RemoteMessage_PairFailed() when pairFailed != null:
return pairFailed(_that);case RemoteMessage_ListInstances() when listInstances != null:
return listInstances(_that);case RemoteMessage_Instances() when instances != null:
return instances(_that);case RemoteMessage_Launch() when launch != null:
return launch(_that);case RemoteMessage_LaunchResult() when launchResult != null:
return launchResult(_that);case RemoteMessage_InstallMod() when installMod != null:
return installMod(_that);case RemoteMessage_InstallResult() when installResult != null:
return installResult(_that);case RemoteMessage_Ping() when ping != null:
return ping(_that);case RemoteMessage_Pong() when pong != null:
return pong(_that);case RemoteMessage_Disconnect() when disconnect != null:
return disconnect(_that);case RemoteMessage_ListServers() when listServers != null:
return listServers(_that);case RemoteMessage_Servers() when servers != null:
return servers(_that);case RemoteMessage_ServerControl() when serverControl != null:
return serverControl(_that);case RemoteMessage_ServerControlResult() when serverControlResult != null:
return serverControlResult(_that);case RemoteMessage_ConsoleCommand() when consoleCommand != null:
return consoleCommand(_that);case RemoteMessage_ConsoleOutput() when consoleOutput != null:
return consoleOutput(_that);case RemoteMessage_PlayerList() when playerList != null:
return playerList(_that);case RemoteMessage_Players() when players != null:
return players(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( RemoteMessage_PairRequest value)  pairRequest,required TResult Function( RemoteMessage_PairSuccess value)  pairSuccess,required TResult Function( RemoteMessage_PairFailed value)  pairFailed,required TResult Function( RemoteMessage_ListInstances value)  listInstances,required TResult Function( RemoteMessage_Instances value)  instances,required TResult Function( RemoteMessage_Launch value)  launch,required TResult Function( RemoteMessage_LaunchResult value)  launchResult,required TResult Function( RemoteMessage_InstallMod value)  installMod,required TResult Function( RemoteMessage_InstallResult value)  installResult,required TResult Function( RemoteMessage_Ping value)  ping,required TResult Function( RemoteMessage_Pong value)  pong,required TResult Function( RemoteMessage_Disconnect value)  disconnect,required TResult Function( RemoteMessage_ListServers value)  listServers,required TResult Function( RemoteMessage_Servers value)  servers,required TResult Function( RemoteMessage_ServerControl value)  serverControl,required TResult Function( RemoteMessage_ServerControlResult value)  serverControlResult,required TResult Function( RemoteMessage_ConsoleCommand value)  consoleCommand,required TResult Function( RemoteMessage_ConsoleOutput value)  consoleOutput,required TResult Function( RemoteMessage_PlayerList value)  playerList,required TResult Function( RemoteMessage_Players value)  players,}){
final _that = this;
switch (_that) {
case RemoteMessage_PairRequest():
return pairRequest(_that);case RemoteMessage_PairSuccess():
return pairSuccess(_that);case RemoteMessage_PairFailed():
return pairFailed(_that);case RemoteMessage_ListInstances():
return listInstances(_that);case RemoteMessage_Instances():
return instances(_that);case RemoteMessage_Launch():
return launch(_that);case RemoteMessage_LaunchResult():
return launchResult(_that);case RemoteMessage_InstallMod():
return installMod(_that);case RemoteMessage_InstallResult():
return installResult(_that);case RemoteMessage_Ping():
return ping(_that);case RemoteMessage_Pong():
return pong(_that);case RemoteMessage_Disconnect():
return disconnect(_that);case RemoteMessage_ListServers():
return listServers(_that);case RemoteMessage_Servers():
return servers(_that);case RemoteMessage_ServerControl():
return serverControl(_that);case RemoteMessage_ServerControlResult():
return serverControlResult(_that);case RemoteMessage_ConsoleCommand():
return consoleCommand(_that);case RemoteMessage_ConsoleOutput():
return consoleOutput(_that);case RemoteMessage_PlayerList():
return playerList(_that);case RemoteMessage_Players():
return players(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( RemoteMessage_PairRequest value)?  pairRequest,TResult? Function( RemoteMessage_PairSuccess value)?  pairSuccess,TResult? Function( RemoteMessage_PairFailed value)?  pairFailed,TResult? Function( RemoteMessage_ListInstances value)?  listInstances,TResult? Function( RemoteMessage_Instances value)?  instances,TResult? Function( RemoteMessage_Launch value)?  launch,TResult? Function( RemoteMessage_LaunchResult value)?  launchResult,TResult? Function( RemoteMessage_InstallMod value)?  installMod,TResult? Function( RemoteMessage_InstallResult value)?  installResult,TResult? Function( RemoteMessage_Ping value)?  ping,TResult? Function( RemoteMessage_Pong value)?  pong,TResult? Function( RemoteMessage_Disconnect value)?  disconnect,TResult? Function( RemoteMessage_ListServers value)?  listServers,TResult? Function( RemoteMessage_Servers value)?  servers,TResult? Function( RemoteMessage_ServerControl value)?  serverControl,TResult? Function( RemoteMessage_ServerControlResult value)?  serverControlResult,TResult? Function( RemoteMessage_ConsoleCommand value)?  consoleCommand,TResult? Function( RemoteMessage_ConsoleOutput value)?  consoleOutput,TResult? Function( RemoteMessage_PlayerList value)?  playerList,TResult? Function( RemoteMessage_Players value)?  players,}){
final _that = this;
switch (_that) {
case RemoteMessage_PairRequest() when pairRequest != null:
return pairRequest(_that);case RemoteMessage_PairSuccess() when pairSuccess != null:
return pairSuccess(_that);case RemoteMessage_PairFailed() when pairFailed != null:
return pairFailed(_that);case RemoteMessage_ListInstances() when listInstances != null:
return listInstances(_that);case RemoteMessage_Instances() when instances != null:
return instances(_that);case RemoteMessage_Launch() when launch != null:
return launch(_that);case RemoteMessage_LaunchResult() when launchResult != null:
return launchResult(_that);case RemoteMessage_InstallMod() when installMod != null:
return installMod(_that);case RemoteMessage_InstallResult() when installResult != null:
return installResult(_that);case RemoteMessage_Ping() when ping != null:
return ping(_that);case RemoteMessage_Pong() when pong != null:
return pong(_that);case RemoteMessage_Disconnect() when disconnect != null:
return disconnect(_that);case RemoteMessage_ListServers() when listServers != null:
return listServers(_that);case RemoteMessage_Servers() when servers != null:
return servers(_that);case RemoteMessage_ServerControl() when serverControl != null:
return serverControl(_that);case RemoteMessage_ServerControlResult() when serverControlResult != null:
return serverControlResult(_that);case RemoteMessage_ConsoleCommand() when consoleCommand != null:
return consoleCommand(_that);case RemoteMessage_ConsoleOutput() when consoleOutput != null:
return consoleOutput(_that);case RemoteMessage_PlayerList() when playerList != null:
return playerList(_that);case RemoteMessage_Players() when players != null:
return players(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String code)?  pairRequest,TResult Function( String sessionKey)?  pairSuccess,TResult Function( String reason)?  pairFailed,TResult Function()?  listInstances,TResult Function( List<InstanceInfo> instances)?  instances,TResult Function( String instanceId)?  launch,TResult Function( bool success,  String message)?  launchResult,TResult Function( String instanceId,  String projectId)?  installMod,TResult Function( bool success,  String message)?  installResult,TResult Function()?  ping,TResult Function()?  pong,TResult Function( String reason)?  disconnect,TResult Function()?  listServers,TResult Function( List<ServerInfo> servers)?  servers,TResult Function( String serverId,  String action)?  serverControl,TResult Function( bool success,  String message)?  serverControlResult,TResult Function( String serverId,  String command)?  consoleCommand,TResult Function( List<ConsoleLine> lines)?  consoleOutput,TResult Function( String serverId)?  playerList,TResult Function( List<String> players)?  players,required TResult orElse(),}) {final _that = this;
switch (_that) {
case RemoteMessage_PairRequest() when pairRequest != null:
return pairRequest(_that.code);case RemoteMessage_PairSuccess() when pairSuccess != null:
return pairSuccess(_that.sessionKey);case RemoteMessage_PairFailed() when pairFailed != null:
return pairFailed(_that.reason);case RemoteMessage_ListInstances() when listInstances != null:
return listInstances();case RemoteMessage_Instances() when instances != null:
return instances(_that.instances);case RemoteMessage_Launch() when launch != null:
return launch(_that.instanceId);case RemoteMessage_LaunchResult() when launchResult != null:
return launchResult(_that.success,_that.message);case RemoteMessage_InstallMod() when installMod != null:
return installMod(_that.instanceId,_that.projectId);case RemoteMessage_InstallResult() when installResult != null:
return installResult(_that.success,_that.message);case RemoteMessage_Ping() when ping != null:
return ping();case RemoteMessage_Pong() when pong != null:
return pong();case RemoteMessage_Disconnect() when disconnect != null:
return disconnect(_that.reason);case RemoteMessage_ListServers() when listServers != null:
return listServers();case RemoteMessage_Servers() when servers != null:
return servers(_that.servers);case RemoteMessage_ServerControl() when serverControl != null:
return serverControl(_that.serverId,_that.action);case RemoteMessage_ServerControlResult() when serverControlResult != null:
return serverControlResult(_that.success,_that.message);case RemoteMessage_ConsoleCommand() when consoleCommand != null:
return consoleCommand(_that.serverId,_that.command);case RemoteMessage_ConsoleOutput() when consoleOutput != null:
return consoleOutput(_that.lines);case RemoteMessage_PlayerList() when playerList != null:
return playerList(_that.serverId);case RemoteMessage_Players() when players != null:
return players(_that.players);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String code)  pairRequest,required TResult Function( String sessionKey)  pairSuccess,required TResult Function( String reason)  pairFailed,required TResult Function()  listInstances,required TResult Function( List<InstanceInfo> instances)  instances,required TResult Function( String instanceId)  launch,required TResult Function( bool success,  String message)  launchResult,required TResult Function( String instanceId,  String projectId)  installMod,required TResult Function( bool success,  String message)  installResult,required TResult Function()  ping,required TResult Function()  pong,required TResult Function( String reason)  disconnect,required TResult Function()  listServers,required TResult Function( List<ServerInfo> servers)  servers,required TResult Function( String serverId,  String action)  serverControl,required TResult Function( bool success,  String message)  serverControlResult,required TResult Function( String serverId,  String command)  consoleCommand,required TResult Function( List<ConsoleLine> lines)  consoleOutput,required TResult Function( String serverId)  playerList,required TResult Function( List<String> players)  players,}) {final _that = this;
switch (_that) {
case RemoteMessage_PairRequest():
return pairRequest(_that.code);case RemoteMessage_PairSuccess():
return pairSuccess(_that.sessionKey);case RemoteMessage_PairFailed():
return pairFailed(_that.reason);case RemoteMessage_ListInstances():
return listInstances();case RemoteMessage_Instances():
return instances(_that.instances);case RemoteMessage_Launch():
return launch(_that.instanceId);case RemoteMessage_LaunchResult():
return launchResult(_that.success,_that.message);case RemoteMessage_InstallMod():
return installMod(_that.instanceId,_that.projectId);case RemoteMessage_InstallResult():
return installResult(_that.success,_that.message);case RemoteMessage_Ping():
return ping();case RemoteMessage_Pong():
return pong();case RemoteMessage_Disconnect():
return disconnect(_that.reason);case RemoteMessage_ListServers():
return listServers();case RemoteMessage_Servers():
return servers(_that.servers);case RemoteMessage_ServerControl():
return serverControl(_that.serverId,_that.action);case RemoteMessage_ServerControlResult():
return serverControlResult(_that.success,_that.message);case RemoteMessage_ConsoleCommand():
return consoleCommand(_that.serverId,_that.command);case RemoteMessage_ConsoleOutput():
return consoleOutput(_that.lines);case RemoteMessage_PlayerList():
return playerList(_that.serverId);case RemoteMessage_Players():
return players(_that.players);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String code)?  pairRequest,TResult? Function( String sessionKey)?  pairSuccess,TResult? Function( String reason)?  pairFailed,TResult? Function()?  listInstances,TResult? Function( List<InstanceInfo> instances)?  instances,TResult? Function( String instanceId)?  launch,TResult? Function( bool success,  String message)?  launchResult,TResult? Function( String instanceId,  String projectId)?  installMod,TResult? Function( bool success,  String message)?  installResult,TResult? Function()?  ping,TResult? Function()?  pong,TResult? Function( String reason)?  disconnect,TResult? Function()?  listServers,TResult? Function( List<ServerInfo> servers)?  servers,TResult? Function( String serverId,  String action)?  serverControl,TResult? Function( bool success,  String message)?  serverControlResult,TResult? Function( String serverId,  String command)?  consoleCommand,TResult? Function( List<ConsoleLine> lines)?  consoleOutput,TResult? Function( String serverId)?  playerList,TResult? Function( List<String> players)?  players,}) {final _that = this;
switch (_that) {
case RemoteMessage_PairRequest() when pairRequest != null:
return pairRequest(_that.code);case RemoteMessage_PairSuccess() when pairSuccess != null:
return pairSuccess(_that.sessionKey);case RemoteMessage_PairFailed() when pairFailed != null:
return pairFailed(_that.reason);case RemoteMessage_ListInstances() when listInstances != null:
return listInstances();case RemoteMessage_Instances() when instances != null:
return instances(_that.instances);case RemoteMessage_Launch() when launch != null:
return launch(_that.instanceId);case RemoteMessage_LaunchResult() when launchResult != null:
return launchResult(_that.success,_that.message);case RemoteMessage_InstallMod() when installMod != null:
return installMod(_that.instanceId,_that.projectId);case RemoteMessage_InstallResult() when installResult != null:
return installResult(_that.success,_that.message);case RemoteMessage_Ping() when ping != null:
return ping();case RemoteMessage_Pong() when pong != null:
return pong();case RemoteMessage_Disconnect() when disconnect != null:
return disconnect(_that.reason);case RemoteMessage_ListServers() when listServers != null:
return listServers();case RemoteMessage_Servers() when servers != null:
return servers(_that.servers);case RemoteMessage_ServerControl() when serverControl != null:
return serverControl(_that.serverId,_that.action);case RemoteMessage_ServerControlResult() when serverControlResult != null:
return serverControlResult(_that.success,_that.message);case RemoteMessage_ConsoleCommand() when consoleCommand != null:
return consoleCommand(_that.serverId,_that.command);case RemoteMessage_ConsoleOutput() when consoleOutput != null:
return consoleOutput(_that.lines);case RemoteMessage_PlayerList() when playerList != null:
return playerList(_that.serverId);case RemoteMessage_Players() when players != null:
return players(_that.players);case _:
  return null;

}
}

}

/// @nodoc


class RemoteMessage_PairRequest extends RemoteMessage {
  const RemoteMessage_PairRequest({required this.code}): super._();
  

 final  String code;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_PairRequestCopyWith<RemoteMessage_PairRequest> get copyWith => _$RemoteMessage_PairRequestCopyWithImpl<RemoteMessage_PairRequest>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_PairRequest&&(identical(other.code, code) || other.code == code));
}


@override
int get hashCode => Object.hash(runtimeType,code);

@override
String toString() {
  return 'RemoteMessage.pairRequest(code: $code)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_PairRequestCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_PairRequestCopyWith(RemoteMessage_PairRequest value, $Res Function(RemoteMessage_PairRequest) _then) = _$RemoteMessage_PairRequestCopyWithImpl;
@useResult
$Res call({
 String code
});




}
/// @nodoc
class _$RemoteMessage_PairRequestCopyWithImpl<$Res>
    implements $RemoteMessage_PairRequestCopyWith<$Res> {
  _$RemoteMessage_PairRequestCopyWithImpl(this._self, this._then);

  final RemoteMessage_PairRequest _self;
  final $Res Function(RemoteMessage_PairRequest) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? code = null,}) {
  return _then(RemoteMessage_PairRequest(
code: null == code ? _self.code : code // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_PairSuccess extends RemoteMessage {
  const RemoteMessage_PairSuccess({required this.sessionKey}): super._();
  

 final  String sessionKey;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_PairSuccessCopyWith<RemoteMessage_PairSuccess> get copyWith => _$RemoteMessage_PairSuccessCopyWithImpl<RemoteMessage_PairSuccess>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_PairSuccess&&(identical(other.sessionKey, sessionKey) || other.sessionKey == sessionKey));
}


@override
int get hashCode => Object.hash(runtimeType,sessionKey);

@override
String toString() {
  return 'RemoteMessage.pairSuccess(sessionKey: $sessionKey)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_PairSuccessCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_PairSuccessCopyWith(RemoteMessage_PairSuccess value, $Res Function(RemoteMessage_PairSuccess) _then) = _$RemoteMessage_PairSuccessCopyWithImpl;
@useResult
$Res call({
 String sessionKey
});




}
/// @nodoc
class _$RemoteMessage_PairSuccessCopyWithImpl<$Res>
    implements $RemoteMessage_PairSuccessCopyWith<$Res> {
  _$RemoteMessage_PairSuccessCopyWithImpl(this._self, this._then);

  final RemoteMessage_PairSuccess _self;
  final $Res Function(RemoteMessage_PairSuccess) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? sessionKey = null,}) {
  return _then(RemoteMessage_PairSuccess(
sessionKey: null == sessionKey ? _self.sessionKey : sessionKey // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_PairFailed extends RemoteMessage {
  const RemoteMessage_PairFailed({required this.reason}): super._();
  

 final  String reason;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_PairFailedCopyWith<RemoteMessage_PairFailed> get copyWith => _$RemoteMessage_PairFailedCopyWithImpl<RemoteMessage_PairFailed>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_PairFailed&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode => Object.hash(runtimeType,reason);

@override
String toString() {
  return 'RemoteMessage.pairFailed(reason: $reason)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_PairFailedCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_PairFailedCopyWith(RemoteMessage_PairFailed value, $Res Function(RemoteMessage_PairFailed) _then) = _$RemoteMessage_PairFailedCopyWithImpl;
@useResult
$Res call({
 String reason
});




}
/// @nodoc
class _$RemoteMessage_PairFailedCopyWithImpl<$Res>
    implements $RemoteMessage_PairFailedCopyWith<$Res> {
  _$RemoteMessage_PairFailedCopyWithImpl(this._self, this._then);

  final RemoteMessage_PairFailed _self;
  final $Res Function(RemoteMessage_PairFailed) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? reason = null,}) {
  return _then(RemoteMessage_PairFailed(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_ListInstances extends RemoteMessage {
  const RemoteMessage_ListInstances(): super._();
  






@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_ListInstances);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'RemoteMessage.listInstances()';
}


}




/// @nodoc


class RemoteMessage_Instances extends RemoteMessage {
  const RemoteMessage_Instances({required  List<InstanceInfo> instances}): _instances = instances,super._();
  

 final  List<InstanceInfo> _instances;
 List<InstanceInfo> get instances {
  if (_instances is EqualUnmodifiableListView) return _instances;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_instances);
}


/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_InstancesCopyWith<RemoteMessage_Instances> get copyWith => _$RemoteMessage_InstancesCopyWithImpl<RemoteMessage_Instances>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Instances&&const DeepCollectionEquality().equals(other._instances, _instances));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_instances));

@override
String toString() {
  return 'RemoteMessage.instances(instances: $instances)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_InstancesCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_InstancesCopyWith(RemoteMessage_Instances value, $Res Function(RemoteMessage_Instances) _then) = _$RemoteMessage_InstancesCopyWithImpl;
@useResult
$Res call({
 List<InstanceInfo> instances
});




}
/// @nodoc
class _$RemoteMessage_InstancesCopyWithImpl<$Res>
    implements $RemoteMessage_InstancesCopyWith<$Res> {
  _$RemoteMessage_InstancesCopyWithImpl(this._self, this._then);

  final RemoteMessage_Instances _self;
  final $Res Function(RemoteMessage_Instances) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? instances = null,}) {
  return _then(RemoteMessage_Instances(
instances: null == instances ? _self._instances : instances // ignore: cast_nullable_to_non_nullable
as List<InstanceInfo>,
  ));
}


}

/// @nodoc


class RemoteMessage_Launch extends RemoteMessage {
  const RemoteMessage_Launch({required this.instanceId}): super._();
  

 final  String instanceId;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_LaunchCopyWith<RemoteMessage_Launch> get copyWith => _$RemoteMessage_LaunchCopyWithImpl<RemoteMessage_Launch>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Launch&&(identical(other.instanceId, instanceId) || other.instanceId == instanceId));
}


@override
int get hashCode => Object.hash(runtimeType,instanceId);

@override
String toString() {
  return 'RemoteMessage.launch(instanceId: $instanceId)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_LaunchCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_LaunchCopyWith(RemoteMessage_Launch value, $Res Function(RemoteMessage_Launch) _then) = _$RemoteMessage_LaunchCopyWithImpl;
@useResult
$Res call({
 String instanceId
});




}
/// @nodoc
class _$RemoteMessage_LaunchCopyWithImpl<$Res>
    implements $RemoteMessage_LaunchCopyWith<$Res> {
  _$RemoteMessage_LaunchCopyWithImpl(this._self, this._then);

  final RemoteMessage_Launch _self;
  final $Res Function(RemoteMessage_Launch) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? instanceId = null,}) {
  return _then(RemoteMessage_Launch(
instanceId: null == instanceId ? _self.instanceId : instanceId // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_LaunchResult extends RemoteMessage {
  const RemoteMessage_LaunchResult({required this.success, required this.message}): super._();
  

 final  bool success;
 final  String message;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_LaunchResultCopyWith<RemoteMessage_LaunchResult> get copyWith => _$RemoteMessage_LaunchResultCopyWithImpl<RemoteMessage_LaunchResult>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_LaunchResult&&(identical(other.success, success) || other.success == success)&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode => Object.hash(runtimeType,success,message);

@override
String toString() {
  return 'RemoteMessage.launchResult(success: $success, message: $message)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_LaunchResultCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_LaunchResultCopyWith(RemoteMessage_LaunchResult value, $Res Function(RemoteMessage_LaunchResult) _then) = _$RemoteMessage_LaunchResultCopyWithImpl;
@useResult
$Res call({
 bool success, String message
});




}
/// @nodoc
class _$RemoteMessage_LaunchResultCopyWithImpl<$Res>
    implements $RemoteMessage_LaunchResultCopyWith<$Res> {
  _$RemoteMessage_LaunchResultCopyWithImpl(this._self, this._then);

  final RemoteMessage_LaunchResult _self;
  final $Res Function(RemoteMessage_LaunchResult) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? success = null,Object? message = null,}) {
  return _then(RemoteMessage_LaunchResult(
success: null == success ? _self.success : success // ignore: cast_nullable_to_non_nullable
as bool,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_InstallMod extends RemoteMessage {
  const RemoteMessage_InstallMod({required this.instanceId, required this.projectId}): super._();
  

 final  String instanceId;
 final  String projectId;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_InstallModCopyWith<RemoteMessage_InstallMod> get copyWith => _$RemoteMessage_InstallModCopyWithImpl<RemoteMessage_InstallMod>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_InstallMod&&(identical(other.instanceId, instanceId) || other.instanceId == instanceId)&&(identical(other.projectId, projectId) || other.projectId == projectId));
}


@override
int get hashCode => Object.hash(runtimeType,instanceId,projectId);

@override
String toString() {
  return 'RemoteMessage.installMod(instanceId: $instanceId, projectId: $projectId)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_InstallModCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_InstallModCopyWith(RemoteMessage_InstallMod value, $Res Function(RemoteMessage_InstallMod) _then) = _$RemoteMessage_InstallModCopyWithImpl;
@useResult
$Res call({
 String instanceId, String projectId
});




}
/// @nodoc
class _$RemoteMessage_InstallModCopyWithImpl<$Res>
    implements $RemoteMessage_InstallModCopyWith<$Res> {
  _$RemoteMessage_InstallModCopyWithImpl(this._self, this._then);

  final RemoteMessage_InstallMod _self;
  final $Res Function(RemoteMessage_InstallMod) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? instanceId = null,Object? projectId = null,}) {
  return _then(RemoteMessage_InstallMod(
instanceId: null == instanceId ? _self.instanceId : instanceId // ignore: cast_nullable_to_non_nullable
as String,projectId: null == projectId ? _self.projectId : projectId // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_InstallResult extends RemoteMessage {
  const RemoteMessage_InstallResult({required this.success, required this.message}): super._();
  

 final  bool success;
 final  String message;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_InstallResultCopyWith<RemoteMessage_InstallResult> get copyWith => _$RemoteMessage_InstallResultCopyWithImpl<RemoteMessage_InstallResult>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_InstallResult&&(identical(other.success, success) || other.success == success)&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode => Object.hash(runtimeType,success,message);

@override
String toString() {
  return 'RemoteMessage.installResult(success: $success, message: $message)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_InstallResultCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_InstallResultCopyWith(RemoteMessage_InstallResult value, $Res Function(RemoteMessage_InstallResult) _then) = _$RemoteMessage_InstallResultCopyWithImpl;
@useResult
$Res call({
 bool success, String message
});




}
/// @nodoc
class _$RemoteMessage_InstallResultCopyWithImpl<$Res>
    implements $RemoteMessage_InstallResultCopyWith<$Res> {
  _$RemoteMessage_InstallResultCopyWithImpl(this._self, this._then);

  final RemoteMessage_InstallResult _self;
  final $Res Function(RemoteMessage_InstallResult) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? success = null,Object? message = null,}) {
  return _then(RemoteMessage_InstallResult(
success: null == success ? _self.success : success // ignore: cast_nullable_to_non_nullable
as bool,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_Ping extends RemoteMessage {
  const RemoteMessage_Ping(): super._();
  






@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Ping);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'RemoteMessage.ping()';
}


}




/// @nodoc


class RemoteMessage_Pong extends RemoteMessage {
  const RemoteMessage_Pong(): super._();
  






@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Pong);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'RemoteMessage.pong()';
}


}




/// @nodoc


class RemoteMessage_Disconnect extends RemoteMessage {
  const RemoteMessage_Disconnect({required this.reason}): super._();
  

 final  String reason;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_DisconnectCopyWith<RemoteMessage_Disconnect> get copyWith => _$RemoteMessage_DisconnectCopyWithImpl<RemoteMessage_Disconnect>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Disconnect&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode => Object.hash(runtimeType,reason);

@override
String toString() {
  return 'RemoteMessage.disconnect(reason: $reason)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_DisconnectCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_DisconnectCopyWith(RemoteMessage_Disconnect value, $Res Function(RemoteMessage_Disconnect) _then) = _$RemoteMessage_DisconnectCopyWithImpl;
@useResult
$Res call({
 String reason
});




}
/// @nodoc
class _$RemoteMessage_DisconnectCopyWithImpl<$Res>
    implements $RemoteMessage_DisconnectCopyWith<$Res> {
  _$RemoteMessage_DisconnectCopyWithImpl(this._self, this._then);

  final RemoteMessage_Disconnect _self;
  final $Res Function(RemoteMessage_Disconnect) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? reason = null,}) {
  return _then(RemoteMessage_Disconnect(
reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_ListServers extends RemoteMessage {
  const RemoteMessage_ListServers(): super._();
  






@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_ListServers);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'RemoteMessage.listServers()';
}


}




/// @nodoc


class RemoteMessage_Servers extends RemoteMessage {
  const RemoteMessage_Servers({required  List<ServerInfo> servers}): _servers = servers,super._();
  

 final  List<ServerInfo> _servers;
 List<ServerInfo> get servers {
  if (_servers is EqualUnmodifiableListView) return _servers;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_servers);
}


/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_ServersCopyWith<RemoteMessage_Servers> get copyWith => _$RemoteMessage_ServersCopyWithImpl<RemoteMessage_Servers>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Servers&&const DeepCollectionEquality().equals(other._servers, _servers));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_servers));

@override
String toString() {
  return 'RemoteMessage.servers(servers: $servers)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_ServersCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_ServersCopyWith(RemoteMessage_Servers value, $Res Function(RemoteMessage_Servers) _then) = _$RemoteMessage_ServersCopyWithImpl;
@useResult
$Res call({
 List<ServerInfo> servers
});




}
/// @nodoc
class _$RemoteMessage_ServersCopyWithImpl<$Res>
    implements $RemoteMessage_ServersCopyWith<$Res> {
  _$RemoteMessage_ServersCopyWithImpl(this._self, this._then);

  final RemoteMessage_Servers _self;
  final $Res Function(RemoteMessage_Servers) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? servers = null,}) {
  return _then(RemoteMessage_Servers(
servers: null == servers ? _self._servers : servers // ignore: cast_nullable_to_non_nullable
as List<ServerInfo>,
  ));
}


}

/// @nodoc


class RemoteMessage_ServerControl extends RemoteMessage {
  const RemoteMessage_ServerControl({required this.serverId, required this.action}): super._();
  

 final  String serverId;
 final  String action;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_ServerControlCopyWith<RemoteMessage_ServerControl> get copyWith => _$RemoteMessage_ServerControlCopyWithImpl<RemoteMessage_ServerControl>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_ServerControl&&(identical(other.serverId, serverId) || other.serverId == serverId)&&(identical(other.action, action) || other.action == action));
}


@override
int get hashCode => Object.hash(runtimeType,serverId,action);

@override
String toString() {
  return 'RemoteMessage.serverControl(serverId: $serverId, action: $action)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_ServerControlCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_ServerControlCopyWith(RemoteMessage_ServerControl value, $Res Function(RemoteMessage_ServerControl) _then) = _$RemoteMessage_ServerControlCopyWithImpl;
@useResult
$Res call({
 String serverId, String action
});




}
/// @nodoc
class _$RemoteMessage_ServerControlCopyWithImpl<$Res>
    implements $RemoteMessage_ServerControlCopyWith<$Res> {
  _$RemoteMessage_ServerControlCopyWithImpl(this._self, this._then);

  final RemoteMessage_ServerControl _self;
  final $Res Function(RemoteMessage_ServerControl) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? serverId = null,Object? action = null,}) {
  return _then(RemoteMessage_ServerControl(
serverId: null == serverId ? _self.serverId : serverId // ignore: cast_nullable_to_non_nullable
as String,action: null == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_ServerControlResult extends RemoteMessage {
  const RemoteMessage_ServerControlResult({required this.success, required this.message}): super._();
  

 final  bool success;
 final  String message;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_ServerControlResultCopyWith<RemoteMessage_ServerControlResult> get copyWith => _$RemoteMessage_ServerControlResultCopyWithImpl<RemoteMessage_ServerControlResult>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_ServerControlResult&&(identical(other.success, success) || other.success == success)&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode => Object.hash(runtimeType,success,message);

@override
String toString() {
  return 'RemoteMessage.serverControlResult(success: $success, message: $message)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_ServerControlResultCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_ServerControlResultCopyWith(RemoteMessage_ServerControlResult value, $Res Function(RemoteMessage_ServerControlResult) _then) = _$RemoteMessage_ServerControlResultCopyWithImpl;
@useResult
$Res call({
 bool success, String message
});




}
/// @nodoc
class _$RemoteMessage_ServerControlResultCopyWithImpl<$Res>
    implements $RemoteMessage_ServerControlResultCopyWith<$Res> {
  _$RemoteMessage_ServerControlResultCopyWithImpl(this._self, this._then);

  final RemoteMessage_ServerControlResult _self;
  final $Res Function(RemoteMessage_ServerControlResult) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? success = null,Object? message = null,}) {
  return _then(RemoteMessage_ServerControlResult(
success: null == success ? _self.success : success // ignore: cast_nullable_to_non_nullable
as bool,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_ConsoleCommand extends RemoteMessage {
  const RemoteMessage_ConsoleCommand({required this.serverId, required this.command}): super._();
  

 final  String serverId;
 final  String command;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_ConsoleCommandCopyWith<RemoteMessage_ConsoleCommand> get copyWith => _$RemoteMessage_ConsoleCommandCopyWithImpl<RemoteMessage_ConsoleCommand>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_ConsoleCommand&&(identical(other.serverId, serverId) || other.serverId == serverId)&&(identical(other.command, command) || other.command == command));
}


@override
int get hashCode => Object.hash(runtimeType,serverId,command);

@override
String toString() {
  return 'RemoteMessage.consoleCommand(serverId: $serverId, command: $command)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_ConsoleCommandCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_ConsoleCommandCopyWith(RemoteMessage_ConsoleCommand value, $Res Function(RemoteMessage_ConsoleCommand) _then) = _$RemoteMessage_ConsoleCommandCopyWithImpl;
@useResult
$Res call({
 String serverId, String command
});




}
/// @nodoc
class _$RemoteMessage_ConsoleCommandCopyWithImpl<$Res>
    implements $RemoteMessage_ConsoleCommandCopyWith<$Res> {
  _$RemoteMessage_ConsoleCommandCopyWithImpl(this._self, this._then);

  final RemoteMessage_ConsoleCommand _self;
  final $Res Function(RemoteMessage_ConsoleCommand) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? serverId = null,Object? command = null,}) {
  return _then(RemoteMessage_ConsoleCommand(
serverId: null == serverId ? _self.serverId : serverId // ignore: cast_nullable_to_non_nullable
as String,command: null == command ? _self.command : command // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_ConsoleOutput extends RemoteMessage {
  const RemoteMessage_ConsoleOutput({required  List<ConsoleLine> lines}): _lines = lines,super._();
  

 final  List<ConsoleLine> _lines;
 List<ConsoleLine> get lines {
  if (_lines is EqualUnmodifiableListView) return _lines;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_lines);
}


/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_ConsoleOutputCopyWith<RemoteMessage_ConsoleOutput> get copyWith => _$RemoteMessage_ConsoleOutputCopyWithImpl<RemoteMessage_ConsoleOutput>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_ConsoleOutput&&const DeepCollectionEquality().equals(other._lines, _lines));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_lines));

@override
String toString() {
  return 'RemoteMessage.consoleOutput(lines: $lines)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_ConsoleOutputCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_ConsoleOutputCopyWith(RemoteMessage_ConsoleOutput value, $Res Function(RemoteMessage_ConsoleOutput) _then) = _$RemoteMessage_ConsoleOutputCopyWithImpl;
@useResult
$Res call({
 List<ConsoleLine> lines
});




}
/// @nodoc
class _$RemoteMessage_ConsoleOutputCopyWithImpl<$Res>
    implements $RemoteMessage_ConsoleOutputCopyWith<$Res> {
  _$RemoteMessage_ConsoleOutputCopyWithImpl(this._self, this._then);

  final RemoteMessage_ConsoleOutput _self;
  final $Res Function(RemoteMessage_ConsoleOutput) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? lines = null,}) {
  return _then(RemoteMessage_ConsoleOutput(
lines: null == lines ? _self._lines : lines // ignore: cast_nullable_to_non_nullable
as List<ConsoleLine>,
  ));
}


}

/// @nodoc


class RemoteMessage_PlayerList extends RemoteMessage {
  const RemoteMessage_PlayerList({required this.serverId}): super._();
  

 final  String serverId;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_PlayerListCopyWith<RemoteMessage_PlayerList> get copyWith => _$RemoteMessage_PlayerListCopyWithImpl<RemoteMessage_PlayerList>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_PlayerList&&(identical(other.serverId, serverId) || other.serverId == serverId));
}


@override
int get hashCode => Object.hash(runtimeType,serverId);

@override
String toString() {
  return 'RemoteMessage.playerList(serverId: $serverId)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_PlayerListCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_PlayerListCopyWith(RemoteMessage_PlayerList value, $Res Function(RemoteMessage_PlayerList) _then) = _$RemoteMessage_PlayerListCopyWithImpl;
@useResult
$Res call({
 String serverId
});




}
/// @nodoc
class _$RemoteMessage_PlayerListCopyWithImpl<$Res>
    implements $RemoteMessage_PlayerListCopyWith<$Res> {
  _$RemoteMessage_PlayerListCopyWithImpl(this._self, this._then);

  final RemoteMessage_PlayerList _self;
  final $Res Function(RemoteMessage_PlayerList) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? serverId = null,}) {
  return _then(RemoteMessage_PlayerList(
serverId: null == serverId ? _self.serverId : serverId // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class RemoteMessage_Players extends RemoteMessage {
  const RemoteMessage_Players({required  List<String> players}): _players = players,super._();
  

 final  List<String> _players;
 List<String> get players {
  if (_players is EqualUnmodifiableListView) return _players;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_players);
}


/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RemoteMessage_PlayersCopyWith<RemoteMessage_Players> get copyWith => _$RemoteMessage_PlayersCopyWithImpl<RemoteMessage_Players>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RemoteMessage_Players&&const DeepCollectionEquality().equals(other._players, _players));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_players));

@override
String toString() {
  return 'RemoteMessage.players(players: $players)';
}


}

/// @nodoc
abstract mixin class $RemoteMessage_PlayersCopyWith<$Res> implements $RemoteMessageCopyWith<$Res> {
  factory $RemoteMessage_PlayersCopyWith(RemoteMessage_Players value, $Res Function(RemoteMessage_Players) _then) = _$RemoteMessage_PlayersCopyWithImpl;
@useResult
$Res call({
 List<String> players
});




}
/// @nodoc
class _$RemoteMessage_PlayersCopyWithImpl<$Res>
    implements $RemoteMessage_PlayersCopyWith<$Res> {
  _$RemoteMessage_PlayersCopyWithImpl(this._self, this._then);

  final RemoteMessage_Players _self;
  final $Res Function(RemoteMessage_Players) _then;

/// Create a copy of RemoteMessage
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? players = null,}) {
  return _then(RemoteMessage_Players(
players: null == players ? _self._players : players // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

// dart format on
