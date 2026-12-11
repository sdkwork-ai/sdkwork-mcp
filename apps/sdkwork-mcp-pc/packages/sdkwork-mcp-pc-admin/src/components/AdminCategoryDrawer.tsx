import { useEffect, useMemo, useRef, useState, type FormEvent, type ReactNode } from 'react';

import { isBlank, trim } from '@sdkwork/utils';
import type { DriveUploadImageValue } from '@sdkwork/drive-upload-image-core';
import { DriveUploadImage } from 'sdkwork-drive-pc-upload-image';
import {
  Button,
  Field,
  SelectInput,
  TextArea,
  TextInput,
} from '@sdkwork/mcp-pc-commons';
import { isDrivePackageRef } from '@sdkwork/mcp-pc-commons/driveUri';
import {
  createMcpServerIconImageService,
  updateAdminCategory,
  upsertAdminCategory,
  useMCPClients,
  type McpServerCategoryRecord,
} from '@sdkwork/mcp-pc-core';

import { mcpAdminLabel, useMcpAdminCopy } from '../copy/mcpAdminCopy';

const CODE_PATTERN = /^[a-z0-9][a-z0-9_-]{1,127}$/;
const MAX_DEPTH = 5;
const MAX_SORT_ORDER = 9999;
const STATUS_OPTIONS = ['draft', 'active', 'disabled', 'archived'] as const;

export type AdminCategoryEditorState =
  | { mode: 'create'; parentId: string }
  | { mode: 'edit'; record: McpServerCategoryRecord };

interface AttributeRow {
  id: number;
  key: string;
  value: string;
}

interface FormValues {
  code: string;
  name: string;
  description: string;
  parentId: string;
  sortOrder: string;
  iconRef: string;
  tags: string[];
  tagDraft: string;
  attributes: AttributeRow[];
  status: (typeof STATUS_OPTIONS)[number];
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

function toAttributeRows(attributes: Record<string, string> | undefined): AttributeRow[] {
  return Object.entries(attributes ?? {}).map(([key, value], index) => ({
    id: index + 1,
    key,
    value,
  }));
}

function initialValues(
  state: AdminCategoryEditorState,
  categories: readonly McpServerCategoryRecord[],
): FormValues {
  if (state.mode === 'edit') {
    const record = state.record;
    return {
      code: record.category_code,
      name: record.name,
      description: record.description ?? '',
      parentId: record.parent_id && record.parent_id !== '0' ? record.parent_id : '0',
      sortOrder: String(record.sort_order ?? 0),
      iconRef: record.icon_ref ?? '',
      tags: [...(record.tags ?? [])],
      tagDraft: '',
      attributes: toAttributeRows(record.attributes),
      status:
        record.lifecycle_status === 'deleted' ? 'archived' : record.lifecycle_status,
    };
  }
  const parentId = state.parentId || '0';
  const nextSortOrder =
    categories
      .filter((category) => (category.parent_id ?? '0') === parentId)
      .reduce((maximum, category) => Math.max(maximum, category.sort_order ?? 0), -10) + 10;
  return {
    code: '',
    name: '',
    description: '',
    parentId,
    sortOrder: String(Math.max(0, nextSortOrder)),
    iconRef: '',
    tags: [],
    tagDraft: '',
    attributes: [],
    status: 'active',
  };
}

function depthOf(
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

function collectDescendants(
  rootId: string | undefined,
  childrenByParent: Map<string, McpServerCategoryRecord[]>,
): Set<string> {
  const descendants = new Set<string>();
  if (!rootId) return descendants;
  const frontier = [rootId];
  while (frontier.length > 0) {
    const current = frontier.pop();
    if (!current) continue;
    for (const child of childrenByParent.get(current) ?? []) {
      if (descendants.has(child.id)) continue;
      descendants.add(child.id);
      frontier.push(child.id);
    }
  }
  return descendants;
}

export function AdminCategoryDrawer({
  state,
  categories,
  onClose,
  onSaved,
}: {
  state: AdminCategoryEditorState;
  categories: readonly McpServerCategoryRecord[];
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const copy = useMcpAdminCopy();
  const clients = useMCPClients();
  const editing = state.mode === 'edit' ? state.record : null;
  const panelRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<Element | null>(
    typeof document === 'undefined' ? null : document.activeElement,
  );
  const [values, setValues] = useState<FormValues>(() => initialValues(state, categories));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [attributeSeq, setAttributeSeq] = useState(() => values.attributes.length + 1);

  const iconService = useMemo(() => createMcpServerIconImageService(clients.drive), [clients]);
  const byId = useMemo(() => {
    const map = new Map<string, McpServerCategoryRecord>();
    for (const category of categories) map.set(category.id, category);
    return map;
  }, [categories]);
  const childrenByParent = useMemo(() => {
    const map = new Map<string, McpServerCategoryRecord[]>();
    for (const category of categories) {
      const parent = category.parent_id && category.parent_id !== '0' ? category.parent_id : '0';
      const siblings = map.get(parent) ?? [];
      siblings.push(category);
      map.set(parent, siblings);
    }
    return map;
  }, [categories]);
  const excluded = useMemo(() => {
    const set = collectDescendants(editing?.id, childrenByParent);
    if (editing) set.add(editing.id);
    return set;
  }, [childrenByParent, editing]);

  const parentOptions = useMemo(() => {
    return categories
      .filter((category) => !excluded.has(category.id))
      .filter((category) => depthOf(category.id, byId) < MAX_DEPTH)
      .map((category) => ({
        id: category.id,
        depth: depthOf(category.id, byId),
        name: category.name,
      }))
      .sort((left, right) => left.depth - right.depth || left.name.localeCompare(right.name));
  }, [byId, categories, excluded]);

  const iconValue = useMemo<DriveUploadImageValue | null>(() => {
    const iconRef = trim(values.iconRef);
    if (isBlank(iconRef) || !isDrivePackageRef(iconRef)) return null;
    return { uri: iconRef, source: 'drive' };
  }, [values.iconRef]);

  useEffect(() => {
    return () => {
      const previous = previousFocusRef.current;
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  }, []);

  useEffect(() => {
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !saving) {
        onClose();
        return;
      }
      if (event.key !== 'Tab') return;
      const panel = panelRef.current;
      if (!panel) return;
      const focusable = Array.from(
        panel.querySelectorAll<HTMLElement>(
          'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((element) => element.offsetParent !== null);
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (!first || !last) return;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => {
      document.body.style.overflow = previousOverflow;
      document.removeEventListener('keydown', handleKeyDown);
    };
  }, [onClose, saving]);

  const setValue = <Key extends keyof FormValues>(key: Key, value: FormValues[Key]) => {
    setValues((current) => ({ ...current, [key]: value }));
  };

  const addTag = () => {
    const tag = trim(values.tagDraft);
    if (isBlank(tag)) return;
    setValues((current) => {
      if (current.tags.some((existing) => existing.toLowerCase() === tag.toLowerCase())) {
        return { ...current, tagDraft: '' };
      }
      return { ...current, tags: [...current.tags, tag], tagDraft: '' };
    });
  };

  const addAttributeRow = () => {
    setValues((current) => ({
      ...current,
      attributes: [...current.attributes, { id: attributeSeq, key: '', value: '' }],
    }));
    setAttributeSeq((sequence) => sequence + 1);
  };

  const updateAttributeRow = (id: number, patch: Partial<AttributeRow>) => {
    setValues((current) => ({
      ...current,
      attributes: current.attributes.map((row) => (row.id === id ? { ...row, ...patch } : row)),
    }));
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (saving) return;
    setError(null);

    const code = trim(values.code);
    if (state.mode === 'create' && !CODE_PATTERN.test(code)) {
      setError(code ? copy.categories.drawer.errors.codeInvalid : copy.categories.drawer.errors.codeRequired);
      return;
    }
    if (
      state.mode === 'create' &&
      categories.some((category) => category.category_code === code)
    ) {
      setError(copy.categories.drawer.errors.codeExists);
      return;
    }
    const name = trim(values.name);
    if (isBlank(name)) {
      setError(copy.categories.drawer.errors.nameRequired);
      return;
    }
    const sortOrder = Number.parseInt(values.sortOrder, 10);
    if (!Number.isInteger(sortOrder) || sortOrder < 0 || sortOrder > MAX_SORT_ORDER) {
      setError(copy.categories.drawer.errors.sortInvalid);
      return;
    }
    const iconRef = trim(values.iconRef);
    if (iconRef && !isDrivePackageRef(iconRef)) {
      setError(copy.categories.drawer.errors.iconInvalid);
      return;
    }
    const attributes: Record<string, string> = {};
    for (const row of values.attributes) {
      const key = trim(row.key);
      if (!key) {
        if (!isBlank(row.value)) {
          setError(copy.categories.drawer.errors.attributeKeyRequired);
          return;
        }
        continue;
      }
      attributes[key] = trim(row.value);
    }
    const description = trim(values.description);

    setSaving(true);
    try {
      if (state.mode === 'create') {
        await upsertAdminCategory(clients, {
          category_code: code,
          name,
          ...(description ? { description } : {}),
          parent_id: values.parentId,
          sort_order: sortOrder,
          ...(iconRef ? { icon_ref: iconRef } : {}),
          tags: values.tags,
          attributes,
          lifecycle_status: values.status,
        });
        onSaved(copy.categories.notices.created(name));
      } else {
        await updateAdminCategory(clients, editing?.category_code ?? code, {
          name,
          description: description ? description : null,
          parent_id: values.parentId,
          sort_order: sortOrder,
          icon_ref: iconRef ? iconRef : null,
          tags: values.tags,
          attributes,
          lifecycle_status: values.status,
        });
        onSaved(copy.categories.notices.updated(name));
      }
    } catch (cause) {
      const message = errorMessage(cause);
      setError(/cycle|descendant|depth|parent/i.test(message)
        ? copy.categories.drawer.errors.parentInvalid
        : message);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50" data-mcp-category-drawer>
      <button
        aria-label={copy.categories.drawer.cancel}
        className="absolute inset-0 h-full w-full cursor-default bg-slate-950/40 backdrop-blur-[1px]"
        onClick={() => {
          if (!saving) onClose();
        }}
        tabIndex={-1}
        type="button"
      />
      <div
        aria-labelledby="mcp-category-drawer-title"
        aria-modal="true"
        className="absolute inset-y-0 right-0 flex w-full max-w-2xl flex-col border-l border-slate-200 bg-white shadow-2xl dark:border-white/10 dark:bg-[#17191f]"
        ref={panelRef}
        role="dialog"
      >
        <header className="flex items-start justify-between gap-4 border-b border-slate-200 px-5 py-4 dark:border-white/10">
          <div className="min-w-0">
            <p className="text-xs font-semibold uppercase tracking-wide text-slate-400 dark:text-zinc-500">
              {copy.categories.title}
            </p>
            <h2
              className="truncate text-lg font-semibold text-slate-900 dark:text-zinc-100"
              id="mcp-category-drawer-title"
            >
              {editing
                ? copy.categories.drawer.editTitle(editing.name)
                : copy.categories.drawer.createTitle}
            </h2>
            <p className="mt-1 text-sm text-slate-500 dark:text-zinc-400">
              {editing
                ? copy.categories.drawer.editSubtitle(editing.category_code)
                : copy.categories.drawer.createSubtitle}
            </p>
          </div>
          <Button disabled={saving} onClick={onClose} type="button" variant="ghost">
            {copy.categories.drawer.cancel}
          </Button>
        </header>

        <form className="flex min-h-0 flex-1 flex-col" onSubmit={submit}>
          <div className="min-h-0 flex-1 space-y-7 overflow-y-auto px-5 py-5">
            {error ? (
              <div
                className="rounded-lg border border-red-300 bg-red-50 px-3 py-2 text-sm text-red-700 dark:border-red-800 dark:bg-red-950/60 dark:text-red-300"
                role="alert"
              >
                {error}
              </div>
            ) : null}

            <Section
              description={copy.categories.drawer.sections.identityDescription}
              title={copy.categories.drawer.sections.identityTitle}
            >
              <Field
                hint={
                  editing
                    ? copy.categories.drawer.hints.codeImmutable
                    : copy.categories.drawer.hints.code
                }
                label={copy.categories.drawer.fields.code}
              >
                <TextInput
                  autoFocus={!editing}
                  disabled={Boolean(editing)}
                  onChange={(event) => setValue('code', event.target.value)}
                  placeholder={copy.categories.drawer.placeholders.code}
                  value={values.code}
                />
              </Field>
              <Field label={copy.categories.drawer.fields.name}>
                <TextInput
                  autoFocus={Boolean(editing)}
                  onChange={(event) => setValue('name', event.target.value)}
                  placeholder={copy.categories.drawer.placeholders.name}
                  value={values.name}
                />
              </Field>
            </Section>

            <Section
              description={copy.categories.drawer.sections.placementDescription}
              title={copy.categories.drawer.sections.placementTitle}
            >
              <Field
                hint={copy.categories.drawer.hints.parent}
                label={copy.categories.drawer.fields.parent}
              >
                <SelectInput
                  onChange={(event) => setValue('parentId', event.target.value)}
                  value={values.parentId}
                >
                  <option value="0">{copy.categories.drawer.parentNone}</option>
                  {parentOptions.map((option) => (
                    <option key={option.id} value={option.id}>
                      {`${'· '.repeat(option.depth)}${option.name}`}
                    </option>
                  ))}
                </SelectInput>
              </Field>
              <Field
                hint={copy.categories.drawer.hints.sortOrder}
                label={copy.categories.drawer.fields.sortOrder}
              >
                <TextInput
                  inputMode="numeric"
                  max={MAX_SORT_ORDER}
                  min={0}
                  onChange={(event) => setValue('sortOrder', event.target.value)}
                  type="number"
                  value={values.sortOrder}
                />
              </Field>
            </Section>

            <Section
              description={copy.categories.drawer.sections.presentationDescription}
              title={copy.categories.drawer.sections.presentationTitle}
            >
              <Field label={copy.categories.drawer.fields.description}>
                <TextArea
                  onChange={(event) => setValue('description', event.target.value)}
                  placeholder={copy.categories.drawer.placeholders.description}
                  rows={3}
                  value={values.description}
                />
              </Field>
              <Field
                hint={copy.categories.drawer.hints.icon}
                label={copy.categories.drawer.fields.icon}
              >
                <div className="flex items-center gap-3">
                  <DriveUploadImage
                    accept={['image/*']}
                    appResourceId={() => (values.code || editing?.category_code || null)}
                    onChange={(value) => setValue('iconRef', value?.uri ?? '')}
                    service={iconService}
                    shape="circle"
                    sizePx={56}
                    value={iconValue}
                    copy={copy.icon}
                  />
                  {values.iconRef ? (
                    <button
                      className="text-xs text-slate-500 underline-offset-2 hover:underline dark:text-zinc-400"
                      onClick={() => setValue('iconRef', '')}
                      type="button"
                    >
                      {copy.icon.removeImage}
                    </button>
                  ) : null}
                </div>
              </Field>
              <Field
                hint={copy.categories.drawer.hints.tags}
                label={copy.categories.drawer.fields.tags}
              >
                <div className="flex flex-wrap gap-1.5">
                  {values.tags.map((tag) => (
                    <span
                      className="inline-flex items-center gap-1 rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700 dark:bg-white/5 dark:text-zinc-300"
                      key={tag}
                    >
                      {tag}
                      <button
                        aria-label={`${copy.categories.drawer.removeTag}: ${tag}`}
                        className="text-slate-400 hover:text-slate-700 dark:hover:text-zinc-100"
                        onClick={() =>
                          setValue(
                            'tags',
                            values.tags.filter((existing) => existing !== tag),
                          )
                        }
                        type="button"
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
                <div className="flex gap-2">
                  <TextInput
                    onChange={(event) => setValue('tagDraft', event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter') {
                        event.preventDefault();
                        addTag();
                      }
                    }}
                    placeholder={copy.categories.drawer.placeholders.tag}
                    value={values.tagDraft}
                  />
                  <Button onClick={addTag} type="button" variant="secondary">
                    {copy.categories.drawer.addTag}
                  </Button>
                </div>
              </Field>
            </Section>

            <Section
              description={copy.categories.drawer.sections.attributesDescription}
              title={copy.categories.drawer.sections.attributesTitle}
            >
              {values.attributes.length === 0 ? (
                <p className="text-xs text-slate-500 dark:text-zinc-400">
                  {copy.categories.drawer.emptyAttributes}
                </p>
              ) : null}
              <div className="space-y-2">
                {values.attributes.map((row) => (
                  <div className="flex flex-wrap items-center gap-2" key={row.id}>
                    <div className="min-w-32 flex-1">
                      <TextInput
                        onChange={(event) => updateAttributeRow(row.id, { key: event.target.value })}
                        placeholder={copy.categories.drawer.placeholders.attributeKey}
                        value={row.key}
                      />
                    </div>
                    <div className="min-w-40 flex-[2]">
                      <TextInput
                        onChange={(event) =>
                          updateAttributeRow(row.id, { value: event.target.value })
                        }
                        placeholder={copy.categories.drawer.placeholders.attributeValue}
                        value={row.value}
                      />
                    </div>
                    <Button
                      aria-label={copy.categories.drawer.removeAttribute}
                      onClick={() =>
                        setValue(
                          'attributes',
                          values.attributes.filter((candidate) => candidate.id !== row.id),
                        )
                      }
                      type="button"
                      variant="ghost"
                    >
                      ×
                    </Button>
                  </div>
                ))}
              </div>
              <Button onClick={addAttributeRow} type="button" variant="secondary">
                {copy.categories.drawer.addAttribute}
              </Button>
            </Section>

            <Section
              description={copy.categories.drawer.sections.lifecycleDescription}
              title={copy.categories.drawer.sections.lifecycleTitle}
            >
              <Field label={copy.categories.drawer.fields.status}>
                <SelectInput
                  onChange={(event) =>
                    setValue('status', event.target.value as FormValues['status'])
                  }
                  value={values.status}
                >
                  {STATUS_OPTIONS.map((status) => (
                    <option key={status} value={status}>
                      {copy.categories.drawer.statusOptions[status].label}
                    </option>
                  ))}
                </SelectInput>
              </Field>
              <p className="text-xs text-slate-500 dark:text-zinc-400">
                {copy.categories.drawer.statusOptions[
                  (values.status as (typeof STATUS_OPTIONS)[number]) ?? 'active'
                ]?.hint ?? ''}
              </p>
            </Section>
          </div>

          <footer className="flex shrink-0 items-center justify-end gap-2 border-t border-slate-200 px-5 py-3 dark:border-white/10">
            <Button disabled={saving} onClick={onClose} type="button" variant="secondary">
              {copy.categories.drawer.cancel}
            </Button>
            <Button disabled={saving} type="submit">
              {saving
                ? copy.categories.drawer.saving
                : editing
                  ? copy.categories.drawer.save
                  : copy.categories.drawer.create}
            </Button>
          </footer>
        </form>
      </div>
    </div>
  );
}

function Section({
  title,
  description,
  children,
}: {
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <section className="space-y-4">
      <div>
        <h3 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">{title}</h3>
        <p className="mt-0.5 text-xs leading-5 text-slate-500 dark:text-zinc-400">{description}</p>
      </div>
      <div className="grid gap-4">{children}</div>
    </section>
  );
}
