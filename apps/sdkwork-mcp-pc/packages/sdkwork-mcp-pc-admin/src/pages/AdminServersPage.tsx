import { useEffect, useMemo, useState, type KeyboardEvent, type ReactNode } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { isBlank, trim } from '@sdkwork/utils';
import {
  Badge,
  Button,
  healthTone,
  normalizeAllowedRoleCodes,
  TextInput,
} from '@sdkwork/mcp-pc-commons';
import { isDrivePackageRef, isHttpMediaRef } from '@sdkwork/mcp-pc-commons/driveUri';
import {
  createMcpServerMediaImageService,
  deleteAdminServer,
  getAdminVisibilityPolicy,
  listAdminCategories,
  listAdminServers,
  setAdminServersStatus,
  useAsyncResource,
  useMCPClients,
  updateAdminServer,
  updateAdminVisibilityPolicy,
  type AdminServerListFilters,
  type McpServerCategoryRecord,
  type McpServerRecord,
} from '@sdkwork/mcp-pc-core';
import type { VisibilityPolicyRecord } from '@sdkwork/mcp-backend-sdk';

import { AdminListPagination, DEFAULT_ADMIN_LIST_PAGE_SIZE } from '../components/AdminListPagination';
import { CreateMcpServerDrawer } from '../components/CreateMcpServerDrawer.tsx';
import { RowActionsMenu } from '../components/RowActionsMenu.tsx';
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

/** Lifecycle badge tone: active is published, disabled is closed to the market. */
function lifecycleTone(status: string): 'success' | 'danger' | 'warning' | 'neutral' {
  switch (status) {
    case 'active':
      return 'success';
    case 'disabled':
    case 'deleted':
      return 'danger';
    case 'archived':
      return 'warning';
    default:
      return 'neutral';
  }
}

/** Statuses the admin lifecycle filter offers; soft-deleted rows are never listable. */
const ADMIN_LIFECYCLE_FILTERS: readonly Exclude<OwnedServer['lifecycle_status'], 'deleted'>[] = [
  'draft',
  'active',
  'disabled',
  'archived',
];

type McpMediaPreviewService = ReturnType<typeof createMcpServerMediaImageService>;

/**
 * One lazily-built preview reader for the whole page.
 *
 * A row thumbnail must not construct the Drive-backed upload service on every
 * render (or every row); the service only needs the shared Drive client, which
 * is stable for the life of the app. The first row that actually has a `drive://`
 * cover creates it, and later rows reuse it.
 */
let serverCoverPreviewService: McpMediaPreviewService | null = null;

function resolveServerCoverPreviewService(
  driveClient: Parameters<typeof createMcpServerMediaImageService>[0],
): McpMediaPreviewService {
  serverCoverPreviewService ??= createMcpServerMediaImageService(driveClient);
  return serverCoverPreviewService;
}

/**
 * Catalog cover thumbnail of one server row.
 *
 * An `http(s)` reference is directly renderable. A `drive://` reference is an
 * identity, not a URL: it is turned into a transient preview through the Drive
 * preview reader, and any failure falls back to the same placeholder a row with
 * no cover uses. The resolved URL is keyed by its source reference so a late
 * response for a previous row value can never paint the current cell.
 */
function ServerCoverThumb({ coverRef }: { coverRef: string }) {
  const clients = useMCPClients();
  const normalized = trim(coverRef);
  const isDriveRef = isDrivePackageRef(normalized);
  const [preview, setPreview] = useState<{ uri: string; url: string } | null>(null);

  useEffect(() => {
    if (!isDriveRef) {
      return undefined;
    }
    let active = true;
    resolveServerCoverPreviewService(clients.drive)
      .resolvePreview({ uri: normalized })
      .then((url) => {
        if (active && url !== null) {
          setPreview({ uri: normalized, url });
        }
      })
      .catch(() => {
        if (active) {
          setPreview(null);
        }
      });
    return () => {
      active = false;
    };
  }, [clients.drive, isDriveRef, normalized]);

  if (isHttpMediaRef(normalized)) {
    return (
      <img
        src={normalized}
        alt=""
        aria-hidden="true"
        loading="lazy"
        className="h-10 w-10 shrink-0 rounded-md border border-slate-200 object-cover dark:border-zinc-700"
      />
    );
  }
  if (isDriveRef && preview?.uri === normalized) {
    return (
      <img
        src={preview.url}
        alt=""
        aria-hidden="true"
        loading="lazy"
        className="h-10 w-10 shrink-0 rounded-md border border-slate-200 object-cover dark:border-zinc-700"
      />
    );
  }
  return (
    <span
      aria-hidden="true"
      className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-dashed border-slate-300 bg-slate-50 text-slate-400 dark:border-zinc-600 dark:bg-zinc-800 dark:text-zinc-500"
    >
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
        strokeLinejoin="round"
        className="h-5 w-5"
      >
        <rect x="3" y="5" width="18" height="14" rx="2" />
        <path d="m4 16 4.5-4.5a1.5 1.5 0 0 1 2.1 0L15 16" />
        <circle cx="15.5" cy="9.5" r="1.5" />
      </svg>
    </span>
  );
}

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
  const navigate = useNavigate();
  const [error, setError] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<OwnedServer | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [keyword, setKeyword] = useState('');
  const [categoryCode, setCategoryCode] = useState('');
  const [lifecycleFilter, setLifecycleFilter] = useState('');
  const [notice, setNotice] = useState<string | null>(null);
  const [bulkTarget, setBulkTarget] = useState<'active' | 'disabled' | null>(null);
  const [bulkSaving, setBulkSaving] = useState(false);
  const [statusSavingKey, setStatusSavingKey] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  const [policy, setPolicy] = useState<VisibilityPolicyRecord | null>(null);
  const [policySaving, setPolicySaving] = useState(false);
  const [activeView, setActiveView] = useState<AdminServersView>('catalog');
  /** Opens the curated view's create drawer from the tab strip. */
  const [featuredCreateRequest, setFeaturedCreateRequest] = useState(0);
  /** Curated-view search, rendered in the tab strip beside the create action. */
  const [featuredKeyword, setFeaturedKeyword] = useState('');

  // The management catalog is not scoped by the operator's own roles: an
  // administrator curates every server, and which roles a server is restricted
  // to is a property of the row (its role column), not a view of it.
  const listFilters = useMemo<AdminServerListFilters>(
    () => ({
      page,
      pageSize,
      ...(isBlank(trim(keyword)) ? {} : { q: trim(keyword) }),
      ...(isBlank(trim(categoryCode)) ? {} : { categoryCode: trim(categoryCode) }),
      ...(lifecycleFilter === ''
        ? {}
        : {
            lifecycleStatus:
              lifecycleFilter as Exclude<OwnedServer['lifecycle_status'], 'deleted'>,
          }),
    }),
    [page, pageSize, keyword, categoryCode, lifecycleFilter],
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

  function changeLifecycleFilter(next: string) {
    setLifecycleFilter(next);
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

  /** Single-row enable/disable: only the published/closed pair toggles. */
  async function toggleServerStatus(server: OwnedServer) {
    const next = server.lifecycle_status === 'active' ? 'disabled' : 'active';
    setStatusSavingKey(server.server_key);
    setError(null);
    setNotice(null);
    try {
      await updateAdminServer(clients, server.server_key, { lifecycle_status: next });
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setStatusSavingKey(null);
    }
  }

  /** Tenant-wide bulk flip in one backend statement, narrowed to the
   * category filter when one is selected. */
  async function confirmBulkStatus() {
    if (!bulkTarget) {
      return;
    }
    setBulkSaving(true);
    setError(null);
    try {
      const result = await setAdminServersStatus(clients, {
        lifecycle_status: bulkTarget,
        ...(isBlank(trim(categoryCode)) ? {} : { category_code: trim(categoryCode) }),
      });
      setNotice(
        copy.servers.bulk.done(result.updated_count, mcpAdminLabel(copy, 'lifecycle', bulkTarget)),
      );
      setBulkTarget(null);
      setPage(1);
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBulkSaving(false);
    }
  }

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
    setBulkTarget(null);
    setNotice(null);
    setError(null);
  }

  /** Scope phrase for the bulk confirm copy: the selected category narrows the flip. */
  const bulkScopeLabel = isBlank(trim(categoryCode))
    ? copy.servers.bulk.scopeAll
    : copy.servers.bulk.scopeCategory(trim(categoryCode));

  /*
   * One control row: the view switch on the left, the active view's primary
   * action on the right. The page title and its description were dropped — the
   * selected tab already names the view and the host breadcrumb repeats the
   * route, so a title band only cost vertical space above the table.
   *
   * Both tabs publish their create action here instead of inside the panel, so
   * switching tabs swaps one primary button in place and never moves the
   * control into a second header row above the table.
   *
   * The page-level switcher keeps curation reachable from the catalog it
   * curates. The standalone `/admin/featured` route stays mounted as well.
   */

  /**
   * Tab strip keyboard pattern (WAI-ARIA tabs, automatic activation): the
   * arrow keys move both focus and selection, Home/End jump to the ends, and
   * the roving tabindex on the tabs keeps the strip to a single tab stop.
   * Every tabbed admin page (experts, skills, plugins, MCP) ships the same
   * strip, so the key map is identical on all four.
   */
  const handleTabListKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (!['ArrowRight', 'ArrowLeft', 'Home', 'End'].includes(event.key)) {
      return;
    }
    const tabs = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]'));
    const current = tabs.findIndex((tab) => tab.getAttribute('aria-selected') === 'true');
    if (current < 0 || tabs.length === 0) {
      return;
    }
    let next = current;
    if (event.key === 'ArrowRight') {
      next = (current + 1) % tabs.length;
    } else if (event.key === 'ArrowLeft') {
      next = (current - 1 + tabs.length) % tabs.length;
    } else if (event.key === 'Home') {
      next = 0;
    } else {
      next = tabs.length - 1;
    }
    event.preventDefault();
    tabs[next]?.focus();
    tabs[next]?.click();
  };

  const pageHeader = (
    <div className="admin-page-tabs">
      <nav
        className="admin-page-tabs__list"
        role="tablist"
        aria-label={copy.servers.tabs.ariaLabel}
        onKeyDown={handleTabListKeyDown}
      >
        {ADMIN_SERVERS_VIEWS.map((view) => (
          <button
            key={view}
            id={`mcp-admin-tab-${view}`}
            type="button"
            role="tab"
            aria-selected={activeView === view}
            aria-controls={`mcp-admin-tabpanel-${view}`}
            tabIndex={activeView === view ? 0 : -1}
            className="admin-page-tabs__tab"
            onClick={() => changeView(view)}
          >
            {view === 'catalog' ? copy.servers.tabs.catalog : copy.servers.tabs.featured}
          </button>
        ))}
      </nav>
      <div className="admin-page-tabs__actions">
        {activeView === 'catalog' ? (
          <>
            <button
              type="button"
              className="admin-button admin-button--secondary"
              disabled={bulkSaving || statusSavingKey != null}
              onClick={() => setBulkTarget('active')}
            >
              {copy.servers.bulk.enableAll}
            </button>
            <button
              type="button"
              className="admin-button admin-button--secondary"
              disabled={bulkSaving || statusSavingKey != null}
              onClick={() => setBulkTarget('disabled')}
            >
              {copy.servers.bulk.disableAll}
            </button>
            <button
              type="button"
              className="admin-button admin-button--primary"
              onClick={() => setCreateOpen(true)}
            >
              {copy.servers.create}
            </button>
          </>
        ) : (
          <>
            {/* The curated list's search is a control of the tab strip, not a
                band above the table: it sits beside the tabs with the create
                action, so the table is the only thing under the strip. */}
            <TextInput
              className="admin-control w-64 min-w-0"
              value={featuredKeyword}
              onChange={(event) => setFeaturedKeyword(event.target.value)}
              placeholder={copy.featured.searchPlaceholder}
              aria-label={copy.featured.searchLabel}
            />
            <button
              type="button"
              className="admin-button admin-button--primary"
              onClick={() => setFeaturedCreateRequest((request) => request + 1)}
            >
              {copy.featured.create}
            </button>
          </>
        )}
      </div>
    </div>
  );

  if (activeView === 'featured') {
    return (
      <div className="embedded-fill-page">
        {pageHeader}
        <div
          className="admin-page-tabs__panel"
          role="tabpanel"
          id="mcp-admin-tabpanel-featured"
          aria-labelledby="mcp-admin-tab-featured"
        >
          <McpFeaturedPage
            assignableRoles={assignableRoles}
            embedded
            createRequest={featuredCreateRequest}
            onCreateRequestHandled={() => setFeaturedCreateRequest(0)}
            searchValue={featuredKeyword}
            onSearchValueChange={setFeaturedKeyword}
          />
        </div>
      </div>
    );
  }

  return (
    <div className="embedded-fill-page">
      {pageHeader}

      <div
        className="admin-page-tabs__panel"
        role="tabpanel"
        id="mcp-admin-tabpanel-catalog"
        aria-labelledby="mcp-admin-tab-catalog"
      >
      {error || loadError ? (
        <div role="alert" className="admin-alert admin-alert--error">
          {error ?? loadError ?? ''}
        </div>
      ) : null}

      {notice ? (
        <div role="status" className="admin-alert admin-alert--success">
          <span className="min-w-0 flex-1">{notice}</span>
          <button
            type="button"
            aria-label={copy.common.cancel}
            className="admin-button admin-button--ghost admin-button--icon"
            onClick={() => setNotice(null)}
          >
            ×
          </button>
        </div>
      ) : null}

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
            <label className="admin-field admin-field--compact">
              <span className="admin-field__label">
                {copy.servers.filters.lifecycleLabel}
              </span>
              <select
                className="admin-control"
                value={lifecycleFilter}
                onChange={(event) => changeLifecycleFilter(event.target.value)}
              >
                <option value="">{copy.servers.filters.allLifecycles}</option>
                {ADMIN_LIFECYCLE_FILTERS.map((status) => (
                  <option key={status} value={status}>
                    {mcpAdminLabel(copy, 'lifecycle', status)}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {/* Tenant policy: off keeps the catalog identical for every viewer; on
              narrows each restricted server to its granted IAM roles. The server
              enforces it, so this is a governance decision, not a client filter
              — but it is a single switch, so it belongs at the right end of the
              catalog's own header band beside the filters. */}
          <div className="admin-list-toolbar__actions">
            <label className="admin-policy-toggle">
              <input
                type="checkbox"
                checked={policy?.role_restriction_enabled ?? false}
                disabled={!policy || policySaving}
                onChange={(event) => {
                  void toggleRoleRestriction(event.target.checked);
                }}
              />
              <span className="admin-policy-toggle__label">
                {copy.servers.visibilityPolicy.title}
              </span>
              <span className="admin-policy-toggle__state" aria-live="polite">
                {!policy
                  ? copy.servers.visibilityPolicy.loading
                  : policySaving
                    ? copy.servers.visibilityPolicy.saving
                    : policy.role_restriction_enabled
                      ? copy.servers.visibilityPolicy.stateOn
                      : copy.servers.visibilityPolicy.stateOff}
              </span>
              <span className="admin-policy-toggle__hint">
                {policy?.role_restriction_enabled
                  ? copy.servers.visibilityPolicy.on
                  : copy.servers.visibilityPolicy.off}
              </span>
            </label>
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
                      <div className="flex items-start gap-3">
                        <ServerCoverThumb coverRef={server.cover_ref ?? ''} />
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <Link
                              to={`${serversBasePath}/${encodeURIComponent(server.server_key)}`}
                              className="font-medium text-blue-600 hover:text-blue-700 dark:text-blue-400 dark:hover:text-blue-300"
                            >
                              {server.name}
                            </Link>
                            {(server.screenshot_refs ?? []).length > 0 ? (
                              <Badge tone="neutral">
                                {copy.servers.table.screenshotCount(
                                  (server.screenshot_refs ?? []).length,
                                )}
                              </Badge>
                            ) : null}
                          </div>
                          <p className="font-mono text-xs text-slate-500 dark:text-zinc-400">{server.server_key}</p>
                        </div>
                      </div>
                    </td>
                    <td>{mcpAdminLabel(copy, 'transport', server.transport)}</td>
                    <td>
                      <Badge tone={healthTone(server.health_status)}>
                        {mcpAdminLabel(copy, 'health', server.health_status)}
                      </Badge>
                    </td>
                    <td>
                      <Badge tone={lifecycleTone(server.lifecycle_status)}>
                        {mcpAdminLabel(copy, 'lifecycle', server.lifecycle_status)}
                      </Badge>
                    </td>
                    <td>{mcpAdminLabel(copy, 'visibility', server.visibility)}</td>
                    <td>{roleSummary(copy, server.allowed_role_codes)}</td>
                      <td>
                        <div className="flex flex-wrap items-center gap-2">
                          <Button
                            disabled={statusSavingKey === server.server_key || bulkSaving}
                            onClick={() =>
                              navigate(`${serversBasePath}/${encodeURIComponent(server.server_key)}`)
                            }
                            variant="secondary"
                          >
                            {copy.servers.actions.edit}
                          </Button>
                          {server.lifecycle_status === 'active' ||
                          server.lifecycle_status === 'disabled' ? (
                            <Button
                              variant="secondary"
                              disabled={statusSavingKey === server.server_key || bulkSaving}
                              onClick={() => {
                                void toggleServerStatus(server);
                              }}
                            >
                              {server.lifecycle_status === 'active'
                                ? copy.servers.actions.disable
                                : copy.servers.actions.enable}
                            </Button>
                          ) : null}
                          <RowActionsMenu
                            disabled={statusSavingKey === server.server_key || bulkSaving}
                            items={[
                              {
                                key: 'delete',
                                label: copy.common.delete,
                                tone: 'danger',
                                onSelect: () => setDeleteTarget(server),
                              },
                            ]}
                            label={copy.servers.actions.more}
                            testId="mcp-server"
                            trigger={({ open, toggle }) => (
                              <Button
                                aria-expanded={open}
                                aria-haspopup="menu"
                                disabled={statusSavingKey === server.server_key || bulkSaving}
                                onClick={toggle}
                                variant="secondary"
                              >
                                {copy.servers.actions.more}
                              </Button>
                            )}
                          >
                            {serverActions?.(server)}
                          </RowActionsMenu>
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

      <ConfirmModal
        open={bulkTarget != null}
        title={
          bulkTarget === 'active'
            ? copy.servers.bulk.enableAllTitle
            : copy.servers.bulk.disableAllTitle
        }
        description={
          bulkTarget === 'active'
            ? copy.servers.bulk.enableAllDescription(bulkScopeLabel)
            : copy.servers.bulk.disableAllDescription(bulkScopeLabel)
        }
        confirmLabel={
          bulkTarget === 'active' ? copy.servers.bulk.enableAll : copy.servers.bulk.disableAll
        }
        cancelLabel={copy.common.cancel}
        busy={bulkSaving}
        onCancel={() => setBulkTarget(null)}
        onConfirm={() => {
          void confirmBulkStatus();
        }}
      />
    </div>
  );
}
