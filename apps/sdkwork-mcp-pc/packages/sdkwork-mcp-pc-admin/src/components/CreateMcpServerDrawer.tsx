import { useId, useMemo, useState, type FormEvent } from 'react';

import { isBlank, trim } from '@sdkwork/utils';
import {
  Button,
  Field,
  MCP_TRANSPORT_VALUES,
  MCP_VISIBILITY_VALUES,
  RoleMultiSelect,
  SelectInput,
  TextArea,
  TextInput,
} from '@sdkwork/mcp-pc-commons';
import { isDrivePackageRef } from '@sdkwork/mcp-pc-commons/driveUri';
import {
  createAdminServer,
  createMcpServerIconImageService,
  createMcpServerMediaImageService,
  updateAdminServer,
  useMCPClients,
  type CreateMcpServerCommand,
  type McpServerCategoryRecord,
  type UpdateMcpServerCommand,
} from '@sdkwork/mcp-pc-core';
import {
  DriveUploadImage,
  DriveUploadImageList,
  useDriveUploadImageController,
  useDriveUploadImageSnapshot,
} from 'sdkwork-drive-pc-upload-image';

import { mcpAdminLabel, useMcpAdminCopy } from '../copy/mcpAdminCopy';
import { SurfaceDrawer } from './SurfaceOverlay.tsx';

/**
 * Empty create form.
 *
 * The operator fills the identity: a prefilled demo key collides on the second
 * create, and a prefilled English demo name would leak into a Chinese console.
 * Transport and visibility keep their platform defaults.
 */
function createServerForm(): CreateMcpServerCommand {
  return {
    server_key: '',
    name: '',
    description: '',
    transport: 'stdio',
    visibility: 'tenant',
    category_code: '',
    tags: [],
    allowed_role_codes: [],
  };
}

export interface CreateMcpServerDrawerProps {
  /** Full category registry; only active rows become selectable options. */
  categories: readonly McpServerCategoryRecord[];
  onClose: () => void;
  /**
   * Runs after the server (and its icon, cover, and screenshots, when picked)
   * is persisted. The owning list page reloads its query and unmounts the
   * drawer here.
   */
  onCreated: () => Promise<void>;
  /** Tenant IAM role catalog supplied by the host. */
  assignableRoles?: readonly { code: string; label: string }[];
}

/**
 * Create-server drawer for the MCP admin catalog.
 *
 * The form is owned by the drawer instead of the list page so opening the
 * surface always starts from an empty form, and so the list page does not carry
 * a half-filled command object between openings. Icon, cover, and screenshot
 * uploads stay persist-first: the server record does not exist while the
 * pickers are open, so each controller holds its picked image until
 * `createAdminServer` returns the entity id (DRIVE_SPEC.md section 18.3 —
 * appResourceId must anchor an existing entity). The uploaded values are then
 * written back in one update.
 */
export function CreateMcpServerDrawer({
  categories,
  onClose,
  onCreated,
  assignableRoles,
}: CreateMcpServerDrawerProps) {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const formId = useId();
  const [form, setForm] = useState<CreateMcpServerCommand>(() => createServerForm());
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const categoryOptions = useMemo(
    () =>
      categories
        .filter((category) => category.lifecycle_status === 'active')
        .slice()
        .sort((left, right) => (left.sort_order ?? 0) - (right.sort_order ?? 0))
        .map((category) => ({ value: category.category_code, label: category.name })),
    [categories],
  );

  const iconService = useMemo(() => createMcpServerIconImageService(clients.drive), [clients]);
  const iconController = useDriveUploadImageController({ service: iconService, accept: ['image/*'] });
  const iconSnapshot = useDriveUploadImageSnapshot(iconController);
  const iconRefText = iconSnapshot.values[iconSnapshot.values.length - 1]?.uri ?? '';
  const mediaService = useMemo(() => createMcpServerMediaImageService(clients.drive), [clients]);
  const coverController = useDriveUploadImageController({
    service: mediaService,
    accept: ['image/*'],
  });
  const coverSnapshot = useDriveUploadImageSnapshot(coverController);
  const coverRefText = coverSnapshot.values[coverSnapshot.values.length - 1]?.uri ?? '';
  const screenshotController = useDriveUploadImageController({
    service: mediaService,
    maxFiles: 8,
    accept: ['image/*'],
  });

  function close() {
    if (submitting) return;
    iconController.clear();
    coverController.clear();
    screenshotController.clear();
    onClose();
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      const record = await createAdminServer(clients, {
        ...form,
        description: isBlank(trim(form.description ?? '')) ? undefined : trim(form.description ?? ''),
        category_code: isBlank(trim(form.category_code ?? ''))
          ? undefined
          : trim(form.category_code ?? ''),
        tags: (form.tags ?? []).map((tag) => trim(tag)).filter((tag) => !isBlank(tag)),
      });
      const uploaded = await iconController.uploadPending({ appResourceId: record.id });
      const iconRef = uploaded[uploaded.length - 1]?.uri;
      if (iconRef !== undefined && !isDrivePackageRef(iconRef)) {
        throw new Error(copy.common.iconRefInvalid);
      }
      const uploadedCover = await coverController.uploadPending({ appResourceId: record.id });
      const coverRef = uploadedCover[uploadedCover.length - 1]?.uri;
      if (coverRef !== undefined && !isDrivePackageRef(coverRef)) {
        throw new Error(copy.common.mediaRefInvalid);
      }
      const uploadedScreenshots = await screenshotController.uploadPending({
        appResourceId: record.id,
      });
      const screenshotRefs = uploadedScreenshots.map((value) => value.uri);
      const update: UpdateMcpServerCommand = {
        ...(iconRef === undefined ? {} : { icon_ref: iconRef }),
        ...(coverRef === undefined ? {} : { cover_ref: coverRef }),
        ...(screenshotRefs.length === 0 ? {} : { screenshot_refs: screenshotRefs }),
      };
      if (Object.keys(update).length > 0) {
        await updateAdminServer(clients, record.server_key, update);
      }
      iconController.clear();
      coverController.clear();
      screenshotController.clear();
      await onCreated();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <SurfaceDrawer
      open
      title={copy.servers.drawer.title}
      description={copy.servers.drawer.description}
      onClose={close}
      footer={(
        <div className="flex items-center justify-end gap-2">
          <Button type="button" variant="secondary" onClick={close} disabled={submitting}>
            {copy.common.cancel}
          </Button>
          <Button type="submit" form={formId} disabled={submitting}>
            {submitting ? copy.servers.creating : copy.servers.create}
          </Button>
        </div>
      )}
    >
      {/*
        `skills-console-form` is the host console contract (`display:grid;
        gap:14px`); `grid gap-4` covers the standalone `sdkwork-mcp-pc` app,
        whose Tailwind entry defines no console contract at all.
      */}
      <form id={formId} onSubmit={onSubmit} className="skills-console-form grid gap-4">
        {error ? (
          <p
            role="alert"
            className="rounded-lg border border-red-300 bg-red-50 px-3 py-2 text-sm text-red-700 dark:border-red-800 dark:bg-red-950/60 dark:text-red-300"
          >
            {error}
          </p>
        ) : null}
        <Field label={copy.servers.fields.serverKey}>
          <TextInput
            value={form.server_key}
            onChange={(event) => setForm({ ...form, server_key: event.target.value })}
            required
          />
        </Field>
        <Field label={copy.servers.fields.name}>
          <TextInput
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
            required
          />
        </Field>
        {/* A description runs to several lines, so it keeps the full width. */}
        <Field label={copy.servers.fields.description} layout="stacked">
          <TextArea
            value={form.description ?? ''}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
            rows={3}
          />
        </Field>
        {/* One field per row: the label column is what aligns the form, and a
            two-column split breaks that alignment on the second field. */}
        <div className="grid gap-4">
          <Field label={copy.servers.fields.transport}>
            <SelectInput
              value={form.transport}
              onChange={(event) => setForm({ ...form, transport: event.target.value })}
            >
              {MCP_TRANSPORT_VALUES.map((value) => (
                <option key={value} value={value}>
                  {mcpAdminLabel(copy, 'transport', value)}
                </option>
              ))}
            </SelectInput>
          </Field>
          <Field label={copy.servers.fields.visibility}>
            <SelectInput
              value={form.visibility ?? 'tenant'}
              onChange={(event) => setForm({ ...form, visibility: event.target.value })}
            >
              {MCP_VISIBILITY_VALUES.map((value) => (
                <option key={value} value={value}>
                  {mcpAdminLabel(copy, 'visibility', value)}
                </option>
              ))}
            </SelectInput>
          </Field>
        </div>
        <Field label={copy.servers.fields.categoryCode}>
          <SelectInput
            value={form.category_code ?? ''}
            onChange={(event) => setForm({ ...form, category_code: event.target.value })}
          >
            <option value="">{copy.servers.fields.noCategory}</option>
            {categoryOptions.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </SelectInput>
        </Field>
        <Field label={copy.servers.fields.tags} hint={copy.servers.fields.tagsHint}>
          <TextInput
            value={(form.tags ?? []).join(', ')}
            onChange={(event) =>
              setForm({
                ...form,
                tags: event.target.value.split(',').map((value) => trim(value)).filter(Boolean),
              })
            }
          />
        </Field>
        <RoleMultiSelect
          value={form.allowed_role_codes ?? []}
          onChange={(allowed_role_codes) => setForm({ ...form, allowed_role_codes })}
          roles={assignableRoles}
        />
        <Field label={copy.servers.fields.icon}>
          <DriveUploadImage
            controller={iconController}
            service={iconService}
            shape="circle"
            sizePx={64}
            accept={['image/*']}
            copy={copy.icon}
          />
          {iconRefText ? (
            <span className="font-mono text-xs text-slate-500 dark:text-zinc-400">
              {iconRefText}
            </span>
          ) : null}
        </Field>
        <Field label={copy.servers.fields.cover}>
          <DriveUploadImage
            controller={coverController}
            service={mediaService}
            shape="rounded"
            sizePx={128}
            accept={['image/*']}
            copy={copy.cover}
          />
          {coverRefText ? (
            <span className="font-mono text-xs text-slate-500 dark:text-zinc-400">
              {coverRefText}
            </span>
          ) : null}
        </Field>
        <Field
          label={copy.servers.fields.screenshots}
          hint={copy.servers.fields.screenshotsHint}
        >
          <DriveUploadImageList
            controller={screenshotController}
            service={mediaService}
            maxFiles={8}
            itemSizePx={88}
            accept={['image/*']}
            copy={copy.screenshots}
          />
        </Field>
      </form>
    </SurfaceDrawer>
  );
}
