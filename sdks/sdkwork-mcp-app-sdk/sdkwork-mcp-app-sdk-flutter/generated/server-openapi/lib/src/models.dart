Map<String, dynamic>? _sdkworkAsMap(dynamic value) {
  if (value is Map<String, dynamic>) {
    return value;
  }
  if (value is Map) {
    return value.map((key, item) => MapEntry(key.toString(), item));
  }
  return null;
}

List<dynamic>? _sdkworkAsList(dynamic value) {
  return value is List ? value : null;
}

class SdkWorkApiResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkApiResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkApiResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkApiResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkApiResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkApiResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SdkWorkResourceData {
  final Map<String, dynamic> item;

  SdkWorkResourceData({
    required this.item
  });

  factory SdkWorkResourceData.fromJson(Map<String, dynamic> json) {
    return SdkWorkResourceData(
      item: (() {
        final map = _sdkworkAsMap(json['item']);
        if (map == null) {
          throw FormatException('SdkWorkResourceData.item is required');
        }
        return map;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'item': item,
    };
  }
}

class SdkWorkPageData {
  final List<Map<String, dynamic>> items;
  final PageInfo pageInfo;

  SdkWorkPageData({
    required this.items,
    required this.pageInfo
  });

  factory SdkWorkPageData.fromJson(Map<String, dynamic> json) {
    return SdkWorkPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SdkWorkPageData.items is required');
        }
        return list
            .map((item) => _sdkworkAsMap(item))
            .whereType<Map<String, dynamic>>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SdkWorkPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SdkWorkCommandData {
  final bool accepted;
  final String? resourceId;
  final String? status;

  SdkWorkCommandData({
    required this.accepted,
    this.resourceId,
    this.status
  });

  factory SdkWorkCommandData.fromJson(Map<String, dynamic> json) {
    return SdkWorkCommandData(
      accepted: (() {
        final value = json['accepted'];
        if (value is! bool) {
          throw FormatException('SdkWorkCommandData.accepted is required');
        }
        return value;
      })(),
      resourceId: json['resourceId']?.toString(),
      status: json['status']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'accepted': accepted,
      'resourceId': resourceId,
      'status': status,
    };
  }
}

class PageInfo {
  final String mode;
  final int? page;
  final int? pageSize;
  final String? totalItems;
  final int? totalPages;
  final String? nextCursor;
  final bool? hasMore;

  PageInfo({
    required this.mode,
    this.page,
    this.pageSize,
    this.totalItems,
    this.totalPages,
    this.nextCursor,
    this.hasMore
  });

  factory PageInfo.fromJson(Map<String, dynamic> json) {
    return PageInfo(
      mode: (() {
        final value = json['mode']?.toString();
        if (value == null) {
          throw FormatException('PageInfo.mode is required');
        }
        return value;
      })(),
      page: json['page'] is int ? json['page'] : null,
      pageSize: json['pageSize'] is int ? json['pageSize'] : null,
      totalItems: json['totalItems']?.toString(),
      totalPages: json['totalPages'] is int ? json['totalPages'] : null,
      nextCursor: json['nextCursor']?.toString(),
      hasMore: json['hasMore'] is bool ? json['hasMore'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'mode': mode,
      'page': page,
      'pageSize': pageSize,
      'totalItems': totalItems,
      'totalPages': totalPages,
      'nextCursor': nextCursor,
      'hasMore': hasMore,
    };
  }
}

class ProblemDetail {
  final String type;
  final String title;
  final int status;
  final String? detail;
  final String? instance;
  final int code;
  final String traceId;
  final String? i18nKey;
  final String? locale;
  final List<FieldError>? errors;

  ProblemDetail({
    required this.type,
    required this.title,
    required this.status,
    this.detail,
    this.instance,
    required this.code,
    required this.traceId,
    this.i18nKey,
    this.locale,
    this.errors
  });

  factory ProblemDetail.fromJson(Map<String, dynamic> json) {
    return ProblemDetail(
      type: (() {
        final value = json['type']?.toString();
        if (value == null) {
          throw FormatException('ProblemDetail.type is required');
        }
        return value;
      })(),
      title: (() {
        final value = json['title']?.toString();
        if (value == null) {
          throw FormatException('ProblemDetail.title is required');
        }
        return value;
      })(),
      status: (() {
        final value = json['status'];
        if (value is! int) {
          throw FormatException('ProblemDetail.status is required');
        }
        return value;
      })(),
      detail: json['detail']?.toString(),
      instance: json['instance']?.toString(),
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('ProblemDetail.code is required');
        }
        return value;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('ProblemDetail.traceId is required');
        }
        return value;
      })(),
      i18nKey: json['i18nKey']?.toString(),
      locale: json['locale']?.toString(),
      errors: (() {
        final list = _sdkworkAsList(json['errors']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : FieldError.fromJson(map);
      })())
            .whereType<FieldError>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'type': type,
      'title': title,
      'status': status,
      'detail': detail,
      'instance': instance,
      'code': code,
      'traceId': traceId,
      'i18nKey': i18nKey,
      'locale': locale,
      'errors': errors?.map((item) => item.toJson()).toList(),
    };
  }
}

class FieldError {
  final String field;
  final String message;
  final int? code;
  final String? i18nKey;
  final Map<String, dynamic>? params;

  FieldError({
    required this.field,
    required this.message,
    this.code,
    this.i18nKey,
    this.params
  });

  factory FieldError.fromJson(Map<String, dynamic> json) {
    return FieldError(
      field: (() {
        final value = json['field']?.toString();
        if (value == null) {
          throw FormatException('FieldError.field is required');
        }
        return value;
      })(),
      message: (() {
        final value = json['message']?.toString();
        if (value == null) {
          throw FormatException('FieldError.message is required');
        }
        return value;
      })(),
      code: json['code'] is int ? json['code'] : null,
      i18nKey: json['i18nKey']?.toString(),
      params: (() {
        final map = _sdkworkAsMap(json['params']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'field': field,
      'message': message,
      'code': code,
      'i18nKey': i18nKey,
      'params': params?.map((key, item) => MapEntry(key, item)),
    };
  }
}

class SdkWorkResourceResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkResourceResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkResourceResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkResourceResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkResourceResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkResourceResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SdkWorkListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkListResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SdkWorkCommandResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkCommandResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkCommandResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkCommandResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkCommandResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkCommandResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpServerCategoryRecord {
  final String id;
  final String uuid;
  final String categoryCode;
  final String name;
  final String? description;
  final String? parentId;
  final int? sortOrder;
  final String? iconRef;
  final List<String>? tags;
  final Map<String, String>? attributes;
  final String lifecycleStatus;

  McpServerCategoryRecord({
    required this.id,
    required this.uuid,
    required this.categoryCode,
    required this.name,
    this.description,
    this.parentId,
    this.sortOrder,
    this.iconRef,
    this.tags,
    this.attributes,
    required this.lifecycleStatus
  });

  factory McpServerCategoryRecord.fromJson(Map<String, dynamic> json) {
    return McpServerCategoryRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpServerCategoryRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpServerCategoryRecord.uuid is required');
        }
        return value;
      })(),
      categoryCode: (() {
        final value = json['category_code']?.toString();
        if (value == null) {
          throw FormatException('McpServerCategoryRecord.category_code is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('McpServerCategoryRecord.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      parentId: json['parent_id']?.toString(),
      sortOrder: json['sort_order'] is int ? json['sort_order'] : null,
      iconRef: json['icon_ref']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      attributes: (() {
        final map = _sdkworkAsMap(json['attributes']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpServerCategoryRecord.lifecycle_status is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'category_code': categoryCode,
      'name': name,
      'description': description,
      'parent_id': parentId,
      'sort_order': sortOrder,
      'icon_ref': iconRef,
      'tags': tags?.map((item) => item).toList(),
      'attributes': attributes?.map((key, item) => MapEntry(key, item)),
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class McpServerRecord {
  final String id;
  final String uuid;
  final String serverKey;
  final String name;
  final String? description;
  final String? categoryId;
  final String? categoryCode;
  final String transport;
  final String visibility;
  final String dataScope;
  final String healthStatus;
  final String lifecycleStatus;
  final List<String>? tags;
  final List<String> allowedRoleCodes;
  final String? iconRef;
  final String? coverRef;
  final List<String>? screenshotRefs;

  McpServerRecord({
    required this.id,
    required this.uuid,
    required this.serverKey,
    required this.name,
    this.description,
    this.categoryId,
    this.categoryCode,
    required this.transport,
    required this.visibility,
    required this.dataScope,
    required this.healthStatus,
    required this.lifecycleStatus,
    this.tags,
    required this.allowedRoleCodes,
    this.iconRef,
    this.coverRef,
    this.screenshotRefs
  });

  factory McpServerRecord.fromJson(Map<String, dynamic> json) {
    return McpServerRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.uuid is required');
        }
        return value;
      })(),
      serverKey: (() {
        final value = json['server_key']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.server_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      categoryId: json['category_id']?.toString(),
      categoryCode: json['category_code']?.toString(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.transport is required');
        }
        return value;
      })(),
      visibility: (() {
        final value = json['visibility']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.visibility is required');
        }
        return value;
      })(),
      dataScope: (() {
        final value = json['data_scope']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.data_scope is required');
        }
        return value;
      })(),
      healthStatus: (() {
        final value = json['health_status']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.health_status is required');
        }
        return value;
      })(),
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpServerRecord.lifecycle_status is required');
        }
        return value;
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowed_role_codes']);
        if (list == null) {
          throw FormatException('McpServerRecord.allowed_role_codes is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      iconRef: json['icon_ref']?.toString(),
      coverRef: json['cover_ref']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshot_refs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'server_key': serverKey,
      'name': name,
      'description': description,
      'category_id': categoryId,
      'category_code': categoryCode,
      'transport': transport,
      'visibility': visibility,
      'data_scope': dataScope,
      'health_status': healthStatus,
      'lifecycle_status': lifecycleStatus,
      'tags': tags?.map((item) => item).toList(),
      'allowed_role_codes': allowedRoleCodes.map((item) => item).toList(),
      'icon_ref': iconRef,
      'cover_ref': coverRef,
      'screenshot_refs': screenshotRefs?.map((item) => item).toList(),
    };
  }
}

class McpConnectorRecord {
  final String id;
  final String uuid;
  final String serverId;
  final String connectorKey;
  final String transport;
  final String publishStatus;
  final String lifecycleStatus;
  final String? endpointUrl;

  McpConnectorRecord({
    required this.id,
    required this.uuid,
    required this.serverId,
    required this.connectorKey,
    required this.transport,
    required this.publishStatus,
    required this.lifecycleStatus,
    this.endpointUrl
  });

  factory McpConnectorRecord.fromJson(Map<String, dynamic> json) {
    return McpConnectorRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.uuid is required');
        }
        return value;
      })(),
      serverId: (() {
        final value = json['server_id']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.server_id is required');
        }
        return value;
      })(),
      connectorKey: (() {
        final value = json['connector_key']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.connector_key is required');
        }
        return value;
      })(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.transport is required');
        }
        return value;
      })(),
      publishStatus: (() {
        final value = json['publish_status']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.publish_status is required');
        }
        return value;
      })(),
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpConnectorRecord.lifecycle_status is required');
        }
        return value;
      })(),
      endpointUrl: json['endpoint_url']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'server_id': serverId,
      'connector_key': connectorKey,
      'transport': transport,
      'publish_status': publishStatus,
      'lifecycle_status': lifecycleStatus,
      'endpoint_url': endpointUrl,
    };
  }
}

class McpToolRecord {
  final String id;
  final String uuid;
  final String serverId;
  final String connectorId;
  final String toolKey;
  final String name;
  final String? description;
  final bool enabled;
  final String lifecycleStatus;
  final String? riskLevel;
  final bool? requiresApproval;

  McpToolRecord({
    required this.id,
    required this.uuid,
    required this.serverId,
    required this.connectorId,
    required this.toolKey,
    required this.name,
    this.description,
    required this.enabled,
    required this.lifecycleStatus,
    this.riskLevel,
    this.requiresApproval
  });

  factory McpToolRecord.fromJson(Map<String, dynamic> json) {
    return McpToolRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.uuid is required');
        }
        return value;
      })(),
      serverId: (() {
        final value = json['server_id']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.server_id is required');
        }
        return value;
      })(),
      connectorId: (() {
        final value = json['connector_id']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.connector_id is required');
        }
        return value;
      })(),
      toolKey: (() {
        final value = json['tool_key']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.tool_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      enabled: (() {
        final value = json['enabled'];
        if (value is! bool) {
          throw FormatException('McpToolRecord.enabled is required');
        }
        return value;
      })(),
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpToolRecord.lifecycle_status is required');
        }
        return value;
      })(),
      riskLevel: json['risk_level']?.toString(),
      requiresApproval: json['requires_approval'] is bool ? json['requires_approval'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'server_id': serverId,
      'connector_id': connectorId,
      'tool_key': toolKey,
      'name': name,
      'description': description,
      'enabled': enabled,
      'lifecycle_status': lifecycleStatus,
      'risk_level': riskLevel,
      'requires_approval': requiresApproval,
    };
  }
}

class McpResourceRecord {
  final String id;
  final String uuid;
  final String serverId;
  final String connectorId;
  final String resourceKey;
  final String uri;
  final String name;
  final bool enabled;
  final String lifecycleStatus;

  McpResourceRecord({
    required this.id,
    required this.uuid,
    required this.serverId,
    required this.connectorId,
    required this.resourceKey,
    required this.uri,
    required this.name,
    required this.enabled,
    required this.lifecycleStatus
  });

  factory McpResourceRecord.fromJson(Map<String, dynamic> json) {
    return McpResourceRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.uuid is required');
        }
        return value;
      })(),
      serverId: (() {
        final value = json['server_id']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.server_id is required');
        }
        return value;
      })(),
      connectorId: (() {
        final value = json['connector_id']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.connector_id is required');
        }
        return value;
      })(),
      resourceKey: (() {
        final value = json['resource_key']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.resource_key is required');
        }
        return value;
      })(),
      uri: (() {
        final value = json['uri']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.uri is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.name is required');
        }
        return value;
      })(),
      enabled: (() {
        final value = json['enabled'];
        if (value is! bool) {
          throw FormatException('McpResourceRecord.enabled is required');
        }
        return value;
      })(),
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpResourceRecord.lifecycle_status is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'server_id': serverId,
      'connector_id': connectorId,
      'resource_key': resourceKey,
      'uri': uri,
      'name': name,
      'enabled': enabled,
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class McpPromptRecord {
  final String id;
  final String uuid;
  final String serverId;
  final String connectorId;
  final String promptKey;
  final String name;
  final bool enabled;
  final String lifecycleStatus;

  McpPromptRecord({
    required this.id,
    required this.uuid,
    required this.serverId,
    required this.connectorId,
    required this.promptKey,
    required this.name,
    required this.enabled,
    required this.lifecycleStatus
  });

  factory McpPromptRecord.fromJson(Map<String, dynamic> json) {
    return McpPromptRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.uuid is required');
        }
        return value;
      })(),
      serverId: (() {
        final value = json['server_id']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.server_id is required');
        }
        return value;
      })(),
      connectorId: (() {
        final value = json['connector_id']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.connector_id is required');
        }
        return value;
      })(),
      promptKey: (() {
        final value = json['prompt_key']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.prompt_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.name is required');
        }
        return value;
      })(),
      enabled: (() {
        final value = json['enabled'];
        if (value is! bool) {
          throw FormatException('McpPromptRecord.enabled is required');
        }
        return value;
      })(),
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpPromptRecord.lifecycle_status is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'server_id': serverId,
      'connector_id': connectorId,
      'prompt_key': promptKey,
      'name': name,
      'enabled': enabled,
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class McpCatalogEntryRecord {
  final String id;
  final String uuid;
  final String? tenantId;
  final String? organizationId;
  final String entryKey;
  final String name;
  final String? vendor;
  final String? categoryCode;
  final String? categoryName;
  final String? iconRef;
  final String? homepage;
  final String? summary;
  final String? description;
  final List<String>? tags;
  final Map<String, dynamic>? auth;
  final List<Map<String, dynamic>>? promptVariables;
  final bool? featured;
  final bool published;
  final int? sortOrder;
  final String lifecycleStatus;
  final String? version;
  final String? createdAt;
  final String? updatedAt;
  final String? createdBy;
  final String? updatedBy;
  final List<McpCatalogServerRecord> servers;
  final List<McpCatalogPromptRecord> prompts;

  McpCatalogEntryRecord({
    required this.id,
    required this.uuid,
    this.tenantId,
    this.organizationId,
    required this.entryKey,
    required this.name,
    this.vendor,
    this.categoryCode,
    this.categoryName,
    this.iconRef,
    this.homepage,
    this.summary,
    this.description,
    this.tags,
    this.auth,
    this.promptVariables,
    this.featured,
    required this.published,
    this.sortOrder,
    required this.lifecycleStatus,
    this.version,
    this.createdAt,
    this.updatedAt,
    this.createdBy,
    this.updatedBy,
    required this.servers,
    required this.prompts
  });

  factory McpCatalogEntryRecord.fromJson(Map<String, dynamic> json) {
    return McpCatalogEntryRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogEntryRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogEntryRecord.uuid is required');
        }
        return value;
      })(),
      tenantId: json['tenant_id']?.toString(),
      organizationId: json['organization_id']?.toString(),
      entryKey: (() {
        final value = json['entry_key']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogEntryRecord.entry_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogEntryRecord.name is required');
        }
        return value;
      })(),
      vendor: json['vendor']?.toString(),
      categoryCode: json['category_code']?.toString(),
      categoryName: json['category_name']?.toString(),
      iconRef: json['icon_ref']?.toString(),
      homepage: json['homepage']?.toString(),
      summary: json['summary']?.toString(),
      description: json['description']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      auth: _sdkworkAsMap(json['auth']),
      promptVariables: (() {
        final list = _sdkworkAsList(json['prompt_variables']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => _sdkworkAsMap(item))
            .whereType<Map<String, dynamic>>()
            .toList();
      })(),
      featured: json['featured'] is bool ? json['featured'] : null,
      published: (() {
        final value = json['published'];
        if (value is! bool) {
          throw FormatException('McpCatalogEntryRecord.published is required');
        }
        return value;
      })(),
      sortOrder: json['sort_order'] is int ? json['sort_order'] : null,
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogEntryRecord.lifecycle_status is required');
        }
        return value;
      })(),
      version: json['version']?.toString(),
      createdAt: json['created_at']?.toString(),
      updatedAt: json['updated_at']?.toString(),
      createdBy: json['created_by']?.toString(),
      updatedBy: json['updated_by']?.toString(),
      servers: (() {
        final list = _sdkworkAsList(json['servers']);
        if (list == null) {
          throw FormatException('McpCatalogEntryRecord.servers is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : McpCatalogServerRecord.fromJson(map);
      })())
            .whereType<McpCatalogServerRecord>()
            .toList();
      })(),
      prompts: (() {
        final list = _sdkworkAsList(json['prompts']);
        if (list == null) {
          throw FormatException('McpCatalogEntryRecord.prompts is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : McpCatalogPromptRecord.fromJson(map);
      })())
            .whereType<McpCatalogPromptRecord>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'tenant_id': tenantId,
      'organization_id': organizationId,
      'entry_key': entryKey,
      'name': name,
      'vendor': vendor,
      'category_code': categoryCode,
      'category_name': categoryName,
      'icon_ref': iconRef,
      'homepage': homepage,
      'summary': summary,
      'description': description,
      'tags': tags?.map((item) => item).toList(),
      'auth': auth,
      'prompt_variables': promptVariables?.map((item) => item).toList(),
      'featured': featured,
      'published': published,
      'sort_order': sortOrder,
      'lifecycle_status': lifecycleStatus,
      'version': version,
      'created_at': createdAt,
      'updated_at': updatedAt,
      'created_by': createdBy,
      'updated_by': updatedBy,
      'servers': servers.map((item) => item.toJson()).toList(),
      'prompts': prompts.map((item) => item.toJson()).toList(),
    };
  }
}

class McpCatalogServerRecord {
  final String serverKey;
  final String serverName;
  final String? url;
  final String transport;
  final String? command;
  final List<dynamic>? args;
  final Map<String, dynamic> headers;
  final Map<String, dynamic> env;
  final String? oauthResource;
  final String? oauthTokenEnv;
  final Map<String, dynamic> credentialBindings;
  final Map<String, dynamic> headerCredentialBindings;
  final int sortOrder;

  McpCatalogServerRecord({
    required this.serverKey,
    required this.serverName,
    this.url,
    required this.transport,
    this.command,
    this.args,
    required this.headers,
    required this.env,
    this.oauthResource,
    this.oauthTokenEnv,
    required this.credentialBindings,
    required this.headerCredentialBindings,
    required this.sortOrder
  });

  factory McpCatalogServerRecord.fromJson(Map<String, dynamic> json) {
    return McpCatalogServerRecord(
      serverKey: (() {
        final value = json['server_key']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogServerRecord.server_key is required');
        }
        return value;
      })(),
      serverName: (() {
        final value = json['server_name']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogServerRecord.server_name is required');
        }
        return value;
      })(),
      url: json['url']?.toString(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogServerRecord.transport is required');
        }
        return value;
      })(),
      command: json['command']?.toString(),
      args: (() {
        final list = _sdkworkAsList(json['args']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item)
            .whereType<dynamic>()
            .toList();
      })(),
      headers: (() {
        final map = _sdkworkAsMap(json['headers']);
        if (map == null) {
          throw FormatException('McpCatalogServerRecord.headers is required');
        }
        return map;
      })(),
      env: (() {
        final map = _sdkworkAsMap(json['env']);
        if (map == null) {
          throw FormatException('McpCatalogServerRecord.env is required');
        }
        return map;
      })(),
      oauthResource: json['oauth_resource']?.toString(),
      oauthTokenEnv: json['oauth_token_env']?.toString(),
      credentialBindings: (() {
        final map = _sdkworkAsMap(json['credential_bindings']);
        if (map == null) {
          throw FormatException('McpCatalogServerRecord.credential_bindings is required');
        }
        return map;
      })(),
      headerCredentialBindings: (() {
        final map = _sdkworkAsMap(json['header_credential_bindings']);
        if (map == null) {
          throw FormatException('McpCatalogServerRecord.header_credential_bindings is required');
        }
        return map;
      })(),
      sortOrder: (() {
        final value = json['sort_order'];
        if (value is! int) {
          throw FormatException('McpCatalogServerRecord.sort_order is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'server_key': serverKey,
      'server_name': serverName,
      'url': url,
      'transport': transport,
      'command': command,
      'args': args?.map((item) => item).toList(),
      'headers': headers,
      'env': env,
      'oauth_resource': oauthResource,
      'oauth_token_env': oauthTokenEnv,
      'credential_bindings': credentialBindings,
      'header_credential_bindings': headerCredentialBindings,
      'sort_order': sortOrder,
    };
  }
}

class McpCatalogPromptRecord {
  final String promptKey;
  final String? serverKey;
  final String title;
  final String text;
  final int sortOrder;

  McpCatalogPromptRecord({
    required this.promptKey,
    this.serverKey,
    required this.title,
    required this.text,
    required this.sortOrder
  });

  factory McpCatalogPromptRecord.fromJson(Map<String, dynamic> json) {
    return McpCatalogPromptRecord(
      promptKey: (() {
        final value = json['prompt_key']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogPromptRecord.prompt_key is required');
        }
        return value;
      })(),
      serverKey: json['server_key']?.toString(),
      title: (() {
        final value = json['title']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogPromptRecord.title is required');
        }
        return value;
      })(),
      text: (() {
        final value = json['text']?.toString();
        if (value == null) {
          throw FormatException('McpCatalogPromptRecord.text is required');
        }
        return value;
      })(),
      sortOrder: (() {
        final value = json['sort_order'];
        if (value is! int) {
          throw FormatException('McpCatalogPromptRecord.sort_order is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'prompt_key': promptKey,
      'server_key': serverKey,
      'title': title,
      'text': text,
      'sort_order': sortOrder,
    };
  }
}

class McpInvocationRecord {
  final String id;
  final String uuid;
  final String serverId;
  final String invocationKind;
  final String targetKey;
  final String? requestId;
  final String? traceId;
  final String? idempotencyKey;
  final String status;
  final String invokedAt;

  McpInvocationRecord({
    required this.id,
    required this.uuid,
    required this.serverId,
    required this.invocationKind,
    required this.targetKey,
    this.requestId,
    this.traceId,
    this.idempotencyKey,
    required this.status,
    required this.invokedAt
  });

  factory McpInvocationRecord.fromJson(Map<String, dynamic> json) {
    return McpInvocationRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.uuid is required');
        }
        return value;
      })(),
      serverId: (() {
        final value = json['server_id']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.server_id is required');
        }
        return value;
      })(),
      invocationKind: (() {
        final value = json['invocation_kind']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.invocation_kind is required');
        }
        return value;
      })(),
      targetKey: (() {
        final value = json['target_key']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.target_key is required');
        }
        return value;
      })(),
      requestId: json['request_id']?.toString(),
      traceId: json['trace_id']?.toString(),
      idempotencyKey: json['idempotency_key']?.toString(),
      status: (() {
        final value = json['status']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.status is required');
        }
        return value;
      })(),
      invokedAt: (() {
        final value = json['invoked_at']?.toString();
        if (value == null) {
          throw FormatException('McpInvocationRecord.invoked_at is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'server_id': serverId,
      'invocation_kind': invocationKind,
      'target_key': targetKey,
      'request_id': requestId,
      'trace_id': traceId,
      'idempotency_key': idempotencyKey,
      'status': status,
      'invoked_at': invokedAt,
    };
  }
}

class AppendMcpInvocationCommand {
  final String serverId;
  final String? connectorId;
  final String invocationKind;
  final String targetKey;
  final String? requestId;
  final String? traceId;
  final String? idempotencyKey;
  final String? requestJson;
  final String? responseJson;
  final String? status;
  final String? errorMessage;
  final int? durationMs;

  AppendMcpInvocationCommand({
    required this.serverId,
    this.connectorId,
    required this.invocationKind,
    required this.targetKey,
    this.requestId,
    this.traceId,
    this.idempotencyKey,
    this.requestJson,
    this.responseJson,
    this.status,
    this.errorMessage,
    this.durationMs
  });

  factory AppendMcpInvocationCommand.fromJson(Map<String, dynamic> json) {
    return AppendMcpInvocationCommand(
      serverId: (() {
        final value = json['server_id']?.toString();
        if (value == null) {
          throw FormatException('AppendMcpInvocationCommand.server_id is required');
        }
        return value;
      })(),
      connectorId: json['connector_id']?.toString(),
      invocationKind: (() {
        final value = json['invocation_kind']?.toString();
        if (value == null) {
          throw FormatException('AppendMcpInvocationCommand.invocation_kind is required');
        }
        return value;
      })(),
      targetKey: (() {
        final value = json['target_key']?.toString();
        if (value == null) {
          throw FormatException('AppendMcpInvocationCommand.target_key is required');
        }
        return value;
      })(),
      requestId: json['request_id']?.toString(),
      traceId: json['trace_id']?.toString(),
      idempotencyKey: json['idempotency_key']?.toString(),
      requestJson: json['request_json']?.toString(),
      responseJson: json['response_json']?.toString(),
      status: json['status']?.toString(),
      errorMessage: json['error_message']?.toString(),
      durationMs: json['duration_ms'] is int ? json['duration_ms'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'server_id': serverId,
      'connector_id': connectorId,
      'invocation_kind': invocationKind,
      'target_key': targetKey,
      'request_id': requestId,
      'trace_id': traceId,
      'idempotency_key': idempotencyKey,
      'request_json': requestJson,
      'response_json': responseJson,
      'status': status,
      'error_message': errorMessage,
      'duration_ms': durationMs,
    };
  }
}

class CreateMcpServerCommand {
  final String serverKey;
  final String name;
  final String? description;
  final String transport;
  final String? visibility;
  final String? categoryId;
  final String? categoryCode;
  final List<String>? tags;
  final List<String>? allowedRoleCodes;
  final String? iconRef;
  final String? coverRef;
  final List<String>? screenshotRefs;

  CreateMcpServerCommand({
    required this.serverKey,
    required this.name,
    this.description,
    required this.transport,
    this.visibility,
    this.categoryId,
    this.categoryCode,
    this.tags,
    this.allowedRoleCodes,
    this.iconRef,
    this.coverRef,
    this.screenshotRefs
  });

  factory CreateMcpServerCommand.fromJson(Map<String, dynamic> json) {
    return CreateMcpServerCommand(
      serverKey: (() {
        final value = json['server_key']?.toString();
        if (value == null) {
          throw FormatException('CreateMcpServerCommand.server_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('CreateMcpServerCommand.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('CreateMcpServerCommand.transport is required');
        }
        return value;
      })(),
      visibility: json['visibility']?.toString(),
      categoryId: json['category_id']?.toString(),
      categoryCode: json['category_code']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowed_role_codes']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      iconRef: json['icon_ref']?.toString(),
      coverRef: json['cover_ref']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshot_refs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'server_key': serverKey,
      'name': name,
      'description': description,
      'transport': transport,
      'visibility': visibility,
      'category_id': categoryId,
      'category_code': categoryCode,
      'tags': tags?.map((item) => item).toList(),
      'allowed_role_codes': allowedRoleCodes?.map((item) => item).toList(),
      'icon_ref': iconRef,
      'cover_ref': coverRef,
      'screenshot_refs': screenshotRefs?.map((item) => item).toList(),
    };
  }
}

class UpdateMcpServerCommand {
  final String? name;
  final String? description;
  final String? transport;
  final String? visibility;
  final String? categoryId;
  final String? categoryCode;
  final List<String>? tags;
  final List<String>? allowedRoleCodes;
  final String? iconRef;
  final String? coverRef;
  final List<String>? screenshotRefs;
  final String? lifecycleStatus;

  UpdateMcpServerCommand({
    this.name,
    this.description,
    this.transport,
    this.visibility,
    this.categoryId,
    this.categoryCode,
    this.tags,
    this.allowedRoleCodes,
    this.iconRef,
    this.coverRef,
    this.screenshotRefs,
    this.lifecycleStatus
  });

  factory UpdateMcpServerCommand.fromJson(Map<String, dynamic> json) {
    return UpdateMcpServerCommand(
      name: json['name']?.toString(),
      description: json['description']?.toString(),
      transport: json['transport']?.toString(),
      visibility: json['visibility']?.toString(),
      categoryId: json['category_id']?.toString(),
      categoryCode: json['category_code']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowed_role_codes']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      iconRef: json['icon_ref']?.toString(),
      coverRef: json['cover_ref']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshot_refs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      lifecycleStatus: json['lifecycle_status']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'name': name,
      'description': description,
      'transport': transport,
      'visibility': visibility,
      'category_id': categoryId,
      'category_code': categoryCode,
      'tags': tags?.map((item) => item).toList(),
      'allowed_role_codes': allowedRoleCodes?.map((item) => item).toList(),
      'icon_ref': iconRef,
      'cover_ref': coverRef,
      'screenshot_refs': screenshotRefs?.map((item) => item).toList(),
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class UpsertMcpServerCategoryCommand {
  final String categoryCode;
  final String name;
  final String? description;
  final String? parentId;
  final int? sortOrder;
  final String? iconRef;
  final List<String>? tags;
  final Map<String, String>? attributes;
  final String? lifecycleStatus;

  UpsertMcpServerCategoryCommand({
    required this.categoryCode,
    required this.name,
    this.description,
    this.parentId,
    this.sortOrder,
    this.iconRef,
    this.tags,
    this.attributes,
    this.lifecycleStatus
  });

  factory UpsertMcpServerCategoryCommand.fromJson(Map<String, dynamic> json) {
    return UpsertMcpServerCategoryCommand(
      categoryCode: (() {
        final value = json['category_code']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpServerCategoryCommand.category_code is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpServerCategoryCommand.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      parentId: json['parent_id']?.toString(),
      sortOrder: json['sort_order'] is int ? json['sort_order'] : null,
      iconRef: json['icon_ref']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      attributes: (() {
        final map = _sdkworkAsMap(json['attributes']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      lifecycleStatus: json['lifecycle_status']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'category_code': categoryCode,
      'name': name,
      'description': description,
      'parent_id': parentId,
      'sort_order': sortOrder,
      'icon_ref': iconRef,
      'tags': tags?.map((item) => item).toList(),
      'attributes': attributes?.map((key, item) => MapEntry(key, item)),
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class UpdateMcpServerCategoryCommand {
  final String? name;
  final String? description;
  final String? parentId;
  final int? sortOrder;
  final String? iconRef;
  final List<String>? tags;
  final Map<String, String>? attributes;
  final String? lifecycleStatus;

  UpdateMcpServerCategoryCommand({
    this.name,
    this.description,
    this.parentId,
    this.sortOrder,
    this.iconRef,
    this.tags,
    this.attributes,
    this.lifecycleStatus
  });

  factory UpdateMcpServerCategoryCommand.fromJson(Map<String, dynamic> json) {
    return UpdateMcpServerCategoryCommand(
      name: json['name']?.toString(),
      description: json['description']?.toString(),
      parentId: json['parent_id']?.toString(),
      sortOrder: json['sort_order'] is int ? json['sort_order'] : null,
      iconRef: json['icon_ref']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      attributes: (() {
        final map = _sdkworkAsMap(json['attributes']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      lifecycleStatus: json['lifecycle_status']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'name': name,
      'description': description,
      'parent_id': parentId,
      'sort_order': sortOrder,
      'icon_ref': iconRef,
      'tags': tags?.map((item) => item).toList(),
      'attributes': attributes?.map((key, item) => MapEntry(key, item)),
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class MoveMcpServerCategoryCommand {
  final String direction;

  MoveMcpServerCategoryCommand({
    required this.direction
  });

  factory MoveMcpServerCategoryCommand.fromJson(Map<String, dynamic> json) {
    return MoveMcpServerCategoryCommand(
      direction: (() {
        final value = json['direction']?.toString();
        if (value == null) {
          throw FormatException('MoveMcpServerCategoryCommand.direction is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'direction': direction,
    };
  }
}

class SetMcpServersStatusCommand {
  final String lifecycleStatus;
  final String? categoryCode;

  SetMcpServersStatusCommand({
    required this.lifecycleStatus,
    this.categoryCode
  });

  factory SetMcpServersStatusCommand.fromJson(Map<String, dynamic> json) {
    return SetMcpServersStatusCommand(
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('SetMcpServersStatusCommand.lifecycle_status is required');
        }
        return value;
      })(),
      categoryCode: json['category_code']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'lifecycle_status': lifecycleStatus,
      'category_code': categoryCode,
    };
  }
}

class SetMcpCategoriesStatusCommand {
  final String lifecycleStatus;

  SetMcpCategoriesStatusCommand({
    required this.lifecycleStatus
  });

  factory SetMcpCategoriesStatusCommand.fromJson(Map<String, dynamic> json) {
    return SetMcpCategoriesStatusCommand(
      lifecycleStatus: (() {
        final value = json['lifecycle_status']?.toString();
        if (value == null) {
          throw FormatException('SetMcpCategoriesStatusCommand.lifecycle_status is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class McpBulkSetStatusResult {
  final int updatedCount;
  final String sourceStatus;
  final String targetStatus;

  McpBulkSetStatusResult({
    required this.updatedCount,
    required this.sourceStatus,
    required this.targetStatus
  });

  factory McpBulkSetStatusResult.fromJson(Map<String, dynamic> json) {
    return McpBulkSetStatusResult(
      updatedCount: (() {
        final value = json['updated_count'];
        if (value is! int) {
          throw FormatException('McpBulkSetStatusResult.updated_count is required');
        }
        return value;
      })(),
      sourceStatus: (() {
        final value = json['source_status']?.toString();
        if (value == null) {
          throw FormatException('McpBulkSetStatusResult.source_status is required');
        }
        return value;
      })(),
      targetStatus: (() {
        final value = json['target_status']?.toString();
        if (value == null) {
          throw FormatException('McpBulkSetStatusResult.target_status is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'updated_count': updatedCount,
      'source_status': sourceStatus,
      'target_status': targetStatus,
    };
  }
}

class UpsertMcpConnectorCommand {
  final String connectorKey;
  final String transport;
  final String? endpointUrl;
  final String? commandRef;
  final String? argsJson;
  final String? envSchemaJson;
  final String? authType;
  final String? secretRef;
  final int? timeoutMs;
  final String? retryPolicyJson;
  final String? publishStatus;
  final String? lifecycleStatus;

  UpsertMcpConnectorCommand({
    required this.connectorKey,
    required this.transport,
    this.endpointUrl,
    this.commandRef,
    this.argsJson,
    this.envSchemaJson,
    this.authType,
    this.secretRef,
    this.timeoutMs,
    this.retryPolicyJson,
    this.publishStatus,
    this.lifecycleStatus
  });

  factory UpsertMcpConnectorCommand.fromJson(Map<String, dynamic> json) {
    return UpsertMcpConnectorCommand(
      connectorKey: (() {
        final value = json['connector_key']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpConnectorCommand.connector_key is required');
        }
        return value;
      })(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpConnectorCommand.transport is required');
        }
        return value;
      })(),
      endpointUrl: json['endpoint_url']?.toString(),
      commandRef: json['command_ref']?.toString(),
      argsJson: json['args_json']?.toString(),
      envSchemaJson: json['env_schema_json']?.toString(),
      authType: json['auth_type']?.toString(),
      secretRef: json['secret_ref']?.toString(),
      timeoutMs: json['timeout_ms'] is int ? json['timeout_ms'] : null,
      retryPolicyJson: json['retry_policy_json']?.toString(),
      publishStatus: json['publish_status']?.toString(),
      lifecycleStatus: json['lifecycle_status']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'connector_key': connectorKey,
      'transport': transport,
      'endpoint_url': endpointUrl,
      'command_ref': commandRef,
      'args_json': argsJson,
      'env_schema_json': envSchemaJson,
      'auth_type': authType,
      'secret_ref': secretRef,
      'timeout_ms': timeoutMs,
      'retry_policy_json': retryPolicyJson,
      'publish_status': publishStatus,
      'lifecycle_status': lifecycleStatus,
    };
  }
}

class CreateOwnMcpServerCommand {
  final String serverKey;
  final String name;
  final String? description;
  final String transport;
  final String? categoryId;
  final String? categoryCode;
  final List<String>? tags;
  final String? iconRef;
  final String? coverRef;
  final List<String>? screenshotRefs;

  CreateOwnMcpServerCommand({
    required this.serverKey,
    required this.name,
    this.description,
    required this.transport,
    this.categoryId,
    this.categoryCode,
    this.tags,
    this.iconRef,
    this.coverRef,
    this.screenshotRefs
  });

  factory CreateOwnMcpServerCommand.fromJson(Map<String, dynamic> json) {
    return CreateOwnMcpServerCommand(
      serverKey: (() {
        final value = json['server_key']?.toString();
        if (value == null) {
          throw FormatException('CreateOwnMcpServerCommand.server_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('CreateOwnMcpServerCommand.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('CreateOwnMcpServerCommand.transport is required');
        }
        return value;
      })(),
      categoryId: json['category_id']?.toString(),
      categoryCode: json['category_code']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      iconRef: json['icon_ref']?.toString(),
      coverRef: json['cover_ref']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshot_refs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'server_key': serverKey,
      'name': name,
      'description': description,
      'transport': transport,
      'category_id': categoryId,
      'category_code': categoryCode,
      'tags': tags?.map((item) => item).toList(),
      'icon_ref': iconRef,
      'cover_ref': coverRef,
      'screenshot_refs': screenshotRefs?.map((item) => item).toList(),
    };
  }
}

class UpdateOwnMcpServerCommand {
  final String? name;
  final String? description;
  final String? transport;
  final String? categoryId;
  final String? categoryCode;
  final List<String>? tags;
  final String? iconRef;
  final String? coverRef;
  final List<String>? screenshotRefs;

  UpdateOwnMcpServerCommand({
    this.name,
    this.description,
    this.transport,
    this.categoryId,
    this.categoryCode,
    this.tags,
    this.iconRef,
    this.coverRef,
    this.screenshotRefs
  });

  factory UpdateOwnMcpServerCommand.fromJson(Map<String, dynamic> json) {
    return UpdateOwnMcpServerCommand(
      name: json['name']?.toString(),
      description: json['description']?.toString(),
      transport: json['transport']?.toString(),
      categoryId: json['category_id']?.toString(),
      categoryCode: json['category_code']?.toString(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      iconRef: json['icon_ref']?.toString(),
      coverRef: json['cover_ref']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshot_refs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'name': name,
      'description': description,
      'transport': transport,
      'category_id': categoryId,
      'category_code': categoryCode,
      'tags': tags?.map((item) => item).toList(),
      'icon_ref': iconRef,
      'cover_ref': coverRef,
      'screenshot_refs': screenshotRefs?.map((item) => item).toList(),
    };
  }
}

class UpsertOwnMcpConnectorCommand {
  final String connectorKey;
  final String transport;
  final String? endpointUrl;
  final String? commandRef;
  final String? argsJson;
  final String? envSchemaJson;
  final String? authType;
  final String? secretRef;
  final int? timeoutMs;
  final String? retryPolicyJson;

  UpsertOwnMcpConnectorCommand({
    required this.connectorKey,
    required this.transport,
    this.endpointUrl,
    this.commandRef,
    this.argsJson,
    this.envSchemaJson,
    this.authType,
    this.secretRef,
    this.timeoutMs,
    this.retryPolicyJson
  });

  factory UpsertOwnMcpConnectorCommand.fromJson(Map<String, dynamic> json) {
    return UpsertOwnMcpConnectorCommand(
      connectorKey: (() {
        final value = json['connector_key']?.toString();
        if (value == null) {
          throw FormatException('UpsertOwnMcpConnectorCommand.connector_key is required');
        }
        return value;
      })(),
      transport: (() {
        final value = json['transport']?.toString();
        if (value == null) {
          throw FormatException('UpsertOwnMcpConnectorCommand.transport is required');
        }
        return value;
      })(),
      endpointUrl: json['endpoint_url']?.toString(),
      commandRef: json['command_ref']?.toString(),
      argsJson: json['args_json']?.toString(),
      envSchemaJson: json['env_schema_json']?.toString(),
      authType: json['auth_type']?.toString(),
      secretRef: json['secret_ref']?.toString(),
      timeoutMs: json['timeout_ms'] is int ? json['timeout_ms'] : null,
      retryPolicyJson: json['retry_policy_json']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'connector_key': connectorKey,
      'transport': transport,
      'endpoint_url': endpointUrl,
      'command_ref': commandRef,
      'args_json': argsJson,
      'env_schema_json': envSchemaJson,
      'auth_type': authType,
      'secret_ref': secretRef,
      'timeout_ms': timeoutMs,
      'retry_policy_json': retryPolicyJson,
    };
  }
}

class UpsertMcpToolCommand {
  final String connectorId;
  final String toolKey;
  final String name;
  final String? description;
  final String? inputSchemaJson;
  final String? outputSchemaJson;
  final String? riskLevel;
  final bool? requiresApproval;
  final bool? enabled;
  final int? sortWeight;

  UpsertMcpToolCommand({
    required this.connectorId,
    required this.toolKey,
    required this.name,
    this.description,
    this.inputSchemaJson,
    this.outputSchemaJson,
    this.riskLevel,
    this.requiresApproval,
    this.enabled,
    this.sortWeight
  });

  factory UpsertMcpToolCommand.fromJson(Map<String, dynamic> json) {
    return UpsertMcpToolCommand(
      connectorId: (() {
        final value = json['connector_id']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpToolCommand.connector_id is required');
        }
        return value;
      })(),
      toolKey: (() {
        final value = json['tool_key']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpToolCommand.tool_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpToolCommand.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      inputSchemaJson: json['input_schema_json']?.toString(),
      outputSchemaJson: json['output_schema_json']?.toString(),
      riskLevel: json['risk_level']?.toString(),
      requiresApproval: json['requires_approval'] is bool ? json['requires_approval'] : null,
      enabled: json['enabled'] is bool ? json['enabled'] : null,
      sortWeight: json['sort_weight'] is int ? json['sort_weight'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'connector_id': connectorId,
      'tool_key': toolKey,
      'name': name,
      'description': description,
      'input_schema_json': inputSchemaJson,
      'output_schema_json': outputSchemaJson,
      'risk_level': riskLevel,
      'requires_approval': requiresApproval,
      'enabled': enabled,
      'sort_weight': sortWeight,
    };
  }
}

class UpsertMcpResourceCommand {
  final String connectorId;
  final String resourceKey;
  final String uri;
  final String name;
  final String? description;
  final String? mimeType;
  final bool? enabled;

  UpsertMcpResourceCommand({
    required this.connectorId,
    required this.resourceKey,
    required this.uri,
    required this.name,
    this.description,
    this.mimeType,
    this.enabled
  });

  factory UpsertMcpResourceCommand.fromJson(Map<String, dynamic> json) {
    return UpsertMcpResourceCommand(
      connectorId: (() {
        final value = json['connector_id']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpResourceCommand.connector_id is required');
        }
        return value;
      })(),
      resourceKey: (() {
        final value = json['resource_key']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpResourceCommand.resource_key is required');
        }
        return value;
      })(),
      uri: (() {
        final value = json['uri']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpResourceCommand.uri is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpResourceCommand.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      mimeType: json['mime_type']?.toString(),
      enabled: json['enabled'] is bool ? json['enabled'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'connector_id': connectorId,
      'resource_key': resourceKey,
      'uri': uri,
      'name': name,
      'description': description,
      'mime_type': mimeType,
      'enabled': enabled,
    };
  }
}

class UpsertMcpPromptCommand {
  final String connectorId;
  final String promptKey;
  final String name;
  final String? description;
  final String? argumentsSchemaJson;
  final bool? enabled;

  UpsertMcpPromptCommand({
    required this.connectorId,
    required this.promptKey,
    required this.name,
    this.description,
    this.argumentsSchemaJson,
    this.enabled
  });

  factory UpsertMcpPromptCommand.fromJson(Map<String, dynamic> json) {
    return UpsertMcpPromptCommand(
      connectorId: (() {
        final value = json['connector_id']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpPromptCommand.connector_id is required');
        }
        return value;
      })(),
      promptKey: (() {
        final value = json['prompt_key']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpPromptCommand.prompt_key is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('UpsertMcpPromptCommand.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      argumentsSchemaJson: json['arguments_schema_json']?.toString(),
      enabled: json['enabled'] is bool ? json['enabled'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'connector_id': connectorId,
      'prompt_key': promptKey,
      'name': name,
      'description': description,
      'arguments_schema_json': argumentsSchemaJson,
      'enabled': enabled,
    };
  }
}

class FeaturedShelfItemRecord {
  final String itemKey;
  final int sortOrder;
  final bool installWithCollection;
  final String? displayName;
  final String? displayDescription;

  FeaturedShelfItemRecord({
    required this.itemKey,
    required this.sortOrder,
    required this.installWithCollection,
    this.displayName,
    this.displayDescription
  });

  factory FeaturedShelfItemRecord.fromJson(Map<String, dynamic> json) {
    return FeaturedShelfItemRecord(
      itemKey: (() {
        final value = json['itemKey']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfItemRecord.itemKey is required');
        }
        return value;
      })(),
      sortOrder: (() {
        final value = json['sortOrder'];
        if (value is! int) {
          throw FormatException('FeaturedShelfItemRecord.sortOrder is required');
        }
        return value;
      })(),
      installWithCollection: (() {
        final value = json['installWithCollection'];
        if (value is! bool) {
          throw FormatException('FeaturedShelfItemRecord.installWithCollection is required');
        }
        return value;
      })(),
      displayName: json['displayName']?.toString(),
      displayDescription: json['displayDescription']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'itemKey': itemKey,
      'sortOrder': sortOrder,
      'installWithCollection': installWithCollection,
      'displayName': displayName,
      'displayDescription': displayDescription,
    };
  }
}

class FeaturedShelfRecord {
  final String? id;
  final String? uuid;
  final String shelfCode;
  final String scope;
  final String kind;
  final String title;
  final String? description;
  final Map<String, String>? titleLocales;
  final Map<String, String>? descriptionLocales;
  final String? artworkUrl;
  final int sortOrder;
  final List<FeaturedShelfItemRecord> items;

  FeaturedShelfRecord({
    this.id,
    this.uuid,
    required this.shelfCode,
    required this.scope,
    required this.kind,
    required this.title,
    this.description,
    this.titleLocales,
    this.descriptionLocales,
    this.artworkUrl,
    required this.sortOrder,
    required this.items
  });

  factory FeaturedShelfRecord.fromJson(Map<String, dynamic> json) {
    return FeaturedShelfRecord(
      id: json['id']?.toString(),
      uuid: json['uuid']?.toString(),
      shelfCode: (() {
        final value = json['shelfCode']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfRecord.shelfCode is required');
        }
        return value;
      })(),
      scope: (() {
        final value = json['scope']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfRecord.scope is required');
        }
        return value;
      })(),
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfRecord.kind is required');
        }
        return value;
      })(),
      title: (() {
        final value = json['title']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfRecord.title is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      titleLocales: (() {
        final map = _sdkworkAsMap(json['titleLocales']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      descriptionLocales: (() {
        final map = _sdkworkAsMap(json['descriptionLocales']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      artworkUrl: json['artworkUrl']?.toString(),
      sortOrder: (() {
        final value = json['sortOrder'];
        if (value is! int) {
          throw FormatException('FeaturedShelfRecord.sortOrder is required');
        }
        return value;
      })(),
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('FeaturedShelfRecord.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : FeaturedShelfItemRecord.fromJson(map);
      })())
            .whereType<FeaturedShelfItemRecord>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'shelfCode': shelfCode,
      'scope': scope,
      'kind': kind,
      'title': title,
      'description': description,
      'titleLocales': titleLocales?.map((key, item) => MapEntry(key, item)),
      'descriptionLocales': descriptionLocales?.map((key, item) => MapEntry(key, item)),
      'artworkUrl': artworkUrl,
      'sortOrder': sortOrder,
      'items': items.map((item) => item.toJson()).toList(),
    };
  }
}

class FeaturedShelfAdminRecord {
  final String? id;
  final String? uuid;
  final String shelfCode;
  final String scope;
  final String kind;
  final String title;
  final String? description;
  final Map<String, String>? titleLocales;
  final Map<String, String>? descriptionLocales;
  final String? artworkUrl;
  final int? sortOrder;
  final List<FeaturedShelfItemRecord> items;
  final String visibility;
  final List<String> allowedRoleCodes;

  FeaturedShelfAdminRecord({
    this.id,
    this.uuid,
    required this.shelfCode,
    required this.scope,
    required this.kind,
    required this.title,
    this.description,
    this.titleLocales,
    this.descriptionLocales,
    this.artworkUrl,
    this.sortOrder,
    required this.items,
    required this.visibility,
    required this.allowedRoleCodes
  });

  factory FeaturedShelfAdminRecord.fromJson(Map<String, dynamic> json) {
    return FeaturedShelfAdminRecord(
      id: json['id']?.toString(),
      uuid: json['uuid']?.toString(),
      shelfCode: (() {
        final value = json['shelfCode']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfAdminRecord.shelfCode is required');
        }
        return value;
      })(),
      scope: (() {
        final value = json['scope']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfAdminRecord.scope is required');
        }
        return value;
      })(),
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfAdminRecord.kind is required');
        }
        return value;
      })(),
      title: (() {
        final value = json['title']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfAdminRecord.title is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      titleLocales: (() {
        final map = _sdkworkAsMap(json['titleLocales']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      descriptionLocales: (() {
        final map = _sdkworkAsMap(json['descriptionLocales']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      artworkUrl: json['artworkUrl']?.toString(),
      sortOrder: json['sortOrder'] is int ? json['sortOrder'] : null,
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('FeaturedShelfAdminRecord.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : FeaturedShelfItemRecord.fromJson(map);
      })())
            .whereType<FeaturedShelfItemRecord>()
            .toList();
      })(),
      visibility: (() {
        final value = json['visibility']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfAdminRecord.visibility is required');
        }
        return value;
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowedRoleCodes']);
        if (list == null) {
          throw FormatException('FeaturedShelfAdminRecord.allowedRoleCodes is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'shelfCode': shelfCode,
      'scope': scope,
      'kind': kind,
      'title': title,
      'description': description,
      'titleLocales': titleLocales?.map((key, item) => MapEntry(key, item)),
      'descriptionLocales': descriptionLocales?.map((key, item) => MapEntry(key, item)),
      'artworkUrl': artworkUrl,
      'sortOrder': sortOrder,
      'items': items.map((item) => item.toJson()).toList(),
      'visibility': visibility,
      'allowedRoleCodes': allowedRoleCodes.map((item) => item).toList(),
    };
  }
}

class FeaturedShelfMemberCommand {
  final String itemKey;
  final int? sortOrder;
  final bool? installWithCollection;
  final String? displayName;
  final String? displayDescription;

  FeaturedShelfMemberCommand({
    required this.itemKey,
    this.sortOrder,
    this.installWithCollection,
    this.displayName,
    this.displayDescription
  });

  factory FeaturedShelfMemberCommand.fromJson(Map<String, dynamic> json) {
    return FeaturedShelfMemberCommand(
      itemKey: (() {
        final value = json['itemKey']?.toString();
        if (value == null) {
          throw FormatException('FeaturedShelfMemberCommand.itemKey is required');
        }
        return value;
      })(),
      sortOrder: json['sortOrder'] is int ? json['sortOrder'] : null,
      installWithCollection: json['installWithCollection'] is bool ? json['installWithCollection'] : null,
      displayName: json['displayName']?.toString(),
      displayDescription: json['displayDescription']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'itemKey': itemKey,
      'sortOrder': sortOrder,
      'installWithCollection': installWithCollection,
      'displayName': displayName,
      'displayDescription': displayDescription,
    };
  }
}

class UpsertFeaturedShelfCommand {
  final String? scope;
  final String? shelfCode;
  final String kind;
  final String title;
  final String? description;
  final Map<String, String>? titleLocales;
  final Map<String, String>? descriptionLocales;
  final String? artworkUrl;
  final int? sortOrder;
  final String? visibility;
  final List<String>? allowedRoleCodes;
  final List<FeaturedShelfMemberCommand> members;

  UpsertFeaturedShelfCommand({
    this.scope,
    this.shelfCode,
    required this.kind,
    required this.title,
    this.description,
    this.titleLocales,
    this.descriptionLocales,
    this.artworkUrl,
    this.sortOrder,
    this.visibility,
    this.allowedRoleCodes,
    required this.members
  });

  factory UpsertFeaturedShelfCommand.fromJson(Map<String, dynamic> json) {
    return UpsertFeaturedShelfCommand(
      scope: json['scope']?.toString(),
      shelfCode: json['shelfCode']?.toString(),
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('UpsertFeaturedShelfCommand.kind is required');
        }
        return value;
      })(),
      title: (() {
        final value = json['title']?.toString();
        if (value == null) {
          throw FormatException('UpsertFeaturedShelfCommand.title is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      titleLocales: (() {
        final map = _sdkworkAsMap(json['titleLocales']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      descriptionLocales: (() {
        final map = _sdkworkAsMap(json['descriptionLocales']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      artworkUrl: json['artworkUrl']?.toString(),
      sortOrder: json['sortOrder'] is int ? json['sortOrder'] : null,
      visibility: json['visibility']?.toString(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowedRoleCodes']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      members: (() {
        final list = _sdkworkAsList(json['members']);
        if (list == null) {
          throw FormatException('UpsertFeaturedShelfCommand.members is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : FeaturedShelfMemberCommand.fromJson(map);
      })())
            .whereType<FeaturedShelfMemberCommand>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'scope': scope,
      'shelfCode': shelfCode,
      'kind': kind,
      'title': title,
      'description': description,
      'titleLocales': titleLocales?.map((key, item) => MapEntry(key, item)),
      'descriptionLocales': descriptionLocales?.map((key, item) => MapEntry(key, item)),
      'artworkUrl': artworkUrl,
      'sortOrder': sortOrder,
      'visibility': visibility,
      'allowedRoleCodes': allowedRoleCodes?.map((item) => item).toList(),
      'members': members.map((item) => item.toJson()).toList(),
    };
  }
}

class VisibilityPolicyRecord {
  final bool roleRestrictionEnabled;
  final String version;
  final String updatedAt;
  final String updatedBy;

  VisibilityPolicyRecord({
    required this.roleRestrictionEnabled,
    required this.version,
    required this.updatedAt,
    required this.updatedBy
  });

  factory VisibilityPolicyRecord.fromJson(Map<String, dynamic> json) {
    return VisibilityPolicyRecord(
      roleRestrictionEnabled: (() {
        final value = json['role_restriction_enabled'];
        if (value is! bool) {
          throw FormatException('VisibilityPolicyRecord.role_restriction_enabled is required');
        }
        return value;
      })(),
      version: (() {
        final value = json['version']?.toString();
        if (value == null) {
          throw FormatException('VisibilityPolicyRecord.version is required');
        }
        return value;
      })(),
      updatedAt: (() {
        final value = json['updated_at']?.toString();
        if (value == null) {
          throw FormatException('VisibilityPolicyRecord.updated_at is required');
        }
        return value;
      })(),
      updatedBy: (() {
        final value = json['updated_by']?.toString();
        if (value == null) {
          throw FormatException('VisibilityPolicyRecord.updated_by is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'role_restriction_enabled': roleRestrictionEnabled,
      'version': version,
      'updated_at': updatedAt,
      'updated_by': updatedBy,
    };
  }
}

class UpdateVisibilityPolicyCommand {
  final bool roleRestrictionEnabled;
  final String expectedVersion;

  UpdateVisibilityPolicyCommand({
    required this.roleRestrictionEnabled,
    required this.expectedVersion
  });

  factory UpdateVisibilityPolicyCommand.fromJson(Map<String, dynamic> json) {
    return UpdateVisibilityPolicyCommand(
      roleRestrictionEnabled: (() {
        final value = json['role_restriction_enabled'];
        if (value is! bool) {
          throw FormatException('UpdateVisibilityPolicyCommand.role_restriction_enabled is required');
        }
        return value;
      })(),
      expectedVersion: (() {
        final value = json['expected_version']?.toString();
        if (value == null) {
          throw FormatException('UpdateVisibilityPolicyCommand.expected_version is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'role_restriction_enabled': roleRestrictionEnabled,
      'expected_version': expectedVersion,
    };
  }
}

class McpListCategoriesResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListCategoriesResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListCategoriesResponse.fromJson(Map<String, dynamic> json) {
    return McpListCategoriesResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListCategoriesResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListCategoriesResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListCategoriesResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListCatalogEntriesResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListCatalogEntriesResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListCatalogEntriesResponse.fromJson(Map<String, dynamic> json) {
    return McpListCatalogEntriesResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListCatalogEntriesResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListCatalogEntriesResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListCatalogEntriesResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpGetCatalogEntryResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpGetCatalogEntryResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpGetCatalogEntryResponse.fromJson(Map<String, dynamic> json) {
    return McpGetCatalogEntryResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpGetCatalogEntryResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpGetCatalogEntryResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpGetCatalogEntryResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListServersResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListServersResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListServersResponse.fromJson(Map<String, dynamic> json) {
    return McpListServersResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListServersResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListServersResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListServersResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpCreateOwnServerResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpCreateOwnServerResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpCreateOwnServerResponse.fromJson(Map<String, dynamic> json) {
    return McpCreateOwnServerResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpCreateOwnServerResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpCreateOwnServerResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpCreateOwnServerResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListOwnedServersResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListOwnedServersResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListOwnedServersResponse.fromJson(Map<String, dynamic> json) {
    return McpListOwnedServersResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListOwnedServersResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListOwnedServersResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListOwnedServersResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpGetServerResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpGetServerResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpGetServerResponse.fromJson(Map<String, dynamic> json) {
    return McpGetServerResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpGetServerResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpGetServerResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpGetServerResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpUpdateOwnServerResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpUpdateOwnServerResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpUpdateOwnServerResponse.fromJson(Map<String, dynamic> json) {
    return McpUpdateOwnServerResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpUpdateOwnServerResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpUpdateOwnServerResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpUpdateOwnServerResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpDeleteOwnServerResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpDeleteOwnServerResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpDeleteOwnServerResponse.fromJson(Map<String, dynamic> json) {
    return McpDeleteOwnServerResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpDeleteOwnServerResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpDeleteOwnServerResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpDeleteOwnServerResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListToolsResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListToolsResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListToolsResponse.fromJson(Map<String, dynamic> json) {
    return McpListToolsResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListToolsResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListToolsResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListToolsResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpGetToolResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpGetToolResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpGetToolResponse.fromJson(Map<String, dynamic> json) {
    return McpGetToolResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpGetToolResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpGetToolResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpGetToolResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListResourcesResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListResourcesResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListResourcesResponse.fromJson(Map<String, dynamic> json) {
    return McpListResourcesResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListResourcesResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListResourcesResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListResourcesResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpGetResourceResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpGetResourceResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpGetResourceResponse.fromJson(Map<String, dynamic> json) {
    return McpGetResourceResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpGetResourceResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpGetResourceResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpGetResourceResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListPromptsResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListPromptsResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListPromptsResponse.fromJson(Map<String, dynamic> json) {
    return McpListPromptsResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListPromptsResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListPromptsResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListPromptsResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpGetPromptResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpGetPromptResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpGetPromptResponse.fromJson(Map<String, dynamic> json) {
    return McpGetPromptResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpGetPromptResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpGetPromptResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpGetPromptResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpUpsertOwnConnectorResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpUpsertOwnConnectorResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpUpsertOwnConnectorResponse.fromJson(Map<String, dynamic> json) {
    return McpUpsertOwnConnectorResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpUpsertOwnConnectorResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpUpsertOwnConnectorResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpUpsertOwnConnectorResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpDeleteOwnConnectorResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpDeleteOwnConnectorResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpDeleteOwnConnectorResponse.fromJson(Map<String, dynamic> json) {
    return McpDeleteOwnConnectorResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpDeleteOwnConnectorResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpDeleteOwnConnectorResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpDeleteOwnConnectorResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListInvocationsResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListInvocationsResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListInvocationsResponse.fromJson(Map<String, dynamic> json) {
    return McpListInvocationsResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListInvocationsResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListInvocationsResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListInvocationsResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class McpListFeaturedShelvesResponse {
  final int code;
  final dynamic data;
  final String traceId;

  McpListFeaturedShelvesResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory McpListFeaturedShelvesResponse.fromJson(Map<String, dynamic> json) {
    return McpListFeaturedShelvesResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('McpListFeaturedShelvesResponse.code is required');
        }
        return value;
      })(),
      data: (() {
        final map = _sdkworkAsMap(json['data']);
        if (map == null) {
          throw FormatException('McpListFeaturedShelvesResponse.data is required');
        }
        return map;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('McpListFeaturedShelvesResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}
