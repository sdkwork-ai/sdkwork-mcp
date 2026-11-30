import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Link } from 'react-router-dom';
import { isBlank, trim } from '@sdkwork/utils';
import {
  Badge,
  Button,
  healthTone,
  normalizeAllowedRoleCodes,
  PageHeader,
  TextInput,
} from '@sdkwork/mcp-pc-commons';
import {
  deleteAdminServer,
  getAdminVisibilityPolicy,
  listAdminCategories,
  listAdminServers,
  useAsyncResource,
  useMCPClients,
  updateAdminVisibilityPolicy,
  type AdminServerListFilters,
  type McpServerCategoryRecord,
  type McpServerRecord,
} from '@sdkwork/mcp-pc-core';
import type { VisibilityPolicyRecord } from '@sdkwork/mcp-backend-sdk';

import { AdminListPagination, DEFAULT_ADMIN_LIST_PAGE_SIZE } from '../components/AdminListPagination';
import { CreateMcpServerDrawer } from '../components/CreateMcpServerDrawer.tsx';
import { ConfirmModal } from '../components/SurfaceOverlay.tsx';
import { mcpAdminLabel, useMcpAdminCopy, type McpAdminCopy } from '../copy/mcpAdminCopy';
import { useMcpAdminServersBasePath } from '../routeContext';
import { McpFeaturedPage } from './AdminFeaturedPage';

/** Role column summary: an empty assignment means every role. */
function roleSummary(copy: McpAdminCopy, codes: readonly string[] | null | undefined): string {
  const allowed = normalizeAllowedRoleCodes(codes ?? []);
  return allowed.length === 0 ? copy.servers.table.allRoles : allowed.join(', ');
}

/** One row of the admin server inventory, as the list endpoint returns it. */
type OwnedServer = McpServerRecord;

/**
 * Active category options for the filter select.
 *
 * A category can be retired after it was selected; retaining the selected
 * value as an option keeps the select from rendering blank while the server
 * list stays filtered by that code.
 */
function activeCategoryOptions(
  categories: readonly McpServerCategoryRecord[] | null | undefined,
  selected: string,
): { value: string; label: string }[] {
  const rows = categories ?? [];
  const options = rows
    .filter((category) => category.lifecycle_status === 'active')
    .slice()
    .sort((left, right) => (left.sort_order ?? 0) - (right.sort_order ?? 0))
    .map((category) => ({ value: category.category_code, label: category.name }));
  if (selected.length > 0 && !options.some((option) => option.value === selected)) {
    const retained = rows.find((category) => category.category_code === selected);
    options.push({ value: selected, label: retained?.name ?? selected });
  }
  return options;
}

/** Data-scope selector of the catalog list; `mine` = the operator's roles. */
type RoleScope = 'all' | 'mine';

/** Top-level view of the MCP administration page. */
type AdminServersView = 'catalog' | 'featured';

const ADMIN_SERVERS_VIEWS: readonly AdminServersView[] = ['catalog', 'featured'];

export interface AdminServersPageProps {
  /**
   * IAM role codes of the signed-in operator, supplied by the composing host.
   *
   * The page offers the catalog's role-scope switch with them: `All data`
   * lists the whole tenant registry, `My roles` keeps the servers this
   * operator can reach. Without role codes the switch stays on `All data`,
   * because a scope the host cannot name would silently empty the table.
   */
  roleCodes?: readonly string[];
  /** Tenant IAM role catalog supplied by the host. */
  assignableRoles?: readonly { code: string; label: string }[];
  /**
   * Host-provided curated-placement actions for one server row.
   *
   * "Set featured" and "add to collection" are console-level placements owned
   * by the composing host, so the catalog renders the slot it fills instead of
   * reaching into another package's transport.
   */
  serverActions?: (server: McpServerRecord) => ReactNode;
}

export function AdminServersPage({
  roleCodes = [],
  assignableRoles,
  serverActions,
}: AdminServersPageProps = {}) {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const serversBasePath = useMcpAdminServersBasePath();
  const [error, setError] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<OwnedServer | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [keyword, setKeyword] = useState('');
  const [categoryCode, setCategoryCode] = useState('');
  const [roleScope, setRoleScope] = useState<RoleScope>('all');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  const [policy, setPolicy] = useState<VisibilityPolicyRecord | null>(null);
  const [policySaving, setPolicySaving] = useState(false);
  const [activeView, setActiveView] = useState<AdminServersView>('catalog');

  const usableRoleCodes = useMemo(
    () => roleCodes.map((code) => trim(code)).filter((code) => !isBlank(code)),
    [roleCodes],
  );
  const roleScopeCodes = roleScope === 'mine' ? [...usableRoleCodes].sort().join(',') : '';
  const listFilters = useMemo<AdminServerListFilters>(
    () => ({
      page,
      pageSize,
      ...(isBlank(trim(keyword)) ? {} : { q: trim(keyword) }),
      ...(isBlank(trim(categoryCode)) ? {} : { categoryCode: trim(categoryCode) }),
      ...(isBlank(roleScopeCodes) ? {} : { roleCodes: roleScopeCodes }),
    }),
    [page, pageSize, keyword, categoryCode, roleScopeCodes],
  );

  const { data: serverPage, error: loadError, loading, reload } = useAsyncResource(
    () => listAdminServers(clients, listFilters),
    [clients, listFilters],
  );
  const { data: categories } = useAsyncResource(
    () => listAdminCategories(clients),
    [clients],
  );

  useEffect(() => {
    let active = true;
    getAdminVisibilityPolicy(clients)
      .then((record) => {
        if (active) setPolicy(record);
      })
      .catch((cause: unknown) => {
        if (active) setError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      active = false;
    };
  }, [clients]);

  async function toggleRoleRestriction(enabled: boolean) {
    if (!policy) return;
    setPolicySaving(true);
    setError(null);
    try {
      setPolicy(
        await updateAdminVisibilityPolicy(clients, {
          role_restriction_enabled: enabled,
          expected_version: policy.version,
        }),
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setPolicySaving(false);
    }
  }

  const servers = serverPage?.items ?? null;
  const totalItems = Number(serverPage?.pageInfo.totalItems ?? 0);
  const totalPages = Math.max(1, Math.ceil(totalItems / pageSize));

  // A filter or page-size change rewrites the result set, so the page the
  // operator was reading no longer means the same rows: restart at page 1.
  // Resetting next to the state it narrows keeps it to one request per change;
  // a reset effect would first refetch the old page against the new query.
  function changeKeyword(next: string) {
    setKeyword(next);
    setPage(1);
  }

  function changeCategoryCode(next: string) {
    setCategoryCode(next);
    setPage(1);
  }

  function changeRoleScope(next: RoleScope) {
    setRoleScope(next);
    setPage(1);
  }

  function changePageSize(next: number) {
    setPageSize(next);
    setPage(1);
  }

  // Deleting the last row of the last page shrinks the result set below the
  // current page. Clamping after a load keeps the table from reporting an empty
  // page; the guard makes the effect converge instead of looping.
  useEffect(() => {
    if (page > totalPages) {
      setPage(totalPages);
    }
  }, [page, totalPages]);

  async function confirmDelete() {
    if (!deleteTarget) {
      return;
    }
    setDeleting(true);
    setError(null);
    try {
      await deleteAdminServer(clients, deleteTarget.server_key);
      setDeleteTarget(null);
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setDeleting(false);
    }
  }

  // Switching views dismisses catalog overlays so a drawer opened for the list
  // never reappears when the operator returns, and a stale error does not leak
  // into the curated view.
  function changeView(view: AdminServersView) {
    setActiveView(view);
    setCreateOpen(false);
    setDeleteTarget(null);
    setError(null);
  }

  const header = (
    <PageHeader dense
      title={copy.servers.title}
      description={copy.servers.description}
      actions={activeView === 'catalog' ? (
        <Button type="button" onClick={() => setCreateOpen(true)}>
          {copy.servers.create}
        </Button>
      ) : undefined}
    />
  );

  // The page-level switcher keeps curation reachable from the catalog it
  // curates. The standalone `/admin/featured` route stays mounted as well.
  const viewTabs = (
    <div
      className="flex flex-wrap items-center gap-1"
      role="group"
      aria-label={copy.servers.tabs.ariaLabel}
    >
      {ADMIN_SERVERS_VIEWS.map((view) => (
        <button
          key={view}
          type="button"
          aria-pressed={activeView === view}
          className={
            activeView === view
              ? 'rounded-lg bg-blue-600 px-3 py-1.5 text-sm font-medium text-white'
              : 'rounded-lg px-3 py-1.5 text-sm font-medium text-slate-600 hover:bg-slate-100 dark:text-zinc-300 dark:hover:bg-zinc-800'
          }
          onClick={() => changeView(view)}
        >
          {view === 'catalog' ? copy.servers.tabs.catalog : copy.servers.tabs.featured}
        </button>
      ))}
    </div>
  );

  if (activeView === 'featured') {
    return (
      <div className="embedded-fill-page">
        {header}
        {viewTabs}
        <McpFeaturedPage assignableRoles={assignableRoles} />
      </div>
    );
  }

  return (
    <div className="embedded-fill-page">
      {header}
      {viewTabs}
      {error || loadError ? (
        <div role="alert" className="admin-alert admin-alert--error">
          {error ?? loadError ?? ''}
        </div>
      ) : null}

      <div className="rounded-lg border border-slate-200 bg-white p-4 dark:border-zinc-700 dark:bg-zinc-900">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
              {copy.servers.visibilityPolicy.title}
            </h2>
            <p className="mt-1 text-xs text-slate-500 dark:text-zinc-400">
              {!policy
                ? copy.servers.visibilityPolicy.loading
                : policy.role_restriction_enabled
                  ? copy.servers.visibilityPolicy.on
                  : copy.servers.visibilityPolicy.off}
            </p>
          </div>
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={policy?.role_restriction_enabled ?? false}
              disabled={!policy || policySaving}
              onChange={(event) => {
                void toggleRoleRestriction(event.target.checked);
              }}
            />
            <span>
              {policySaving
                ? copy.servers.visibilityPolicy.saving
                : copy.servers.visibilityPolicy.toggle}
            </span>
          </label>
        </div>
      </div>

      <div className="data-surface">
        {/* Catalog filters: keyword, category, and the operator's role scope.
            They narrow the list endpoint itself, so the totals and the visible
            rows agree, and the four AI-foundation catalogs read consistently.
            They are the table card's header band (`.admin-list-toolbar`), not a
            floating row above the card. */}
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <label className="admin-field admin-field--search">
              <span className="admin-field__label">
                {copy.servers.filters.keywordLabel}
              </span>
              <TextInput
                className="admin-control"
                value={keyword}
                onChange={(event) => changeKeyword(event.target.value)}
                placeholder={copy.servers.filters.keywordPlaceholder}
              />
            </label>
            <label className="admin-field admin-field--compact">
              <span className="admin-field__label">
                {copy.servers.filters.categoryLabel}
              </span>
              <select
                className="admin-control"
                value={categoryCode}
                onChange={(event) => changeCategoryCode(event.target.value)}
              >
                <option value="">{copy.servers.filters.allCategories}</option>
                {activeCategoryOptions(categories, categoryCode).map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
            <div className="admin-field">
              <span className="admin-field__label">
                {copy.servers.filters.roleScopeLabel}
              </span>
              <div
                className="admin-segmented"
                role="group"
                aria-label={copy.servers.filters.roleScopeLabel}
              >
                {(['all', 'mine'] as const).map((scope) => {
                  const disabled = scope === 'mine' && usableRoleCodes.length === 0;
                  return (
                    <button
                      key={scope}
                      type="button"
                      className="admin-segmented__item"
                      aria-pressed={roleScope === scope}
                      disabled={disabled}
                      title={disabled ? copy.servers.filters.roleScopeUnavailable : undefined}
                      onClick={() => changeRoleScope(scope)}
                    >
                      {scope === 'all'
                        ? copy.servers.filters.roleScopeAll
                        : copy.servers.filters.roleScopeMine}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </div>

        <div className="table-frame">
          {loading && !servers ? (
            <p className="admin-list-state">{copy.servers.loading}</p>
          ) : !servers || servers.length === 0 ? (
            <div className="empty-state">
              <h3>{copy.servers.empty.title}</h3>
              <p>{copy.servers.empty.description}</p>
              <button type="button" className="skills-console-primary" onClick={() => setCreateOpen(true)}>
                {copy.servers.empty.action}
              </button>
            </div>
          ) : (
            <table className="admin-list-table min-w-full">
              <thead>
                <tr>
                  <th>{copy.servers.table.server}</th>
                  <th>{copy.servers.table.transport}</th>
                  <th>{copy.servers.table.health}</th>
                  <th>{copy.servers.table.lifecycle}</th>
                  <th>{copy.servers.table.visibility}</th>
                  <th>{copy.servers.table.roles}</th>
                  <th>{copy.servers.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {servers.map((server) => (
                  <tr key={server.id}>
                    <td>
                      <Link
                        to={`${serversBasePath}/${encodeURIComponent(server.server_key)}`}
                        className="font-medium text-blue-600 hover:text-blue-700 dark:text-blue-400 dark:hover:text-blue-300"
                      >
                        {server.name}
                      </Link>
                      <p className="font-mono text-xs text-slate-500 dark:text-zinc-400">{server.server_key}</p>
                    </td>
                    <td>{mcpAdminLabel(copy, 'transport', server.transport)}</td>
                    <td>
                      <Badge tone={healthTone(server.health_status)}>
                        {mcpAdminLabel(copy, 'health', server.health_status)}
                      </Badge>
                    </td>
                    <td>{mcpAdminLabel(copy, 'lifecycle', server.lifecycle_status)}</td>
                    <td>{mcpAdminLabel(copy, 'visibility', server.visibility)}</td>
                    <td>{roleSummary(copy, server.allowed_role_codes)}</td>
                    <td>
                      <div className="flex flex-wrap items-center gap-2">
                        {serverActions?.(server)}
                        <Button variant="danger" onClick={() => setDeleteTarget(server)}>
                          {copy.common.delete}
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
        {servers && servers.length > 0 ? (
          <AdminListPagination
            page={page}
            pageSize={pageSize}
            itemCount={servers.length}
            totalItems={totalItems}
            hasNextPage={page * pageSize < totalItems}
            copy={copy.pagination}
            disabled={loading}
            onPageChange={setPage}
            onPageSizeChange={changePageSize}
          />
        ) : null}
      </div>

      {createOpen ? (
        <CreateMcpServerDrawer
          categories={categories ?? []}
          assignableRoles={assignableRoles}
          onClose={() => setCreateOpen(false)}
          onCreated={async () => {
            setCreateOpen(false);
            await reload();
          }}
        />
      ) : null}

      <ConfirmModal
        open={deleteTarget != null}
        title={copy.servers.delete.title}
        description={copy.servers.delete.description(deleteTarget?.name ?? '')}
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
