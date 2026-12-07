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
  /**
   * Renders the curation as the body of an owning page's tab panel.
   *
   * The tab strip of the management page already names the view and carries
   * the one primary action, so an embedded curation renders no title header —
   * it keeps only the list surface and its own empty-state action.
   */
  embedded?: boolean;
  /**
   * Incrementing counter; every change opens the create drawer once.
   *
   * The trigger belongs to the owning page's tab strip, so the request is a
   * value the owner controls rather than a callback this page calls outwards.
   */
  createRequest?: number;
  /** Acknowledges a handled request so the owner can reset its counter. */
  onCreateRequestHandled?: () => void;
  /**
   * Controlled search text.
   *
   * Supplying it moves the search field out of this page and into the owner's
   * tab strip, beside the tabs and the create action, so the curation renders
   * no control row above its table. Omitting it keeps the internal search band
   * for a standalone route.
   */
  searchValue?: string;
  /** Receives every search change while {@link searchValue} is controlled. */
  onSearchValueChange?: (next: string) => void;
}

/**
 * Featured curation for the MCP marketplace.
 *
 * A shelf is a single-item placement or an ordered collection of MCP servers.
 * The list reads the same stored curation the consuming surfaces read, and the
 * drawer replaces the whole member set through one idempotent `PUT`.
 */
export function McpFeaturedPage({
  assignableRoles,
  embedded = false,
  createRequest = 0,
  onCreateRequestHandled,
  searchValue,
  onSearchValueChange,
}: McpFeaturedPageProps = {}) {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const featuredCopy = copy.featured;
  const [keywordDraft, setKeywordDraft] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  const [editor, setEditor] = useState<FeaturedShelfEditorState | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<FeaturedShelfAdminRecord | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  function openCreate() {
    setActionError(null);
    setNotice(null);
    setEditor({ mode: 'create' });
  }

  // An owner-held request opens the create drawer, then the owner resets its
  // counter so the same token never reopens a drawer the operator closed.
  useEffect(() => {
    if (createRequest <= 0) return;
    setActionError(null);
    setNotice(null);
    setEditor({ mode: 'create' });
    onCreateRequestHandled?.();
  }, [createRequest, onCreateRequestHandled]);

  const keyword = searchValue ?? keywordDraft;
  const searchQuery = trim(keyword);

  // A new search rewrites the result set, so the page returns to its first
  // result during the same render instead of fetching the old page against the
  // new query first (the documented "adjust state when a prop changes" form).
  const [searchAtLastPageReset, setSearchAtLastPageReset] = useState(keyword);
  if (keyword !== searchAtLastPageReset) {
    setSearchAtLastPageReset(keyword);
    setPage(1);
  }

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

  function changeKeyword(next: string) {
    setKeywordDraft(next);
    onSearchValueChange?.(next);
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

  const content = (
    <>
      {/* The tab strip of the management page already names the view and owns
          the create action while this curation is embedded; only the standalone
          `/admin/featured` route renders its own title band. */}
      {embedded ? null : (
        <PageHeader
          dense
          title={featuredCopy.title}
          description={featuredCopy.description}
          actions={(
            <Button type="button" onClick={openCreate}>
              {featuredCopy.create}
            </Button>
          )}
        />
      )}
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
        {/* A controlled search lives in the owner's tab strip; only a
            standalone mount keeps the field in its own band above the table. */}
        {searchValue === undefined ? (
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
        ) : null}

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
                  onClick={openCreate}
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
    </>
  );

  if (embedded) return content;
  return <div className="embedded-fill-page">{content}</div>;
}

/** Alias used by hosts that name pages the same way as the server admin pages. */
export { McpFeaturedPage as AdminFeaturedPage };
