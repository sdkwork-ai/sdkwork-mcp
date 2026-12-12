import { useEffect, useState } from 'react';

/**
 * Local copy bundle for the MCP administration block.
 *
 * The admin surfaces are mounted by several hosts (the standalone
 * `sdkwork-mcp-pc` app and the Cloud Router console), so the block carries its
 * own English and Chinese copy instead of depending on host-specific
 * translation keys. The language is read from the host document language
 * (`<html lang>`), which both hosts keep in sync with their i18n instance.
 *
 * Wire values are never translated here: `server_key`, `stdio`/`sse`/
 * `streamable_http`, JSON payloads, URLs and ids are identifiers. Only their
 * display labels are localized, which is why the label tables below are keyed
 * by the wire value itself.
 */

/**
 * Wire-value groups whose display labels are localized. Each group is a closed
 * set on the platform contract; values outside the table fall back to the wire
 * value so a newly added enum member still renders instead of throwing.
 */
export type McpAdminLabelGroup =
  | 'transport'
  | 'health'
  | 'lifecycle'
  | 'visibility'
  | 'publishStatus'
  | 'capabilityKind'
  | 'riskLevel'
  | 'featuredKind';

/** Localized label table for one wire-value group. */
type LabelMap = Readonly<Record<string, string | undefined>>;

const LABELS_EN: Readonly<Record<McpAdminLabelGroup, LabelMap>> = {
  transport: {
    stdio: 'Stdio',
    sse: 'SSE',
    http: 'HTTP',
    streamable_http: 'Streamable HTTP',
  },
  health: {
    unknown: 'Unknown',
    healthy: 'Healthy',
    degraded: 'Degraded',
    unhealthy: 'Unhealthy',
  },
  lifecycle: {
    draft: 'Draft',
    active: 'Active',
    disabled: 'Disabled',
    archived: 'Archived',
    deleted: 'Deleted',
  },
  visibility: {
    private: 'Private',
    tenant: 'Tenant',
    organization: 'Organization',
    public: 'Public',
  },
  publishStatus: {
    draft: 'Draft',
    published: 'Published',
    deprecated: 'Deprecated',
  },
  capabilityKind: {
    tool: 'tool',
    resource: 'resource',
    prompt: 'prompt',
  },
  riskLevel: {
    low: 'low',
    medium: 'medium',
    high: 'high',
  },
  featuredKind: {
    item: 'Single item',
    collection: 'Collection',
  },
};

const LABELS_ZH: Readonly<Record<McpAdminLabelGroup, LabelMap>> = {
  transport: {
    stdio: 'stdio（标准输入输出）',
    sse: 'SSE（服务器发送事件）',
    http: 'HTTP',
    streamable_http: 'streamable_http（流式 HTTP）',
  },
  health: {
    unknown: '未知',
    healthy: '健康',
    degraded: '降级',
    unhealthy: '异常',
  },
  lifecycle: {
    draft: '草稿',
    active: '启用',
    disabled: '停用',
    archived: '已归档',
    deleted: '已删除',
  },
  visibility: {
    private: '私有',
    tenant: '租户',
    organization: '组织',
    public: '公开',
  },
  publishStatus: {
    draft: '草稿',
    published: '已发布',
    deprecated: '已弃用',
  },
  capabilityKind: {
    tool: '工具',
    resource: '资源',
    prompt: '提示词',
  },
  riskLevel: {
    low: '低',
    medium: '中',
    high: '高',
  },
  featuredKind: {
    item: '单项',
    collection: '集合',
  },
};

/**
 * English copy. Not `as const`: the Chinese bundle is declared as
 * `McpAdminCopy = typeof en`, and literal string types would reject every
 * differing translation (`TS2322: Type '"MCP 服务"' is not assignable to type
 * '"MCP Servers"'`). Widened inference keeps both bundles structurally checked
 * against each other while allowing different text.
 */
const en = {
  common: {
    cancel: 'Cancel',
    delete: 'Delete',
    close: 'Close',
    iconRefInvalid: 'icon_ref must be a sdkwork-drive URI.',
    mediaRefInvalid: 'Media references must be sdkwork-drive URIs or http(s) URLs.',
    screenshotLimit: 'At most 8 screenshots can be attached.',
  },
  /** Copy override for the drive upload-image picker. */
  icon: {
    pickImage: 'Upload icon',
    removeImage: 'Remove icon',
    uploading: 'Uploading…',
    uploadFailed: 'Upload failed',
  },
  cover: {
    pickImage: 'Upload cover',
    removeImage: 'Remove cover',
    uploading: 'Uploading…',
    uploadFailed: 'Upload failed',
  },
  screenshots: {
    pickImage: 'Upload screenshot',
    removeImage: 'Remove screenshot',
    uploading: 'Uploading…',
    uploadFailed: 'Upload failed',
  },
  labels: LABELS_EN,
  servers: {
    title: 'MCP Servers',
    description:
      'Register MCP servers, transport metadata, visibility, and drive-backed icons, covers, and screenshots.',
    tabs: {
      ariaLabel: 'MCP administration views',
      catalog: 'Catalog',
      featured: 'Featured',
    },
    loading: 'Loading servers…',
    create: 'Create server',
    creating: 'Creating…',
    filters: {
      keywordLabel: 'Search servers',
      keywordPlaceholder: 'name, server key, category',
      categoryLabel: 'Category',
      allCategories: 'All categories',
      lifecycleLabel: 'Lifecycle',
      allLifecycles: 'All statuses',
    },
    actions: {
      edit: 'Edit',
      enable: 'Enable',
      disable: 'Disable',
      more: 'More actions',
    },
    bulk: {
      enableAll: 'Enable all',
      disableAll: 'Disable all',
      enableAllTitle: 'Enable all disabled servers?',
      disableAllTitle: 'Disable all active servers?',
      enableAllDescription: (scope: string) =>
        `Every disabled server ${scope} becomes active and returns to the marketplace. Drafts and archived servers are untouched.`,
      disableAllDescription: (scope: string) =>
        `Every active server ${scope} becomes disabled and disappears from the marketplace. Drafts and archived servers are untouched.`,
      scopeAll: 'in this tenant',
      scopeCategory: (code: string) => `in category ${code}`,
      done: (count: number, target: string) => `${count} server(s) are now ${target}`,
    },
    empty: {
      title: 'No MCP servers yet',
      description: 'Create the first server from the header action.',
      action: 'Create server',
    },
    table: {
      server: 'Server',
      transport: 'Transport',
      health: 'Health',
      lifecycle: 'Lifecycle',
      visibility: 'Visibility',
      roles: 'Roles',
      actions: 'Actions',
      allRoles: 'All roles',
      screenshotCount: (count: number) => `${count} screenshots`,
    },
    visibilityPolicy: {
      title: 'Role-based visibility',
      toggle: 'Restrict visible servers by role',
      stateOn: 'On',
      stateOff: 'Off',
      off: 'Off — every signed-in user sees the same published catalog.',
      on: 'On — a server with visible roles is shown only to users holding one of them; a server without roles stays open to everyone.',
      loading: 'Loading visibility policy…',
      saving: 'Saving…',
    },
    drawer: {
      title: 'Create server',
      description:
        'Register transport metadata, visibility, and drive-backed icons, covers, and screenshots.',
    },
    fields: {
      serverKey: 'Server key',
      name: 'Name',
      description: 'Description',
      transport: 'Transport',
      visibility: 'Visibility',
      categoryCode: 'Category code',
      noCategory: 'No category',
      tags: 'Tags',
      tagsHint: 'Comma-separated',
      icon: 'Icon',
      cover: 'Cover image',
      screenshots: 'Screenshots',
      screenshotsHint: 'Up to 8 images shown in the catalog gallery.',
    },
    delete: {
      title: 'Delete MCP server?',
      description: (name: string) => `Delete “${name}”. This cannot be undone.`,
    },
  },
  pagination: {
    previous: 'Previous page',
    next: 'Next page',
    pageSize: 'Rows per page',
    page: (page: number, totalPages: number) => `Page ${page} / ${totalPages}`,
    showing: (start: number, end: number, total: number) =>
      `Showing ${start} - ${end} of ${total}`,
  },
  serverDetail: {
    loading: 'Loading server admin view…',
    back: '← Back to servers',
    description: (serverKey: string) =>
      `Manage connectors, capabilities, and lifecycle settings for ${serverKey}.`,
    connectorsTab: (count: number) => `Connectors (${count})`,
    capabilitiesTab: (count: number) => `Capabilities (${count})`,
    settingsTab: 'Settings',
    connectors: {
      add: 'Add connector',
      empty: {
        title: 'No connectors',
        description: 'Add a connector to publish runtime configuration.',
        action: 'Add connector',
      },
      table: {
        connector: 'Connector',
        transport: 'Transport',
        publish: 'Publish',
        lifecycle: 'Lifecycle',
        actions: 'Actions',
      },
      drawer: {
        title: 'Upsert connector',
      },
      save: 'Save connector',
      delete: {
        title: 'Delete connector?',
        description: (connectorKey: string) =>
          `Delete “${connectorKey}”. This cannot be undone.`,
      },
    },
    fields: {
      connectorKey: 'Connector key',
      transport: 'Transport',
      commandRef: 'Command ref',
      endpointUrl: 'Endpoint URL',
      secretRef: 'Secret ref',
      secretRefHint: 'Never store plaintext secrets in MCP tables.',
    },
  },
  categories: {
    title: 'Categories',
    description:
      'Curate the multi-level marketplace navigation taxonomy with tags, attributes, logos and sibling ordering.',
    create: 'New category',
    refresh: 'Refresh',
    loading: 'Loading categories…',
    searchLabel: 'Search categories',
    searchPlaceholder: 'name, code, tag, attribute',
    statusAll: 'All',
    summary: {
      total: (count: number) => `${count} ${count === 1 ? 'category' : 'categories'}`,
      filtered: (shown: number, total: number) => `${shown} of ${total}`,
      active: (count: number) => `${count} active`,
      clearFilters: 'Clear filters',
    },
    table: {
      category: 'Category',
      code: 'Code',
      parent: 'Parent',
      tags: 'Tags',
      attributes: 'Attributes',
      sort: 'Sort',
      status: 'Status',
      updated: 'Updated',
      actions: 'Actions',
      child: 'Child',
      topLevel: 'Top level',
      noValue: '—',
      copyCode: 'Copy code',
      copied: 'Copied',
      moreTags: (count: number) => `+${count}`,
      attributeCount: (count: number) => `${count} ${count === 1 ? 'attribute' : 'attributes'}`,
    },
    actions: {
      edit: 'Edit',
      addChild: 'Add child',
      enable: 'Enable',
      disable: 'Disable',
      moveUp: 'Move up',
      moveDown: 'Move down',
      more: 'More actions',
      delete: 'Delete',
      expand: 'Expand',
      collapse: 'Collapse',
    },
    bulk: {
      enableAll: 'Enable all',
      disableAll: 'Disable all',
      enableAllTitle: 'Enable all disabled categories?',
      disableAllTitle: 'Disable all active categories?',
      enableAllDescription:
        'Every disabled category of this tenant becomes active and returns to the marketplace. Drafts and archived categories are untouched.',
      disableAllDescription:
        'Every active category of this tenant becomes disabled and disappears from the marketplace. Drafts and archived categories are untouched.',
      done: (count: number, target: string) => `${count} categor${count === 1 ? 'y is' : 'ies are'} now ${target}`,
    },
    confirmDelete: (code: string) =>
      `Delete category “${code}”? It is soft-deleted. Categories with sub-categories or filed servers cannot be deleted.`,
    notices: {
      created: (name: string) => `Category “${name}” created`,
      updated: (name: string) => `Category “${name}” updated`,
      deleted: (name: string) => `Category “${name}” deleted`,
      statusChanged: (name: string, status: string) => `Category “${name}” is now ${status}`,
      moved: (name: string) => `Category “${name}” reordered`,
    },
    empty: {
      title: 'No categories',
      description: 'Create the first navigation category to start filing MCP servers.',
      action: 'Create category',
    },
    noResults: {
      title: 'No matching categories',
      description: 'Adjust the keyword or status filter to see more rows.',
      clear: 'Clear filters',
    },
    drawer: {
      createTitle: 'Create category',
      createSubtitle: 'Add a taxonomy node; leave the parent empty for a top-level category.',
      editTitle: (name: string) => `Edit ${name}`,
      editSubtitle: (code: string) => code,
      sections: {
        identityTitle: 'Identity',
        identityDescription: 'The code is the stable registry key used by servers and filters.',
        placementTitle: 'Placement',
        placementDescription: 'Choose the parent and the position among siblings.',
        presentationTitle: 'Presentation',
        presentationDescription:
          'Name the category for operators and visitors, and give it a visual identity.',
        attributesTitle: 'Attributes',
        attributesDescription:
          'Free-form key/value metadata for filtering and downstream integrations.',
        lifecycleTitle: 'Lifecycle',
        lifecycleDescription: 'Only active categories reach the marketplace.',
      },
      fields: {
        code: 'Category code',
        name: 'Name',
        description: 'Description',
        parent: 'Parent category',
        sortOrder: 'Sort order',
        icon: 'Logo',
        tags: 'Tags',
        attributes: 'Attributes',
        status: 'Status',
      },
      placeholders: {
        code: 'developer-tools',
        name: 'Developer Tools',
        description: 'What belongs in this category…',
        tag: 'Add a tag and press Enter',
        attributeKey: 'Key',
        attributeValue: 'Value',
      },
      hints: {
        code: 'Lowercase letters, digits, hyphen or underscore; 2-128 characters.',
        codeImmutable: 'The code is the registry key and cannot be changed.',
        sortOrder: 'Lower values appear first among siblings.',
        parent: 'A category cannot be placed under itself or one of its descendants.',
        icon: 'Uploaded to sdkwork-drive and stored as a drive reference.',
        tags: 'Up to 20 tags, each up to 64 characters.',
        attributes: 'Up to 50 attributes, each key up to 64 and value up to 512 characters.',
      },
      parentNone: 'None (top level)',
      addTag: 'Add',
      removeTag: 'Remove tag',
      addAttribute: 'Add attribute',
      removeAttribute: 'Remove attribute',
      emptyAttributes: 'No attributes yet. Add a key/value pair when the taxonomy needs one.',
      statusOptions: {
        draft: { label: 'Draft', hint: 'Hidden from the marketplace while being prepared.' },
        active: { label: 'Active', hint: 'Published to the marketplace.' },
        disabled: { label: 'Disabled', hint: 'Kept for history, hidden from the marketplace.' },
        archived: { label: 'Archived', hint: 'Retained for reference; not selectable.' },
      },
      cancel: 'Cancel',
      create: 'Create category',
      save: 'Save category',
      saving: 'Saving…',
      versionNote: (version: string) => `Record version ${version}`,
      errors: {
        codeRequired: 'Enter a category code.',
        codeInvalid: 'Use lowercase letters, digits, hyphen or underscore; 2-128 characters.',
        codeExists: 'That category code already exists.',
        nameRequired: 'Enter a category name.',
        sortInvalid: 'Sort order must be a whole number between 0 and 9999.',
        iconInvalid: 'The logo must be a sdkwork-drive image reference.',
        attributeKeyRequired: 'Every attribute needs a key.',
        parentInvalid: 'That parent would create a cycle or exceed the maximum depth.',
      },
    },
  },
  invocations: {
    title: 'Invocation Audit',
    description: 'Append-only audit trail with trace correlation and idempotency keys.',
    loading: 'Loading invocation audit log…',
    empty: {
      title: 'No invocations recorded',
      description: 'Runtime workers append audit rows via admin API.',
    },
    table: {
      target: 'Target',
      kind: 'Kind',
      status: 'Status',
      trace: 'Trace',
      invoked: 'Invoked',
    },
    server: (serverId: string) => `server ${serverId}`,
    footer: (count: number) =>
      `Showing ${count} recent rows. Sensitive payload fields remain governed by redaction policy.`,
  },
  featured: {
    title: 'Featured curation',
    description:
      'Curate the MCP marketplace with single-item placements and ordered collections.',
    loading: 'Loading featured shelves…',
    create: 'New shelf',
    refresh: 'Refresh',
    searchLabel: 'Search shelves',
    searchPlaceholder: 'title, shelf code, description',
    table: {
      shelf: 'Shelf',
      kind: 'Kind',
      members: 'Members',
      sort: 'Sort',
      visibility: 'Visibility',
      roles: 'Roles',
      actions: 'Actions',
      allRoles: 'All roles',
      memberCount: (count: number) => `${count} ${count === 1 ? 'member' : 'members'}`,
    },
    actions: {
      edit: 'Edit',
      delete: 'Delete',
    },
    notices: {
      created: (title: string) => `Shelf “${title}” created`,
      updated: (title: string) => `Shelf “${title}” updated`,
      deleted: (title: string) => `Shelf “${title}” deleted`,
    },
    empty: {
      title: 'No featured shelves yet',
      description: 'Create the first shelf to curate what the marketplace shows.',
      action: 'New shelf',
    },
    noResults: {
      title: 'No matching shelves',
      description: 'Adjust the keyword to see more rows.',
      clear: 'Clear search',
    },
    confirmDelete: (title: string) =>
      `Delete shelf “${title}”? Its members are removed with it.`,
    drawer: {
      createTitle: 'New featured shelf',
      createSubtitle: 'Place one item or an ordered collection on the marketplace.',
      editTitle: (title: string) => `Edit ${title}`,
      editSubtitle: (shelfCode: string) => shelfCode,
      sections: {
        identityTitle: 'Shelf',
        identityDescription: 'The shelf code is the stable handle; the kind decides the layout.',
        presentationTitle: 'Presentation',
        presentationDescription: 'The copy and cover visitors see in the marketplace.',
        membersTitle: 'Members',
        membersDescription: 'Choose MCP servers and the order the shelf renders them in.',
        governanceTitle: 'Visibility',
        governanceDescription: 'Which visitors and roles may see this shelf.',
      },
      fields: {
        shelfCode: 'Shelf code',
        kind: 'Kind',
        title: 'Title',
        description: 'Description',
        artworkUrl: 'Cover image URL',
        sortOrder: 'Sort order',
        visibility: 'Visible scope',
        roles: 'Visible roles',
      },
      placeholders: {
        shelfCode: 'editor-picks',
        title: 'Editor picks',
        description: 'Why this shelf matters…',
        artworkUrl: 'https://…',
      },
      hints: {
        shelfCode: 'Lowercase letters, digits, hyphen or underscore; 2-128 characters.',
        shelfCodeImmutable: 'The shelf code is the handle and cannot be changed.',
        kindItem: 'A single-item shelf holds exactly one member.',
        kindCollection: 'A collection holds one or more members in order.',
        sortOrder: 'Lower values appear first on the marketplace.',
        artworkUrl: 'Optional image URL used as the shelf cover.',
      },
      members: {
        pick: 'Add a server',
        pickPlaceholder: 'Select an MCP server',
        add: 'Add member',
        empty: 'No members yet. Add the MCP servers this shelf curates.',
        moveUp: 'Move up',
        moveDown: 'Move down',
        remove: 'Remove member',
        displayName: 'Display name',
        displayDescription: 'Display description',
        installWithCollection: 'Install with the collection',
        itemLimit: 'A single-item shelf keeps exactly one member. Remove the others or switch to a collection.',
        missing: 'This server is no longer in the registry.',
      },
      cancel: 'Cancel',
      create: 'Create shelf',
      save: 'Save shelf',
      saving: 'Saving…',
      errors: {
        codeRequired: 'Enter a shelf code.',
        codeInvalid: 'Use lowercase letters, digits, hyphen or underscore; 2-128 characters.',
        titleRequired: 'Enter a shelf title.',
        sortInvalid: 'Sort order must be a whole number between 0 and 9999.',
        membersRequired: 'Add at least one member.',
        itemMembers: 'A single-item shelf holds exactly one member.',
        duplicateMember: 'Each server can appear only once on a shelf.',
        artworkInvalid: 'The cover must be an http(s) URL.',
      },
    },
    pagination: {
      previous: 'Previous page',
      next: 'Next page',
      pageSize: 'Rows per page',
      page: (page: number, totalPages: number) => `Page ${page} / ${totalPages}`,
      showing: (start: number, end: number, total: number) =>
        `Showing ${start} - ${end} of ${total}`,
    },
  },
  capabilities: {
    requiresConnector: {
      title: 'Add a connector first',
      description: 'Tools, resources, and prompts are scoped to a connector.',
    },
    add: (kind: string) => `Add ${kind}`,
    save: (kind: string) => `Save ${kind}`,
    delete: (kind: string) => `Delete ${kind}`,
    confirmDelete: (name: string) => `Delete capability "${name}"? It will be soft-deleted.`,
    empty: (kind: string) => `No ${kind}s yet`,
    emptyHint: 'Add a capability from the header action.',
    enabled: 'Enabled',
    disabled: 'Disabled',
    fields: {
      connector: 'Connector',
      toolKey: 'Tool key',
      resourceKey: 'Resource key',
      promptKey: 'Prompt key',
      name: 'Name',
      riskLevel: 'Risk level',
      inputSchema: 'Input schema JSON',
      uri: 'URI',
      argumentsSchema: 'Arguments schema JSON',
    },
    /** Seed values for a new capability; keys, URIs and JSON stay untranslated. */
    seed: {
      toolName: 'Sample Tool',
      toolDescription: 'Example MCP tool capability',
      resourceName: 'Sample Resource',
      resourceDescription: 'Example MCP resource capability',
      promptName: 'Sample Prompt',
      promptDescription: 'Example MCP prompt capability',
    },
  },
  settings: {
    heading: 'Server settings',
    save: 'Save settings',
    saving: 'Saving…',
    fields: {
      name: 'Name',
      description: 'Description',
      transport: 'Transport',
      visibility: 'Visibility',
      lifecycleStatus: 'Lifecycle status',
      categoryCode: 'Category code',
      tags: 'Tags',
      tagsHint: 'Comma-separated',
      icon: 'Icon',
      cover: 'Cover image',
      screenshots: 'Screenshots',
      screenshotsHint: 'Up to 8 images shown in the catalog gallery.',
    },
  },
};

export type McpAdminCopy = typeof en;

const zh: McpAdminCopy = {
  common: {
    cancel: '取消',
    delete: '删除',
    close: '关闭',
    iconRefInvalid: 'icon_ref 必须是 sdkwork-drive URI。',
    mediaRefInvalid: '媒体引用必须是 sdkwork-drive URI 或 http(s) URL。',
    screenshotLimit: '最多只能附加 8 张效果图。',
  },
  icon: {
    pickImage: '上传图标',
    removeImage: '移除图标',
    uploading: '上传中…',
    uploadFailed: '上传失败',
  },
  cover: {
    pickImage: '上传封面',
    removeImage: '移除封面',
    uploading: '上传中…',
    uploadFailed: '上传失败',
  },
  screenshots: {
    pickImage: '上传效果图',
    removeImage: '移除效果图',
    uploading: '上传中…',
    uploadFailed: '上传失败',
  },
  labels: LABELS_ZH,
  servers: {
    title: 'MCP 服务',
    description: '注册 MCP 服务，维护传输方式、可见范围与 Drive 存储的图标、封面和效果图。',
    tabs: {
      ariaLabel: 'MCP 管理视图',
      catalog: 'MCP',
      featured: '精选管理',
    },
    loading: '正在加载服务…',
    create: '创建服务',
    creating: '创建中…',
    filters: {
      keywordLabel: '搜索服务',
      keywordPlaceholder: '名称、服务标识、分类',
      categoryLabel: '分类',
      allCategories: '全部分类',
      lifecycleLabel: '生命周期',
      allLifecycles: '全部状态',
    },
    actions: {
      edit: '编辑',
      enable: '启用',
      disable: '停用',
      more: '更多操作',
    },
    bulk: {
      enableAll: '全部启用',
      disableAll: '全部停用',
      enableAllTitle: '启用全部已停用服务？',
      disableAllTitle: '停用全部已启用服务？',
      enableAllDescription: (scope: string) =>
        `${scope}的每个已停用服务都将变为启用并重新出现在市场中。草稿与已归档服务不受影响。`,
      disableAllDescription: (scope: string) =>
        `${scope}的每个已启用服务都将变为停用并从市场中消失。草稿与已归档服务不受影响。`,
      scopeAll: '本租户内',
      scopeCategory: (code: string) => `分类 ${code} 内`,
      done: (count: number, target: string) => `${count} 个服务已切换为${target}`,
    },
    empty: {
      title: '还没有 MCP 服务',
      description: '使用页头的创建操作添加第一个服务。',
      action: '创建服务',
    },
    table: {
      server: '服务',
      transport: '传输方式',
      health: '健康状态',
      lifecycle: '生命周期',
      visibility: '可见范围',
      roles: '角色',
      actions: '操作',
      allRoles: '所有角色',
      screenshotCount: (count: number) => `${count} 张效果图`,
    },
    visibilityPolicy: {
      title: '按角色显示',
      toggle: '按角色限制可见服务',
      stateOn: '已开启',
      stateOff: '已关闭',
      off: '关闭 — 所有登录用户看到同一份已发布目录。',
      on: '开启 — 配置了可见角色的服务仅对拥有对应角色的用户显示；未配置角色的服务对所有角色开放。',
      loading: '正在加载可见性策略…',
      saving: '保存中…',
    },
    drawer: {
      title: '创建服务',
      description: '注册传输方式、可见范围与 Drive 存储的图标、封面和效果图。',
    },
    fields: {
      serverKey: '服务标识',
      name: '名称',
      description: '描述',
      transport: '传输方式',
      visibility: '可见范围',
      categoryCode: '分类编码',
      noCategory: '不指定分类',
      tags: '标签',
      tagsHint: '逗号分隔',
      icon: '图标',
      cover: '封面图',
      screenshots: '效果图',
      screenshotsHint: '最多 8 张，用于详情页的效果图展示。',
    },
    delete: {
      title: '删除 MCP 服务？',
      description: (name) => `将删除“${name}”，此操作不可撤销。`,
    },
  },
  pagination: {
    previous: '上一页',
    next: '下一页',
    pageSize: '每页行数',
    page: (page, totalPages) => `第 ${page} / ${totalPages} 页`,
    showing: (start, end, total) => `显示第 ${start} - ${end} 条，共 ${total} 条`,
  },
  serverDetail: {
    loading: '正在加载服务管理视图…',
    back: '← 返回服务列表',
    description: (serverKey) => `管理 ${serverKey} 的连接器、能力与生命周期设置。`,
    connectorsTab: (count) => `连接器（${count}）`,
    capabilitiesTab: (count) => `能力（${count}）`,
    settingsTab: '设置',
    connectors: {
      add: '添加连接器',
      empty: {
        title: '还没有连接器',
        description: '添加连接器以发布运行时配置。',
        action: '添加连接器',
      },
      table: {
        connector: '连接器',
        transport: '传输方式',
        publish: '发布状态',
        lifecycle: '生命周期',
        actions: '操作',
      },
      drawer: {
        title: '保存连接器',
      },
      save: '保存连接器',
      delete: {
        title: '删除连接器？',
        description: (connectorKey) => `将删除“${connectorKey}”，此操作不可撤销。`,
      },
    },
    fields: {
      connectorKey: '连接器标识',
      transport: '传输方式',
      commandRef: '命令引用',
      endpointUrl: '端点 URL',
      secretRef: '密钥引用',
      secretRefHint: '不要在 MCP 数据表中保存明文密钥。',
    },
  },
  categories: {
    title: '分类',
    description: '维护多级市场导航分类，支持标签、属性、Logo 与同级排序。',
    create: '新建分类',
    refresh: '刷新',
    loading: '正在加载分类…',
    searchLabel: '搜索分类',
    searchPlaceholder: '名称、编码、标签、属性',
    statusAll: '全部',
    summary: {
      total: (count) => `共 ${count} 个分类`,
      filtered: (shown, total) => `${shown} / ${total}`,
      active: (count) => `${count} 个启用`,
      clearFilters: '清除筛选',
    },
    table: {
      category: '分类',
      code: '编码',
      parent: '父分类',
      tags: '标签',
      attributes: '属性',
      sort: '排序',
      status: '状态',
      updated: '更新时间',
      actions: '操作',
      child: '子级',
      topLevel: '顶级',
      noValue: '—',
      copyCode: '复制编码',
      copied: '已复制',
      moreTags: (count) => `+${count}`,
      attributeCount: (count) => `${count} 个属性`,
    },
    actions: {
      edit: '编辑',
      addChild: '新建子分类',
      enable: '启用',
      disable: '停用',
      moveUp: '上移',
      moveDown: '下移',
      more: '更多操作',
      delete: '删除',
      expand: '展开',
      collapse: '收起',
    },
    bulk: {
      enableAll: '全部启用',
      disableAll: '全部停用',
      enableAllTitle: '启用全部已停用分类？',
      disableAllTitle: '停用全部已启用分类？',
      enableAllDescription: '本租户的每个已停用分类都将变为启用并重新出现在市场中。草稿与已归档分类不受影响。',
      disableAllDescription: '本租户的每个已启用分类都将变为停用并从市场中消失。草稿与已归档分类不受影响。',
      done: (count: number, target: string) => `${count} 个分类已切换为${target}`,
    },
    confirmDelete: (code) =>
      `确定删除分类“${code}”吗？该操作会软删除该分类；含子分类或已归档服务的分类不能删除。`,
    notices: {
      created: (name) => `分类“${name}”已创建`,
      updated: (name) => `分类“${name}”已更新`,
      deleted: (name) => `分类“${name}”已删除`,
      statusChanged: (name, status) => `分类“${name}”已切换为“${status}”`,
      moved: (name) => `分类“${name}”排序已调整`,
    },
    empty: {
      title: '还没有分类',
      description: '先创建一个导航分类，再开始归档 MCP 服务。',
      action: '创建分类',
    },
    noResults: {
      title: '没有匹配的分类',
      description: '调整关键词或状态筛选后再试。',
      clear: '清除筛选',
    },
    drawer: {
      createTitle: '新建分类',
      createSubtitle: '新增一个分类节点；父分类留空即为顶级分类。',
      editTitle: (name) => `编辑 ${name}`,
      editSubtitle: (code) => code,
      sections: {
        identityTitle: '标识',
        identityDescription: '编码是注册表主键，服务与筛选都按它关联。',
        placementTitle: '位置',
        placementDescription: '选择父分类以及它在同级中的顺序。',
        presentationTitle: '展示',
        presentationDescription: '设置运营与访客看到的名称、描述与视觉标识。',
        attributesTitle: '属性',
        attributesDescription: '自由键值元数据，用于筛选与下游集成。',
        lifecycleTitle: '生命周期',
        lifecycleDescription: '只有启用状态的分类会进入市场。',
      },
      fields: {
        code: '分类编码',
        name: '名称',
        description: '描述',
        parent: '父分类',
        sortOrder: '排序值',
        icon: 'Logo',
        tags: '标签',
        attributes: '属性',
        status: '状态',
      },
      placeholders: {
        code: 'developer-tools',
        name: '开发者工具',
        description: '这个分类包含什么…',
        tag: '输入标签后回车',
        attributeKey: '键',
        attributeValue: '值',
      },
      hints: {
        code: '小写字母、数字、连字符或下划线；2-128 个字符。',
        codeImmutable: '编码是注册表主键，创建后不可修改。',
        sortOrder: '数值越小越靠前（同级内）。',
        parent: '不能把分类放在它自己或它的后代下面。',
        icon: '上传到 sdkwork-drive，并以 drive 引用保存。',
        tags: '最多 20 个标签，每个不超过 64 个字符。',
        attributes: '最多 50 个属性，键不超过 64 个字符，值不超过 512 个字符。',
      },
      parentNone: '无（顶级分类）',
      addTag: '添加',
      removeTag: '移除标签',
      addAttribute: '添加属性',
      removeAttribute: '删除属性',
      emptyAttributes: '还没有属性；需要时添加键值对。',
      statusOptions: {
        draft: { label: '草稿', hint: '准备中，不进入市场。' },
        active: { label: '启用', hint: '发布到市场。' },
        disabled: { label: '停用', hint: '保留历史，不进入市场。' },
        archived: { label: '已归档', hint: '仅作参考，不可选择。' },
      },
      cancel: '取消',
      create: '创建分类',
      save: '保存分类',
      saving: '保存中…',
      versionNote: (version) => `记录版本 ${version}`,
      errors: {
        codeRequired: '请输入分类编码。',
        codeInvalid: '请使用小写字母、数字、连字符或下划线；2-128 个字符。',
        codeExists: '该分类编码已存在。',
        nameRequired: '请输入分类名称。',
        sortInvalid: '排序值必须是 0-9999 的整数。',
        iconInvalid: 'Logo 必须是 sdkwork-drive 图片引用。',
        attributeKeyRequired: '每个属性都需要键。',
        parentInvalid: '该父分类会形成环或超过最大层级。',
      },
    },
  },
  invocations: {
    title: '调用记录',
    description: '仅追加的审计记录，包含链路追踪关联与幂等键。',
    loading: '正在加载调用审计日志…',
    empty: {
      title: '暂无调用记录',
      description: '运行时工作进程通过管理接口写入审计记录。',
    },
    table: {
      target: '调用目标',
      kind: '类型',
      status: '状态',
      trace: '链路',
      invoked: '调用时间',
    },
    server: (serverId) => `服务 ${serverId}`,
    footer: (count) => `显示最近 ${count} 条记录。敏感负载字段仍按脱敏策略处理。`,
  },
  featured: {
    title: '精选管理',
    description: '用单项精选与有序集合维护 MCP 市场的展示内容。',
    loading: '正在加载精选位…',
    create: '新建精选',
    refresh: '刷新',
    searchLabel: '搜索精选',
    searchPlaceholder: '标题、精选编码、描述',
    table: {
      shelf: '精选位',
      kind: '类型',
      members: '成员',
      sort: '排序',
      visibility: '可见范围',
      roles: '可见角色',
      actions: '操作',
      allRoles: '所有角色',
      memberCount: (count) => `${count} 个成员`,
    },
    actions: {
      edit: '编辑',
      delete: '删除',
    },
    notices: {
      created: (title) => `精选“${title}”已创建`,
      updated: (title) => `精选“${title}”已更新`,
      deleted: (title) => `精选“${title}”已删除`,
    },
    empty: {
      title: '还没有精选位',
      description: '创建第一个精选位，配置市场展示的内容。',
      action: '新建精选',
    },
    noResults: {
      title: '没有匹配的精选',
      description: '调整关键词后再试。',
      clear: '清除搜索',
    },
    confirmDelete: (title) => `确定删除精选“${title}”吗？其成员会一并删除。`,
    drawer: {
      createTitle: '新建精选',
      createSubtitle: '在市场放置一个单项或一组有序集合。',
      editTitle: (title) => `编辑 ${title}`,
      editSubtitle: (shelfCode) => shelfCode,
      sections: {
        identityTitle: '精选位',
        identityDescription: '精选编码是稳定标识，类型决定展示形态。',
        presentationTitle: '展示',
        presentationDescription: '访客在市场看到的标题、描述与封面。',
        membersTitle: '成员',
        membersDescription: '选择 MCP 服务并设置展示顺序。',
        governanceTitle: '可见性',
        governanceDescription: '哪些访客与角色可以看到这个精选位。',
      },
      fields: {
        shelfCode: '精选编码',
        kind: '类型',
        title: '标题',
        description: '描述',
        artworkUrl: '封面图片 URL',
        sortOrder: '排序值',
        visibility: '可见范围',
        roles: '可见角色',
      },
      placeholders: {
        shelfCode: 'editor-picks',
        title: '编辑精选',
        description: '这个精选位的意义…',
        artworkUrl: 'https://…',
      },
      hints: {
        shelfCode: '小写字母、数字、连字符或下划线；2-128 个字符。',
        shelfCodeImmutable: '精选编码是稳定标识，创建后不可修改。',
        kindItem: '单项精选恰好包含 1 个成员。',
        kindCollection: '集合按顺序包含 1 个或多个成员。',
        sortOrder: '数值越小越靠前。',
        artworkUrl: '可选，作为精选位封面的图片 URL。',
      },
      members: {
        pick: '添加服务',
        pickPlaceholder: '选择一个 MCP 服务',
        add: '添加成员',
        empty: '还没有成员；添加这个精选位要展示的 MCP 服务。',
        moveUp: '上移',
        moveDown: '下移',
        remove: '移除成员',
        displayName: '展示名称',
        displayDescription: '展示描述',
        installWithCollection: '随集合安装',
        itemLimit: '单项精选只能有 1 个成员；请移除多余的成员或切换为集合。',
        missing: '该服务已不在注册表中。',
      },
      cancel: '取消',
      create: '创建精选',
      save: '保存精选',
      saving: '保存中…',
      errors: {
        codeRequired: '请输入精选编码。',
        codeInvalid: '请使用小写字母、数字、连字符或下划线；2-128 个字符。',
        titleRequired: '请输入精选标题。',
        sortInvalid: '排序值必须是 0-9999 的整数。',
        membersRequired: '请至少添加 1 个成员。',
        itemMembers: '单项精选恰好包含 1 个成员。',
        duplicateMember: '同一个服务在一个精选位中只能出现一次。',
        artworkInvalid: '封面必须是 http(s) URL。',
      },
    },
    pagination: {
      previous: '上一页',
      next: '下一页',
      pageSize: '每页行数',
      page: (page, totalPages) => `第 ${page} / ${totalPages} 页`,
      showing: (start, end, total) => `显示第 ${start} - ${end} 条，共 ${total} 条`,
    },
  },
  capabilities: {
    requiresConnector: {
      title: '请先添加连接器',
      description: '工具、资源和提示词都归属于连接器。',
    },
    add: (kind) => `新增${kind}`,
    save: (kind) => `保存${kind}`,
    delete: (kind) => `删除${kind}`,
    confirmDelete: (name) => `确定删除能力“${name}”吗？该操作会软删除该项。`,
    empty: (kind) => `还没有${kind}`,
    emptyHint: '使用页头操作添加能力。',
    enabled: '已启用',
    disabled: '已停用',
    fields: {
      connector: '连接器',
      toolKey: '工具标识',
      resourceKey: '资源标识',
      promptKey: '提示词标识',
      name: '名称',
      riskLevel: '风险等级',
      inputSchema: '输入结构 JSON',
      uri: 'URI',
      argumentsSchema: '参数结构 JSON',
    },
    seed: {
      toolName: '示例工具',
      toolDescription: 'MCP 工具能力示例',
      resourceName: '示例资源',
      resourceDescription: 'MCP 资源能力示例',
      promptName: '示例提示词',
      promptDescription: 'MCP 提示词能力示例',
    },
  },
  settings: {
    heading: '服务设置',
    save: '保存设置',
    saving: '保存中…',
    fields: {
      name: '名称',
      description: '描述',
      transport: '传输方式',
      visibility: '可见范围',
      lifecycleStatus: '生命周期状态',
      categoryCode: '分类编码',
      tags: '标签',
      tagsHint: '逗号分隔',
      icon: '图标',
      cover: '封面图',
      screenshots: '效果图',
      screenshotsHint: '最多 8 张，用于详情页的效果图展示。',
    },
  },
};

export const MCP_ADMIN_COPY: Record<'en' | 'zh', McpAdminCopy> = { en, zh };

/**
 * Resolves the display label of one wire value.
 *
 * Unknown values fall back to the wire value itself, so a contract addition
 * stays readable instead of rendering `undefined`.
 */
export function mcpAdminLabel(
  copy: McpAdminCopy,
  group: McpAdminLabelGroup,
  value: string,
): string {
  return copy.labels[group][value] ?? value;
}

function documentLanguage(): 'en' | 'zh' {
  if (typeof document === 'undefined') {
    return 'en';
  }
  return document.documentElement.lang.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

/** Reactive host language of the admin block (`<html lang>`). */
export function useMcpAdminLocale(): 'en' | 'zh' {
  const [language, setLanguage] = useState(documentLanguage);
  useEffect(() => {
    const update = () => setLanguage(documentLanguage);
    update();
    const observer = new MutationObserver(update);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['lang'],
    });
    return () => observer.disconnect();
  }, []);
  return language;
}

/** Copy bundle for the current host language. */
export function useMcpAdminCopy(): McpAdminCopy {
  const language = useMcpAdminLocale();
  return MCP_ADMIN_COPY[language];
}
