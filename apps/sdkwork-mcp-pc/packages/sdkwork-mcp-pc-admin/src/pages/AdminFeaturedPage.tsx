import { useEffect, useMemo, useState } from 'react';

import { isBlank, trim } from '@sdkwork/utils';
import {
  Badge,
  Button,
  normalizeAllowedRoleCodes,
  PageHeader,
  TextInput,
  type McpAssignableRole,
} from '@sdkwork/mcp-pc-commons';
import {
  deleteAdminFeaturedShelf,
  listAdminFeaturedServerCandidates,
  listAdminFeaturedShelves,
  useAsyncResource,
  useMCPClients,
  type FeaturedShelfAdminRecord,
} from '@sdkwork/mcp-pc-core';

import {
  AdminListPagination,
  DEFAULT_ADMIN_LIST_PAGE_SIZE,
} from '../components/AdminListPagination';
import {
  FeaturedShelfDrawer,
  type FeaturedShelfEditorState,
} from '../components/FeaturedShelfDrawer';
import { ConfirmModal } from '../components/SurfaceOverlay';
import { mcpAdminLabel, useMcpAdminCopy, type McpAdminCopy } from '../copy/mcpAdminCopy';

/** Role column summary: an empty assignment means every role. */
function roleSummary(copy: McpAdminCopy, codes: readonly string[] | null | undefined): string {
  const allowed = normalizeAllowedRoleCodes(codes ?? []);
  return allowed.length === 0 ? copy.featured.table.allRoles : allowed.join(', ');
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export interface McpFeaturedPageProps {
  /** Tenant IAM role catalog supplied by the host. */
  assignableRoles?: readonly McpAssignableRole[];
}

/**
 * Featured curation for the MCP marketplace.
 *
 * A shelf is a single-item placement or an ordered collection of MCP servers.
 * The list reads the same stored curation the consuming surfaces read, and the
 * drawer replaces the whole member set through one idempotent `PUT`.
 */
export function McpFeaturedPage({ assignableRoles }: McpFeaturedPageProps = {}) {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const featuredCopy = copy.featured;
  const [keyword, setKeyword] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  const [editor, setEditor] = useState<FeaturedShelfEditorState | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<FeaturedShelfAdminRecord | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const searchQuery = trim(keyword);
  const listFilters = useMemo(
    () => ({ page, pageSize, ...(isBlank(searchQuery) ? {} : { q: searchQuery }) }),
    [page, pageSize, searchQuery],
  );

  const {
    data: shelfPage,
    error: loadError,
    loading,
    reload,
  } = useAsyncResource(() => listAdminFeaturedShelves(clients, listFilters), [
    clients,
    listFilters,
  ]);
  const { data: candidates, error: candidatesError } = useAsyncResource(
    () => listAdminFeaturedServerCandidates(clients),
    [clients],
  );

  const shelves = shelfPage?.items ?? null;
  const totalItems = Number(shelfPage?.pageInfo.totalItems ?? 0);
  const totalPages = Math.max(1, Math.ceil(totalItems / pageSize));

  // Deleting the last row of the last page shrinks the result set below the
  // current page; clamping after a load keeps the table from reporting an empty
  // page, and the guard makes the effect converge instead of looping.
  useEffect(() => {
    if (page > totalPages) {
      setPage(totalPages);
    }
  }, [page, totalPages]);

  // A keyword or page-size change rewrites the result set, so restart at page 1
  // next to the state that narrows it (a reset effect would refetch the old page).
  function changeKeyword(next: string) {
    setKeyword(next);
    setPage(1);
  }

  function changePageSize(next: number) {
    setPageSize(next);
    setPage(1);
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setDeleting(true);
    setActionError(null);
    setNotice(null);
    try {
      await deleteAdminFeaturedShelf(clients, deleteTarget.shelfCode);
      setNotice(featuredCopy.notices.deleted(deleteTarget.title));
      setDeleteTarget(null);
      await reload();
    } catch (cause) {
      setActionError(errorMessage(cause));
    } finally {
      setDeleting(false);
    }
  }

  async function handleSaved(record: FeaturedShelfAdminRecord) {
    const created = editor?.mode !== 'edit';
    setEditor(null);
    setActionError(null);
    setNotice(
      created
        ? featuredCopy.notices.created(record.title)
        : featuredCopy.notices.updated(record.title),
    );
    await reload();
  }

  return (
    <div className="embedded-fill-page">
      <PageHeader
        dense
        title={featuredCopy.title}
        description={featuredCopy.description}
        actions={(
          <Button type="button" onClick={() => setEditor({ mode: 'create' })}>
            {featuredCopy.create}
          </Button>
        )}
      />
      {actionError || loadError || candidatesError ? (
        <div role="alert" className="admin-alert admin-alert--error">
          {actionError ?? loadError ?? candidatesError ?? ''}
        </div>
      ) : null}
      {notice ? (
        <div role="status" className="admin-alert">
          {notice}
        </div>
      ) : null}

      <div className="data-surface">
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <label className="admin-field admin-field--search">
              <span className="admin-field__label">{featuredCopy.searchLabel}</span>
              <TextInput
                className="admin-control"
                value={keyword}
                onChange={(event) => changeKeyword(event.target.value)}
                placeholder={featuredCopy.searchPlaceholder}
              />
            </label>
          </div>
        </div>

        <div className="table-frame">
          {loading && !shelves ? (
            <p className="admin-list-state">{featuredCopy.loading}</p>
          ) : !shelves || shelves.length === 0 ? (
            <div className="empty-state">
              <h3>
                {isBlank(searchQuery)
                  ? featuredCopy.empty.title
                  : featuredCopy.noResults.title}
              </h3>
              <p>
                {isBlank(searchQuery)
                  ? featuredCopy.empty.description
                  : featuredCopy.noResults.description}
              </p>
              {isBlank(searchQuery) ? (
                <button
                  type="button"
                  className="skills-console-primary"
                  onClick={() => setEditor({ mode: 'create' })}
                >
                  {featuredCopy.empty.action}
                </button>
              ) : (
                <button
                  type="button"
                  className="skills-console-primary"
                  onClick={() => changeKeyword('')}
                >
                  {featuredCopy.noResults.clear}
                </button>
              )}
            </div>
          ) : (
            <table className="admin-list-table min-w-full">
              <thead>
                <tr>
                  <th>{featuredCopy.table.shelf}</th>
                  <th>{featuredCopy.table.kind}</th>
                  <th>{featuredCopy.table.members}</th>
                  <th>{featuredCopy.table.sort}</th>
                  <th>{featuredCopy.table.visibility}</th>
                  <th>{featuredCopy.table.roles}</th>
                  <th>{featuredCopy.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {shelves.map((shelf) => (
                  <tr key={shelf.shelfCode}>
                    <td>
                      <p className="font-medium text-slate-900 dark:text-zinc-100">
                        {shelf.title}
                      </p>
                      <p className="font-mono text-xs text-slate-500 dark:text-zinc-400">
                        {shelf.shelfCode}
                      </p>
                    </td>
                    <td>
                      <Badge tone={shelf.kind === 'item' ? 'brand' : 'neutral'}>
                        {mcpAdminLabel(copy, 'featuredKind', shelf.kind)}
                      </Badge>
                    </td>
                    <td>{featuredCopy.table.memberCount(shelf.items.length)}</td>
                    <td>{shelf.sortOrder ?? 0}</td>
                    <td>{mcpAdminLabel(copy, 'visibility', shelf.visibility)}</td>
                    <td>{roleSummary(copy, shelf.allowedRoleCodes)}</td>
                    <td>
                      <div className="flex flex-wrap gap-1">
                        <Button
                          variant="secondary"
                          onClick={() => setEditor({ mode: 'edit', record: shelf })}
                        >
                          {featuredCopy.actions.edit}
                        </Button>
                        <Button variant="danger" onClick={() => setDeleteTarget(shelf)}>
                          {featuredCopy.actions.delete}
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
        {shelves && shelves.length > 0 ? (
          <AdminListPagination
            page={page}
            pageSize={pageSize}
            itemCount={shelves.length}
            totalItems={totalItems}
            hasNextPage={page * pageSize < totalItems}
            copy={featuredCopy.pagination}
            disabled={loading}
            onPageChange={setPage}
            onPageSizeChange={changePageSize}
          />
        ) : null}
      </div>

      {editor ? (
        <FeaturedShelfDrawer
          state={editor}
          candidates={candidates ?? []}
          assignableRoles={assignableRoles}
          onClose={() => setEditor(null)}
          onSaved={handleSaved}
        />
      ) : null}

      <ConfirmModal
        open={deleteTarget != null}
        title={featuredCopy.actions.delete}
        description={featuredCopy.confirmDelete(deleteTarget?.title ?? '')}
        confirmLabel={copy.common.delete}
        cancelLabel={copy.common.cancel}
        busy={deleting}
        onCancel={() => setDeleteTarget(null)}
        onConfirm={() => {
          void confirmDelete();
        }}
      />
    </div>
  );
}

/** Alias used by hosts that name pages the same way as the server admin pages. */
export { McpFeaturedPage as AdminFeaturedPage };
