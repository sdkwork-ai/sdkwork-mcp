import { useMemo, useState, type FormEvent } from 'react';

import { isBlank, trim } from '@sdkwork/utils';
import {
  Button,
  Field,
  normalizeAllowedRoleCodes,
  RoleMultiSelect,
  SelectInput,
  TextArea,
  TextInput,
  type McpAssignableRole,
} from '@sdkwork/mcp-pc-commons';
import {
  upsertAdminFeaturedShelf,
  useMCPClients,
  type FeaturedShelfAdminRecord,
  type McpServerRecord,
  type UpsertFeaturedShelfCommand,
} from '@sdkwork/mcp-pc-core';

import { useMcpAdminCopy } from '../copy/mcpAdminCopy';
import { SurfaceDrawer } from './SurfaceOverlay';

const SHELF_CODE_PATTERN = /^[a-z0-9][a-z0-9_-]{1,127}$/;
const ARTWORK_URL_PATTERN = /^https?:\/\/\S+$/i;
const MAX_SORT_ORDER = 9999;
const VISIBILITIES = ['private', 'organization', 'tenant', 'public'] as const;
type ShelfVisibility = (typeof VISIBILITIES)[number];
type ShelfKind = 'item' | 'collection';

/** Member row of the drawer; `sortOrder` is derived from the row order. */
interface MemberRow {
  /** MCP `serverKey`; unique inside a shelf, so it is also the row key. */
  itemKey: string;
  /** Optional copy that overrides the server name on this shelf. */
  displayName: string;
  displayDescription: string;
  /** Whether a one-click collection install includes this member. */
  installWithCollection: boolean;
}

interface FormValues {
  shelfCode: string;
  kind: ShelfKind;
  title: string;
  description: string;
  artworkUrl: string;
  sortOrder: string;
  visibility: ShelfVisibility;
  allowedRoleCodes: string[];
  members: MemberRow[];
}

export type FeaturedShelfEditorState =
  | { mode: 'create' }
  | { mode: 'edit'; record: FeaturedShelfAdminRecord };

export interface FeaturedShelfDrawerProps {
  state: FeaturedShelfEditorState;
  /** MCP servers selectable as shelf members. */
  candidates: readonly McpServerRecord[];
  /** Tenant IAM role catalog supplied by the host. */
  assignableRoles?: readonly McpAssignableRole[];
  onClose: () => void;
  onSaved: (record: FeaturedShelfAdminRecord) => void | Promise<void>;
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

function asVisibility(value: string | undefined): ShelfVisibility {
  return VISIBILITIES.includes(value as ShelfVisibility)
    ? (value as ShelfVisibility)
    : 'public';
}

function initialValues(state: FeaturedShelfEditorState): FormValues {
  if (state.mode === 'edit') {
    const record = state.record;
    return {
      shelfCode: record.shelfCode,
      kind: record.kind,
      title: record.title,
      description: record.description ?? '',
      artworkUrl: record.artworkUrl ?? '',
      sortOrder: String(record.sortOrder ?? 0),
      visibility: asVisibility(record.visibility),
      allowedRoleCodes: [...(record.allowedRoleCodes ?? [])],
      members: [...(record.items ?? [])]
        .sort(
          (left, right) =>
            (left.sortOrder ?? 0) - (right.sortOrder ?? 0) ||
            left.itemKey.localeCompare(right.itemKey),
        )
        .map((item) => ({
          itemKey: item.itemKey,
          displayName: item.displayName ?? '',
          displayDescription: item.displayDescription ?? '',
          installWithCollection: item.installWithCollection ?? true,
        })),
    };
  }
  return {
    shelfCode: '',
    kind: 'item',
    title: '',
    description: '',
    artworkUrl: '',
    sortOrder: '0',
    visibility: 'public',
    allowedRoleCodes: [],
    members: [],
  };
}

/**
 * Create/edit drawer for one curated MCP shelf.
 *
 * The backend replaces the whole member set on `PUT`, so the drawer always sends
 * the complete list it shows: reordering, removing and re-adding a member are the
 * same request.
 */
export function FeaturedShelfDrawer({
  state,
  candidates,
  assignableRoles,
  onClose,
  onSaved,
}: FeaturedShelfDrawerProps) {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const drawerCopy = copy.featured.drawer;
  const editing = state.mode === 'edit' ? state.record : null;
  const [values, setValues] = useState<FormValues>(() => initialValues(state));
  const [pick, setPick] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const byKey = useMemo(
    () => new Map(candidates.map((server) => [server.server_key, server])),
    [candidates],
  );
  const available = useMemo(
    () =>
      candidates.filter(
        (server) => !values.members.some((member) => member.itemKey === server.server_key),
      ),
    [candidates, values.members],
  );

  function setValue<K extends keyof FormValues>(key: K, value: FormValues[K]) {
    setValues((current) => ({ ...current, [key]: value }));
  }

  function setKind(kind: ShelfKind) {
    setValues((current) => ({ ...current, kind }));
    setError(null);
  }

  /** Swaps a member with its neighbour and keeps the row identities. */
  function moveMember(index: number, direction: -1 | 1) {
    const target = index + direction;
    if (target < 0 || target >= values.members.length) return;
    setValues((current) => {
      const members = [...current.members];
      const [row] = members.splice(index, 1);
      if (!row) return current;
      members.splice(target, 0, row);
      return { ...current, members };
    });
  }

  function removeMember(index: number) {
    setValues((current) => ({
      ...current,
      members: current.members.filter((_, position) => position !== index),
    }));
  }

  function updateMember(index: number, patch: Partial<Omit<MemberRow, 'itemKey'>>) {
    setValues((current) => ({
      ...current,
      members: current.members.map((member, position) =>
        position === index ? { ...member, ...patch } : member,
      ),
    }));
  }

  function addMember() {
    if (isBlank(pick)) return;
    if (values.members.some((member) => member.itemKey === pick)) {
      setError(drawerCopy.errors.duplicateMember);
      return;
    }
    if (values.kind === 'item' && values.members.length >= 1) {
      setError(drawerCopy.errors.itemMembers);
      return;
    }
    setValues((current) => ({
      ...current,
      members: [
        ...current.members,
        {
          itemKey: pick,
          displayName: '',
          displayDescription: '',
          installWithCollection: true,
        },
      ],
    }));
    setPick('');
    setError(null);
  }

  function validationError(): string | null {
    const code = trim(values.shelfCode);
    if (isBlank(code)) return drawerCopy.errors.codeRequired;
    if (!editing && !SHELF_CODE_PATTERN.test(code)) return drawerCopy.errors.codeInvalid;
    if (isBlank(trim(values.title))) return drawerCopy.errors.titleRequired;
    const sortOrder = Number(values.sortOrder);
    if (
      !Number.isInteger(sortOrder) ||
      sortOrder < 0 ||
      sortOrder > MAX_SORT_ORDER
    ) {
      return drawerCopy.errors.sortInvalid;
    }
    const artworkUrl = trim(values.artworkUrl);
    if (!isBlank(artworkUrl) && !ARTWORK_URL_PATTERN.test(artworkUrl)) {
      return drawerCopy.errors.artworkInvalid;
    }
    if (values.members.length === 0) return drawerCopy.errors.membersRequired;
    if (values.kind === 'item' && values.members.length !== 1) {
      return drawerCopy.errors.itemMembers;
    }
    const keys = new Set(values.members.map((member) => member.itemKey));
    if (keys.size !== values.members.length) return drawerCopy.errors.duplicateMember;
    return null;
  }

  function command(): UpsertFeaturedShelfCommand {
    const description = trim(values.description);
    const artworkUrl = trim(values.artworkUrl);
    return {
      scope: 'mcp',
      shelfCode: trim(values.shelfCode),
      kind: values.kind,
      title: trim(values.title),
      ...(isBlank(description) ? {} : { description }),
      titleLocales: {},
      descriptionLocales: {},
      ...(isBlank(artworkUrl) ? {} : { artworkUrl }),
      sortOrder: Number(values.sortOrder),
      visibility: values.visibility,
      allowedRoleCodes: normalizeAllowedRoleCodes(values.allowedRoleCodes),
      members: values.members.map((member, index) => ({
        itemKey: member.itemKey,
        sortOrder: index * 10,
        installWithCollection:
          values.kind === 'item' ? true : member.installWithCollection,
        displayName: isBlank(member.displayName) ? null : trim(member.displayName),
        displayDescription: isBlank(member.displayDescription)
          ? null
          : trim(member.displayDescription),
      })),
    };
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const invalid = validationError();
    if (invalid) {
      setError(invalid);
      return;
    }
    setSaving(true);
    setError(null);
    try {
      const saved = await upsertAdminFeaturedShelf(
        clients,
        trim(values.shelfCode),
        command(),
      );
      await onSaved(saved);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <SurfaceDrawer
      open
      title={
        editing
          ? drawerCopy.editTitle(editing.title)
          : drawerCopy.createTitle
      }
      description={
        editing ? drawerCopy.editSubtitle(editing.shelfCode) : drawerCopy.createSubtitle
      }
      onClose={onClose}
      footer={(
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            {drawerCopy.cancel}
          </Button>
          <Button type="submit" form="featured-shelf-form" disabled={saving}>
            {saving ? drawerCopy.saving : editing ? drawerCopy.save : drawerCopy.create}
          </Button>
        </>
      )}
    >
      <form id="featured-shelf-form" className="grid gap-5" onSubmit={handleSubmit}>
        {error ? (
          <div role="alert" className="admin-alert admin-alert--error">
            {error}
          </div>
        ) : null}

        <section className="grid gap-3">
          <header>
            <h4 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
              {drawerCopy.sections.identityTitle}
            </h4>
            <p className="mt-1 text-xs text-slate-500 dark:text-zinc-400">
              {drawerCopy.sections.identityDescription}
            </p>
          </header>
          <Field
            label={drawerCopy.fields.shelfCode}
            hint={
              editing ? drawerCopy.hints.shelfCodeImmutable : drawerCopy.hints.shelfCode
            }
          >
            <TextInput
              value={values.shelfCode}
              onChange={(event) => setValue('shelfCode', event.target.value)}
              placeholder={drawerCopy.placeholders.shelfCode}
              disabled={Boolean(editing) || saving}
              required
            />
          </Field>
          <Field
            label={drawerCopy.fields.kind}
            hint={
              values.kind === 'item' ? drawerCopy.hints.kindItem : drawerCopy.hints.kindCollection
            }
          >
            <SelectInput
              value={values.kind}
              onChange={(event) => setKind(event.target.value === 'collection' ? 'collection' : 'item')}
              disabled={saving}
            >
              <option value="item">{copy.labels.featuredKind.item}</option>
              <option value="collection">{copy.labels.featuredKind.collection}</option>
            </SelectInput>
          </Field>
        </section>

        <section className="grid gap-3">
          <header>
            <h4 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
              {drawerCopy.sections.presentationTitle}
            </h4>
            <p className="mt-1 text-xs text-slate-500 dark:text-zinc-400">
              {drawerCopy.sections.presentationDescription}
            </p>
          </header>
          <Field label={drawerCopy.fields.title}>
            <TextInput
              value={values.title}
              onChange={(event) => setValue('title', event.target.value)}
              placeholder={drawerCopy.placeholders.title}
              disabled={saving}
              required
            />
          </Field>
          <Field label={drawerCopy.fields.description}>
            <TextArea
              value={values.description}
              onChange={(event) => setValue('description', event.target.value)}
              placeholder={drawerCopy.placeholders.description}
              rows={3}
              disabled={saving}
            />
          </Field>
          <Field
            label={drawerCopy.fields.artworkUrl}
            hint={drawerCopy.hints.artworkUrl}
          >
            <TextInput
              value={values.artworkUrl}
              onChange={(event) => setValue('artworkUrl', event.target.value)}
              placeholder={drawerCopy.placeholders.artworkUrl}
              disabled={saving}
            />
          </Field>
          <Field label={drawerCopy.fields.sortOrder} hint={drawerCopy.hints.sortOrder}>
            <TextInput
              type="number"
              min={0}
              max={MAX_SORT_ORDER}
              value={values.sortOrder}
              onChange={(event) => setValue('sortOrder', event.target.value)}
              disabled={saving}
            />
          </Field>
        </section>

        <section className="grid gap-3">
          <header>
            <h4 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
              {drawerCopy.sections.membersTitle}
            </h4>
            <p className="mt-1 text-xs text-slate-500 dark:text-zinc-400">
              {drawerCopy.sections.membersDescription}
            </p>
          </header>
          <div className="flex flex-wrap items-end gap-2">
            <label className="admin-field min-w-0 flex-1">
              <span className="admin-field__label">{drawerCopy.members.pick}</span>
              <select
                className="admin-control"
                value={pick}
                onChange={(event) => setPick(event.target.value)}
                disabled={saving || available.length === 0}
              >
                <option value="">{drawerCopy.members.pickPlaceholder}</option>
                {available.map((server) => (
                  <option key={server.server_key} value={server.server_key}>
                    {server.name} ({server.server_key})
                  </option>
                ))}
              </select>
            </label>
            <Button
              variant="secondary"
              onClick={addMember}
              disabled={saving || isBlank(pick)}
            >
              {drawerCopy.members.add}
            </Button>
          </div>

          {values.members.length === 0 ? (
            <p className="rounded-lg border border-dashed border-slate-200 px-3 py-4 text-xs text-slate-500 dark:border-zinc-700 dark:text-zinc-400">
              {drawerCopy.members.empty}
            </p>
          ) : (
            <ol className="grid gap-2">
              {values.members.map((member, index) => {
                const candidate = byKey.get(member.itemKey);
                return (
                  <li
                    key={member.itemKey}
                    className="grid gap-2 rounded-lg border border-slate-200 p-3 dark:border-zinc-700"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0">
                        <p className="truncate text-sm font-medium text-slate-900 dark:text-zinc-100">
                          {candidate?.name ?? member.itemKey}
                        </p>
                        <p className="font-mono text-xs text-slate-500 dark:text-zinc-400">
                          {member.itemKey}
                        </p>
                        {!candidate ? (
                          <p className="mt-1 text-xs text-amber-700 dark:text-amber-300">
                            {drawerCopy.members.missing}
                          </p>
                        ) : null}
                      </div>
                      <div className="flex shrink-0 items-center gap-1">
                        <button
                          type="button"
                          className="admin-control px-2 py-1 text-xs"
                          onClick={() => moveMember(index, -1)}
                          disabled={saving || index === 0}
                          aria-label={drawerCopy.members.moveUp}
                          title={drawerCopy.members.moveUp}
                        >
                          ↑
                        </button>
                        <button
                          type="button"
                          className="admin-control px-2 py-1 text-xs"
                          onClick={() => moveMember(index, 1)}
                          disabled={saving || index === values.members.length - 1}
                          aria-label={drawerCopy.members.moveDown}
                          title={drawerCopy.members.moveDown}
                        >
                          ↓
                        </button>
                        <button
                          type="button"
                          className="admin-control px-2 py-1 text-xs"
                          onClick={() => removeMember(index)}
                          disabled={saving}
                          aria-label={drawerCopy.members.remove}
                          title={drawerCopy.members.remove}
                        >
                          ×
                        </button>
                      </div>
                    </div>
                    <div className="grid gap-2 sm:grid-cols-2">
                      <Field label={drawerCopy.members.displayName}>
                        <TextInput
                          value={member.displayName}
                          onChange={(event) =>
                            updateMember(index, { displayName: event.target.value })
                          }
                          placeholder={candidate?.name ?? member.itemKey}
                          disabled={saving}
                        />
                      </Field>
                      <Field label={drawerCopy.members.displayDescription}>
                        <TextInput
                          value={member.displayDescription}
                          onChange={(event) =>
                            updateMember(index, {
                              displayDescription: event.target.value,
                            })
                          }
                          placeholder={candidate?.description ?? ''}
                          disabled={saving}
                        />
                      </Field>
                    </div>
                    {values.kind === 'collection' ? (
                      <label className="flex items-center gap-2 text-xs text-slate-600 dark:text-zinc-300">
                        <input
                          type="checkbox"
                          checked={member.installWithCollection}
                          onChange={(event) =>
                            updateMember(index, {
                              installWithCollection: event.target.checked,
                            })
                          }
                          disabled={saving}
                        />
                        <span>{drawerCopy.members.installWithCollection}</span>
                      </label>
                    ) : null}
                  </li>
                );
              })}
            </ol>
          )}
          {values.kind === 'item' && values.members.length > 1 ? (
            <p className="text-xs text-amber-700 dark:text-amber-300">
              {drawerCopy.members.itemLimit}
            </p>
          ) : null}
          <p className="text-xs text-slate-500 dark:text-zinc-400">
            {copy.featured.table.memberCount(values.members.length)}
          </p>
        </section>

        <section className="grid gap-3">
          <header>
            <h4 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
              {drawerCopy.sections.governanceTitle}
            </h4>
            <p className="mt-1 text-xs text-slate-500 dark:text-zinc-400">
              {drawerCopy.sections.governanceDescription}
            </p>
          </header>
          <Field label={drawerCopy.fields.visibility}>
            <SelectInput
              value={values.visibility}
              onChange={(event) => setValue('visibility', asVisibility(event.target.value))}
              disabled={saving}
            >
              {VISIBILITIES.map((visibility) => (
                <option key={visibility} value={visibility}>
                  {copy.labels.visibility[visibility] ?? visibility}
                </option>
              ))}
            </SelectInput>
          </Field>
          <RoleMultiSelect
            value={values.allowedRoleCodes}
            onChange={(next) => setValue('allowedRoleCodes', next)}
            roles={assignableRoles}
            disabled={saving}
          />
        </section>
      </form>
    </SurfaceDrawer>
  );
}
