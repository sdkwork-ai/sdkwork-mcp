import { useCallback, useEffect, useMemo, useState } from 'react';

import { Badge, Button, PageHeader } from '@sdkwork/mcp-pc-commons';
import {
  deleteAdminCategory,
  listAdminCategories,
  moveAdminCategory,
  setAdminCategoriesStatus,
  updateAdminCategory,
  useMCPClients,
  type McpServerCategoryRecord,
} from '@sdkwork/mcp-pc-core';

import { AdminListPagination, DEFAULT_ADMIN_LIST_PAGE_SIZE } from '../components/AdminListPagination';
import { RowActionsMenu } from '../components/RowActionsMenu.tsx';
import {
  AdminCategoryDrawer,
  type AdminCategoryEditorState,
} from '../components/AdminCategoryDrawer.tsx';
import { mcpAdminLabel, useMcpAdminCopy } from '../copy/mcpAdminCopy';

const MAX_DEPTH = 5;
const STATUS_TABS = ['all', 'active', 'draft', 'disabled', 'archived'] as const;
type StatusTab = (typeof STATUS_TABS)[number];

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

function compareSiblings(
  left: McpServerCategoryRecord,
  right: McpServerCategoryRecord,
): number {
  return (
    (left.sort_order ?? 0) - (right.sort_order ?? 0) ||
    (left.category_code ?? '').localeCompare(right.category_code ?? '')
  );
}

function categoryDepth(
  categoryId: string | undefined,
  byId: Map<string, McpServerCategoryRecord>,
): number {
  let depth = 0;
  let cursor = categoryId;
  const seen = new Set<string>();
  while (cursor && cursor !== '0' && !seen.has(cursor)) {
    seen.add(cursor);
    const record = byId.get(cursor);
    if (!record) break;
    depth += 1;
    cursor = record.parent_id && record.parent_id !== '0' ? record.parent_id : undefined;
  }
  return depth;
}

function avatarTone(categoryCode: string): string {
  const tones = [
    'bg-blue-100 text-blue-700 dark:bg-blue-500/15 dark:text-blue-300',
    'bg-emerald-100 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300',
    'bg-amber-100 text-amber-700 dark:bg-amber-500/15 dark:text-amber-300',
    'bg-violet-100 text-violet-700 dark:bg-violet-500/15 dark:text-violet-300',
    'bg-rose-100 text-rose-700 dark:bg-rose-500/15 dark:text-rose-300',
  ];
  let hash = 0;
  for (const char of categoryCode) {
    hash = (hash + char.charCodeAt(0)) % tones.length;
  }
  return tones[hash] ?? tones[0]!;
}

type TreeRow = {
  record: McpServerCategoryRecord;
  depth: number;
  hasChildren: boolean;
  childCount: number;
};

export function AdminCategoriesPage() {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const [categories, setCategories] = useState<McpServerCategoryRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [query, setQuery] = useState('');
  const [statusFilter, setStatusFilter] = useState<StatusTab>('all');
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [editor, setEditor] = useState<AdminCategoryEditorState | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<McpServerCategoryRecord | null>(null);
  const [bulkTarget, setBulkTarget] = useState<'active' | 'disabled' | null>(null);
  const [bulkSaving, setBulkSaving] = useState(false);
  const [busyCode, setBusyCode] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(DEFAULT_ADMIN_LIST_PAGE_SIZE);

  const load = useCallback(
    async (silent = false) => {
      if (!silent) {
        setLoading(true);
        setError(null);
      }
      try {
        const items = await listAdminCategories(clients);
        setCategories(items);
      } catch (cause) {
        setError(errorMessage(cause));
      } finally {
        if (!silent) setLoading(false);
      }
    },
    [clients],
  );

  useEffect(() => {
    void load();
  }, [load]);

  const byId = useMemo(() => {
    const map = new Map<string, McpServerCategoryRecord>();
    for (const category of categories) map.set(category.id, category);
    return map;
  }, [categories]);

  const childrenByParent = useMemo(() => {
    const map = new Map<string, McpServerCategoryRecord[]>();
    for (const category of categories) {
      const parent =
        category.parent_id && category.parent_id !== '0' ? category.parent_id : '0';
      const siblings = map.get(parent) ?? [];
      siblings.push(category);
      map.set(parent, siblings);
    }
    for (const siblings of map.values()) siblings.sort(compareSiblings);
    return map;
  }, [categories]);

  const statusCounts = useMemo(() => {
    const counts: Record<Exclude<StatusTab, 'all'>, number> = {
      active: 0,
      draft: 0,
      disabled: 0,
      archived: 0,
    };
    for (const category of categories) {
      if (category.lifecycle_status in counts) {
        counts[category.lifecycle_status as Exclude<StatusTab, 'all'>] += 1;
      }
    }
    return counts;
  }, [categories]);

  const activeCount = statusCounts.active;

  const filtersActive = query.trim().length > 0 || statusFilter !== 'all';

  /**
   * Visible category ids after filtering.
   *
   * A matching child keeps every ancestor visible, so the tree still shows the
   * path to a hit; the depth is then recomputed from the nearest visible root
   * so a filtered row never floats at an ambiguous indentation.
   */
  const visibleIds = useMemo(() => {
    if (!filtersActive) return new Set(categories.map((category) => category.id));
    const keyword = query.trim().toLowerCase();
    const matches = categories.filter((category) => {
      if (statusFilter !== 'all' && category.lifecycle_status !== statusFilter) {
        return false;
      }
      if (!keyword) return true;
      const parentName =
        category.parent_id && category.parent_id !== '0'
          ? byId.get(category.parent_id)?.name ?? ''
          : '';
      const attributeText = Object.entries(category.attributes ?? {})
        .map(([key, value]) => `${key} ${value}`)
        .join(' ');
      return [
        category.name,
        category.category_code,
        category.description ?? '',
        parentName,
        (category.tags ?? []).join(' '),
        attributeText,
      ].some((value) => value.toLowerCase().includes(keyword));
    });
    const visible = new Set<string>();
    for (const match of matches) {
      visible.add(match.id);
      let cursor = match.parent_id;
      const seen = new Set<string>();
      while (cursor && cursor !== '0' && !seen.has(cursor)) {
        seen.add(cursor);
        visible.add(cursor);
        cursor = byId.get(cursor)?.parent_id;
      }
    }
    return visible;
  }, [byId, categories, filtersActive, query, statusFilter]);

  const rows = useMemo<TreeRow[]>(() => {
    const treeRows: TreeRow[] = [];
    const visit = (record: McpServerCategoryRecord, depth: number) => {
      const children = (childrenByParent.get(record.id) ?? []).filter((child) =>
        visibleIds.has(child.id),
      );
      treeRows.push({
        record,
        depth,
        hasChildren: (childrenByParent.get(record.id) ?? []).length > 0,
        childCount: (childrenByParent.get(record.id) ?? []).length,
      });
      if (!filtersActive && collapsed.has(record.id)) return;
      for (const child of children) visit(child, depth + 1);
    };
    const roots = categories
      .filter(
        (category) =>
          visibleIds.has(category.id) &&
          (!category.parent_id || category.parent_id === '0' || !byId.has(category.parent_id)),
      )
      .sort(compareSiblings);
    for (const root of roots) visit(root, 0);
    return treeRows;
  }, [byId, categories, childrenByParent, collapsed, filtersActive, visibleIds]);

  const totalPages = Math.max(1, Math.ceil(rows.length / pageSize));
  const currentPage = Math.min(Math.max(1, page), totalPages);
  const pagedRows = rows.slice((currentPage - 1) * pageSize, currentPage * pageSize);

  useEffect(() => {
    if (page > totalPages) setPage(totalPages);
  }, [page, totalPages]);

  const clearFilters = () => {
    setQuery('');
    setStatusFilter('all');
    setPage(1);
  };

  const toggleCollapsed = (categoryId: string) => {
    setCollapsed((current) => {
      const next = new Set(current);
      if (next.has(categoryId)) next.delete(categoryId);
      else next.add(categoryId);
      return next;
    });
  };

  const runMutation = useCallback(
    async (action: () => Promise<unknown>, successMessage: string, code: string) => {
      setBusyCode(code);
      setError(null);
      setNotice(null);
      try {
        await action();
        setNotice(successMessage);
        await load(true);
        return true;
      } catch (cause) {
        setError(errorMessage(cause));
        return false;
      } finally {
        setBusyCode(null);
      }
    },
    [load],
  );

  const toggleStatus = (record: McpServerCategoryRecord) => {
    const nextStatus = record.lifecycle_status === 'active' ? 'disabled' : 'active';
    void runMutation(
      () => updateAdminCategory(clients, record.category_code, { lifecycle_status: nextStatus }),
      copy.categories.notices.statusChanged(
        record.name,
        mcpAdminLabel(copy, 'lifecycle', nextStatus),
      ),
      record.category_code,
    );
  };

  const moveCategory = (record: McpServerCategoryRecord, direction: 'up' | 'down') => {
    void runMutation(
      () => moveAdminCategory(clients, record.category_code, direction),
      copy.categories.notices.moved(record.name),
      record.category_code,
    );
  };

  /** Tenant-wide bulk category flip in one backend statement. */
  const confirmBulkStatus = async () => {
    const target = bulkTarget;
    if (!target) return;
    setBulkSaving(true);
    setError(null);
    setNotice(null);
    try {
      const result = await setAdminCategoriesStatus(clients, { lifecycle_status: target });
      setNotice(
        copy.categories.bulk.done(
          result.updated_count,
          mcpAdminLabel(copy, 'lifecycle', target),
        ),
      );
      setBulkTarget(null);
      await load(true);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBulkSaving(false);
    }
  };

  const confirmDelete = async () => {
    const target = deleteTarget;
    if (!target) return;
    const succeeded = await runMutation(
      () => deleteAdminCategory(clients, target.category_code),
      copy.categories.notices.deleted(target.name),
      target.category_code,
    );
    if (succeeded) setDeleteTarget(null);
  };

  const siblingIndex = (record: McpServerCategoryRecord): number => {
    const parent =
      record.parent_id && record.parent_id !== '0' ? record.parent_id : '0';
    const siblings = childrenByParent.get(parent) ?? [];
    return siblings.findIndex((candidate) => candidate.id === record.id);
  };

  const statusTabs: { value: StatusTab; label: string; count: number }[] = [
    { value: 'all', label: copy.categories.statusAll, count: categories.length },
    ...(['active', 'draft', 'disabled', 'archived'] as const).map((status) => ({
      value: status as StatusTab,
      label: mcpAdminLabel(copy, 'lifecycle', status),
      count: statusCounts[status],
    })),
  ];

  return (
    <section className="embedded-fill-page">
      <PageHeader
        dense
        actions={(
          <>
            <Button
              disabled={loading || bulkSaving}
              onClick={() => setBulkTarget('active')}
              type="button"
              variant="secondary"
            >
              {copy.categories.bulk.enableAll}
            </Button>
            <Button
              disabled={loading || bulkSaving}
              onClick={() => setBulkTarget('disabled')}
              type="button"
              variant="secondary"
            >
              {copy.categories.bulk.disableAll}
            </Button>
            <Button
              disabled={loading}
              onClick={() => void load()}
              type="button"
              variant="secondary"
            >
              {copy.categories.refresh}
            </Button>
            <Button onClick={() => setEditor({ mode: 'create', parentId: '0' })} type="button">
              {copy.categories.create}
            </Button>
          </>
        )}
        description={copy.categories.description}
        title={copy.categories.title}
      />

      {notice ? (
        <div
          className="mt-3 flex items-start gap-2 rounded-lg border border-emerald-300 bg-emerald-50 px-3 py-2 text-sm text-emerald-800 dark:border-emerald-800 dark:bg-emerald-950/60 dark:text-emerald-300"
          role="status"
        >
          <span className="min-w-0 flex-1">{notice}</span>
          <button
            aria-label={copy.common.cancel}
            className="rounded p-0.5 text-emerald-700/70 hover:text-emerald-900 dark:text-emerald-300/70 dark:hover:text-emerald-100"
            onClick={() => setNotice(null)}
            type="button"
          >
            ×
          </button>
        </div>
      ) : null}

      {error ? (
        <div
          className="mt-3 flex items-start gap-2 rounded-lg border border-red-300 bg-red-50 px-3 py-2 text-sm text-red-800 dark:border-red-800 dark:bg-red-950/60 dark:text-red-300"
          role="alert"
        >
          <span className="min-w-0 flex-1">{error}</span>
          <button
            className="rounded border border-red-300 px-2 py-0.5 text-xs font-medium hover:bg-red-100 dark:border-red-800 dark:hover:bg-red-900/40"
            onClick={() => void load()}
            type="button"
          >
            {copy.categories.refresh}
          </button>
        </div>
      ) : null}

      <div className="data-surface mt-4">
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <label className="admin-field admin-field--search">
              <span className="admin-field__label">{copy.categories.searchLabel}</span>
              <input
                className="admin-control"
                onChange={(event) => {
                  setQuery(event.target.value);
                  setPage(1);
                }}
                placeholder={copy.categories.searchPlaceholder}
                value={query}
              />
            </label>
            <div className="admin-field">
              <span className="admin-field__label">{copy.categories.table.status}</span>
              <div
                aria-label={copy.categories.table.status}
                className="admin-segmented"
                role="group"
              >
                {statusTabs.map((tab) => {
                  const selected = statusFilter === tab.value;
                  return (
                    <button
                      aria-pressed={selected}
                      className="admin-segmented__item"
                      key={tab.value}
                      onClick={() => {
                        setStatusFilter(tab.value);
                        setPage(1);
                      }}
                      type="button"
                    >
                      {tab.label}
                      <span className="ml-1.5 tabular-nums">{tab.count}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
          <div className="admin-list-toolbar__actions text-xs text-slate-500 dark:text-zinc-400">
            <span>
              {filtersActive
                ? copy.categories.summary.filtered(rows.length, categories.length)
                : copy.categories.summary.total(categories.length)}
            </span>
            <span aria-hidden="true" className="text-slate-300 dark:text-zinc-700">·</span>
            <span>{copy.categories.summary.active(activeCount)}</span>
            {filtersActive ? (
              <button
                className="admin-button admin-button--ghost"
                onClick={clearFilters}
                type="button"
              >
                {copy.categories.summary.clearFilters}
              </button>
            ) : null}
          </div>
        </div>

        <div className="table-frame">
          {loading ? (
            <CategoryTableSkeleton label={copy.categories.loading} />
          ) : categories.length === 0 ? (
            <CategoryEmptyState
              actionLabel={copy.categories.empty.action}
              description={copy.categories.empty.description}
              onCreate={() => setEditor({ mode: 'create', parentId: '0' })}
              title={copy.categories.empty.title}
            />
          ) : rows.length === 0 ? (
            <CategoryEmptyState
              actionLabel={copy.categories.noResults.clear}
              description={copy.categories.noResults.description}
              onAction={clearFilters}
              title={copy.categories.noResults.title}
            />
          ) : (
            <table className="admin-list-table">
              <caption className="sr-only">{copy.categories.title}</caption>
              <thead>
                <tr>
                  <th>{copy.categories.table.category}</th>
                  <th>{copy.categories.table.code}</th>
                  <th>{copy.categories.table.parent}</th>
                  <th>{copy.categories.table.tags}</th>
                  <th>{copy.categories.table.attributes}</th>
                  <th>{copy.categories.table.sort}</th>
                  <th>{copy.categories.table.status}</th>
                  <th className="text-right">{copy.categories.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {pagedRows.map(({ record, depth, hasChildren, childCount }) => {
                  const parent =
                    record.parent_id && record.parent_id !== '0'
                      ? byId.get(record.parent_id)
                      : undefined;
                  const tags = record.tags ?? [];
                  const attributes = Object.keys(record.attributes ?? {}).length;
                  const isBusy = busyCode === record.category_code;
                  const isActive = record.lifecycle_status === 'active';
                  const index = siblingIndex(record);
                  const canMoveUp = index > 0;
                  const canMoveDown = index >= 0 && index < (childrenByParent.get(
                    record.parent_id && record.parent_id !== '0' ? record.parent_id : '0',
                  )?.length ?? 0) - 1;
                  return (
                    <tr key={record.id}>
                      <td className="align-top">
                        <div
                          className="flex items-start gap-3"
                          style={{ paddingLeft: depth > 0 ? '1.25rem' : undefined }}
                        >
                          {hasChildren ? (
                            <button
                              aria-label={
                                collapsed.has(record.id)
                                  ? copy.categories.actions.expand
                                  : copy.categories.actions.collapse
                              }
                              className="mt-1.5 inline-flex h-5 w-5 shrink-0 items-center justify-center rounded text-slate-400 hover:bg-slate-100 hover:text-slate-700 dark:hover:bg-white/5 dark:hover:text-zinc-100"
                              onClick={() => toggleCollapsed(record.id)}
                              type="button"
                            >
                              {collapsed.has(record.id) ? '▸' : '▾'}
                            </button>
                          ) : (
                            <span aria-hidden="true" className="mt-1.5 h-5 w-5 shrink-0" />
                          )}
                          <span
                            aria-hidden="true"
                            className={`inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-sm font-semibold ${avatarTone(record.category_code)}`}
                          >
                            {record.name.trim().charAt(0).toUpperCase() || '?'}
                          </span>
                          <div className="min-w-0">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="font-medium text-slate-900 dark:text-zinc-100">
                                {record.name}
                              </span>
                              {depth > 0 ? (
                                <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide text-slate-500 dark:bg-white/5 dark:text-zinc-400">
                                  {copy.categories.table.child}
                                </span>
                              ) : null}
                              {childCount > 0 ? (
                                <span className="text-[11px] text-slate-400 dark:text-zinc-500">
                                  {childCount} {copy.categories.table.child}
                                </span>
                              ) : null}
                            </div>
                            {record.description ? (
                              <p className="mt-0.5 line-clamp-2 max-w-md text-xs leading-5 text-slate-500 dark:text-zinc-400">
                                {record.description}
                              </p>
                            ) : null}
                          </div>
                        </div>
                      </td>
                      <td className="align-top">
                        <code className="rounded bg-slate-100 px-2 py-0.5 font-mono text-xs text-slate-600 dark:bg-white/5 dark:text-zinc-400">
                          {record.category_code}
                        </code>
                      </td>
                      <td className="align-top text-xs text-slate-600 dark:text-zinc-300">
                        {parent ? parent.name : copy.categories.table.topLevel}
                      </td>
                      <td className="align-top">
                        {tags.length === 0 ? (
                          <span className="text-xs text-slate-400 dark:text-zinc-500">
                            {copy.categories.table.noValue}
                          </span>
                        ) : (
                          <div className="flex flex-wrap gap-1">
                            {tags.slice(0, 2).map((tag) => (
                              <span
                                className="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] text-slate-600 dark:bg-white/5 dark:text-zinc-300"
                                key={tag}
                              >
                                {tag}
                              </span>
                            ))}
                            {tags.length > 2 ? (
                              <span className="text-[11px] text-slate-400 dark:text-zinc-500">
                                {copy.categories.table.moreTags(tags.length - 2)}
                              </span>
                            ) : null}
                          </div>
                        )}
                      </td>
                      <td className="align-top text-xs text-slate-600 dark:text-zinc-300">
                        {attributes === 0
                          ? copy.categories.table.noValue
                          : copy.categories.table.attributeCount(attributes)}
                      </td>
                      <td className="align-top tabular-nums text-slate-600 dark:text-zinc-300">
                        {record.sort_order ?? 0}
                      </td>
                      <td className="align-top">
                        <Badge tone={record.lifecycle_status === 'active' ? 'success' : 'neutral'}>
                          {mcpAdminLabel(copy, 'lifecycle', record.lifecycle_status)}
                        </Badge>
                      </td>
                      <td className="align-top">
                        <div className="flex flex-wrap justify-end gap-1.5">
                          <Button
                            disabled={isBusy}
                            onClick={() => setEditor({ mode: 'edit', record })}
                            type="button"
                            variant="secondary"
                          >
                            {copy.categories.actions.edit}
                          </Button>
                          <Button
                            disabled={isBusy}
                            onClick={() => toggleStatus(record)}
                            title={
                              isActive
                                ? copy.categories.actions.disable
                                : copy.categories.actions.enable
                            }
                            type="button"
                            variant="secondary"
                          >
                            {isActive
                              ? copy.categories.actions.disable
                              : copy.categories.actions.enable}
                          </Button>
                          <RowActionsMenu
                            disabled={isBusy}
                            items={[
                              ...(depth < MAX_DEPTH - 1
                                ? [
                                    {
                                      key: 'add-child',
                                      label: copy.categories.actions.addChild,
                                      disabled: isBusy,
                                      onSelect: () =>
                                        setEditor({ mode: 'create', parentId: record.id }),
                                    },
                                  ]
                                : []),
                              {
                                key: 'move-up',
                                label: copy.categories.actions.moveUp,
                                disabled: isBusy || !canMoveUp,
                                onSelect: () => moveCategory(record, 'up'),
                              },
                              {
                                key: 'move-down',
                                label: copy.categories.actions.moveDown,
                                disabled: isBusy || !canMoveDown,
                                onSelect: () => moveCategory(record, 'down'),
                              },
                              {
                                key: 'delete',
                                label: copy.categories.actions.delete,
                                tone: 'danger',
                                disabled: isBusy,
                                onSelect: () => setDeleteTarget(record),
                              },
                            ]}
                            label={copy.categories.actions.more}
                            testId="mcp-category"
                            trigger={({ open, toggle }) => (
                              <Button
                                aria-expanded={open}
                                aria-haspopup="menu"
                                disabled={isBusy}
                                onClick={toggle}
                                type="button"
                                variant="secondary"
                              >
                                {copy.categories.actions.more}
                              </Button>
                            )}
                          />
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
        {!loading && rows.length > 0 ? (
          <AdminListPagination
            copy={copy.pagination}
            disabled={loading}
            hasNextPage={currentPage < totalPages}
            itemCount={pagedRows.length}
            onPageChange={setPage}
            onPageSizeChange={(size) => {
              setPageSize(size);
              setPage(1);
            }}
            page={currentPage}
            pageSize={pageSize}
            totalItems={rows.length}
          />
        ) : null}
      </div>

      {editor ? (
        <AdminCategoryDrawer
          categories={categories}
          key={editor.mode === 'edit' ? `edit:${editor.record.id}` : `create:${editor.parentId}`}
          onClose={() => setEditor(null)}
          onSaved={(message) => {
            setEditor(null);
            setNotice(message);
            void load(true);
          }}
          state={editor}
        />
      ) : null}

      {deleteTarget ? (
        <ConfirmDialog
          cancelLabel={copy.common.cancel}
          confirmLabel={copy.categories.actions.delete}
          description={copy.categories.confirmDelete(deleteTarget.category_code)}
          onCancel={() => setDeleteTarget(null)}
          onConfirm={() => void confirmDelete()}
          title={copy.categories.actions.delete}
        />
      ) : null}

      {bulkTarget ? (
        <ConfirmDialog
          cancelLabel={copy.common.cancel}
          confirmLabel={
            bulkTarget === 'active' ? copy.categories.bulk.enableAll : copy.categories.bulk.disableAll
          }
          description={
            bulkTarget === 'active'
              ? copy.categories.bulk.enableAllDescription
              : copy.categories.bulk.disableAllDescription
          }
          onCancel={() => setBulkTarget(null)}
          onConfirm={() => void confirmBulkStatus()}
          title={
            bulkTarget === 'active'
              ? copy.categories.bulk.enableAllTitle
              : copy.categories.bulk.disableAllTitle
          }
        />
      ) : null}
    </section>
  );
}

function CategoryTableSkeleton({ label }: { label: string }) {
  return (
    <div
      aria-busy="true"
      aria-label={label}
      className="divide-y divide-slate-100 dark:divide-zinc-800"
    >
      {Array.from({ length: 5 }, (_, index) => (
        <div className="flex items-center gap-4 px-4 py-4" key={index}>
          <div className="h-8 w-8 animate-pulse rounded-lg bg-slate-200 dark:bg-white/10" />
          <div className="min-w-0 flex-1 space-y-2">
            <div className="h-3.5 w-1/3 animate-pulse rounded bg-slate-200 dark:bg-white/10" />
            <div className="h-3 w-2/3 animate-pulse rounded bg-slate-100 dark:bg-white/5" />
          </div>
          <div className="h-6 w-20 animate-pulse rounded-full bg-slate-100 dark:bg-white/5" />
          <div className="h-7 w-24 animate-pulse rounded bg-slate-100 dark:bg-white/5" />
        </div>
      ))}
    </div>
  );
}

function CategoryEmptyState({
  title,
  description,
  actionLabel,
  onCreate,
  onAction,
}: {
  title: string;
  description: string;
  actionLabel: string;
  onCreate?: () => void;
  onAction?: () => void;
}) {
  return (
    <div className="flex flex-col items-center justify-center px-6 py-16 text-center">
      <span className="mb-4 inline-flex h-12 w-12 items-center justify-center rounded-2xl bg-slate-100 text-lg text-slate-500 dark:bg-white/5 dark:text-zinc-400">
        ◇
      </span>
      <h3 className="text-base font-semibold text-slate-900 dark:text-zinc-100">{title}</h3>
      <p className="mt-1 max-w-md text-sm leading-6 text-slate-500 dark:text-zinc-400">
        {description}
      </p>
      {onCreate ? (
        <Button className="mt-5" onClick={onCreate} type="button">
          {actionLabel}
        </Button>
      ) : null}
      {onAction ? (
        <Button className="mt-5" onClick={onAction} type="button" variant="secondary">
          {actionLabel}
        </Button>
      ) : null}
    </div>
  );
}

function ConfirmDialog({
  title,
  description,
  confirmLabel,
  cancelLabel,
  onConfirm,
  onCancel,
}: {
  title: string;
  description: string;
  confirmLabel: string;
  cancelLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 p-4">
      <div
        aria-labelledby="mcp-category-delete-title"
        aria-modal="true"
        className="w-full max-w-md rounded-xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-white/10 dark:bg-[#17191f]"
        role="alertdialog"
      >
        <h2
          className="text-base font-semibold text-slate-900 dark:text-zinc-100"
          id="mcp-category-delete-title"
        >
          {title}
        </h2>
        <p className="mt-2 text-sm leading-6 text-slate-500 dark:text-zinc-400">{description}</p>
        <div className="mt-5 flex justify-end gap-2">
          <Button onClick={onCancel} type="button" variant="secondary">
            {cancelLabel}
          </Button>
          <Button onClick={onConfirm} type="button" variant="danger">
            {confirmLabel}
          </Button>
        </div>
      </div>
    </div>
  );
}
