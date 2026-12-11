import { FormEvent, useMemo, useState } from 'react';
import { isBlank, trim } from '@sdkwork/utils';
import type { DriveUploadImageValue } from '@sdkwork/drive-upload-image-core';
import {
  DriveUploadImage,
  DriveUploadImageList,
  useDriveUploadImageController,
  useDriveUploadImageSnapshot,
} from 'sdkwork-drive-pc-upload-image';
import {
  Button,
  DataPanel,
  Field,
  MCP_LIFECYCLE_VALUES,
  MCP_TRANSPORT_VALUES,
  MCP_VISIBILITY_VALUES,
  RoleMultiSelect,
  SelectInput,
  TextArea,
  TextInput,
  normalizeAllowedRoleCodes,
} from '@sdkwork/mcp-pc-commons';
import {
  isDrivePackageRef,
  isMediaRef,
} from '@sdkwork/mcp-pc-commons/driveUri';
import {
  createMcpServerIconImageService,
  createMcpServerMediaImageService,
  updateAdminServer,
  useMCPClients,
  type McpServerRecord,
  type UpdateMcpServerCommand,
} from '@sdkwork/mcp-pc-core';

import { mcpAdminLabel, useMcpAdminCopy } from '../copy/mcpAdminCopy';

/** A soft-deleted server has no writable lifecycle; the form opens on archived. */
function writableLifecycle(status: McpServerRecord['lifecycle_status']): UpdateMcpServerCommand['lifecycle_status'] {
  return status === 'deleted' ? 'archived' : status;
}

function toFormState(server: McpServerRecord): UpdateMcpServerCommand {
  return {
    name: server.name,
    description: server.description ?? '',
    transport: server.transport,
    visibility: server.visibility,
    category_code: server.category_code ?? '',
    tags: server.tags ?? [],
    allowed_role_codes: server.allowed_role_codes ?? [],
    icon_ref: server.icon_ref ?? '',
    cover_ref: server.cover_ref ?? '',
    screenshot_refs: server.screenshot_refs ?? [],
    lifecycle_status: writableLifecycle(server.lifecycle_status),
  };
}

export function AdminServerSettingsPanel({
  server,
  serverKey,
  onSaved,
  assignableRoles,
}: {
  server: McpServerRecord;
  serverKey: string;
  onSaved: () => Promise<void>;
  assignableRoles?: readonly { code: string; label: string }[];
}) {
  const clients = useMCPClients();
  const copy = useMcpAdminCopy();
  const [form, setForm] = useState<UpdateMcpServerCommand>(() => toFormState(server));
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [coverUploading, setCoverUploading] = useState(false);

  const iconService = useMemo(() => createMcpServerIconImageService(clients.drive), [clients]);
  const mediaService = useMemo(() => createMcpServerMediaImageService(clients.drive), [clients]);
  const screenshotController = useDriveUploadImageController({
    service: mediaService,
    maxFiles: 8,
    accept: ['image/*'],
    resolveAppResourceId: () => server.id,
    onUploaded: (values) => {
      setForm((current) => ({
        ...current,
        screenshot_refs: values.map((value) => value.uri),
      }));
    },
  });
  const screenshotSnapshot = useDriveUploadImageSnapshot(screenshotController);
  const iconValue = useMemo<DriveUploadImageValue | null>(() => {
    const iconRef = trim(form.icon_ref ?? '');
    if (isBlank(iconRef) || !isDrivePackageRef(iconRef)) {
      return null;
    }
    return { uri: iconRef, source: 'drive' };
  }, [form.icon_ref]);
  const coverValue = useMemo<DriveUploadImageValue | null>(() => {
    const coverRef = trim(form.cover_ref ?? '');
    if (isBlank(coverRef) || !isMediaRef(coverRef)) {
      return null;
    }
    return { uri: coverRef, source: isDrivePackageRef(coverRef) ? 'drive' : 'external' };
  }, [form.cover_ref]);
  const screenshotValues = useMemo<DriveUploadImageValue[]>(
    () =>
      (form.screenshot_refs ?? [])
        .map((ref) => trim(ref))
        .filter((ref) => !isBlank(ref))
        .map((uri) => ({ uri, source: isDrivePackageRef(uri) ? 'drive' : 'external' })),
    [form.screenshot_refs],
  );

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    // A pick uploads immediately against the existing server. Saving while it
    // is in flight would persist the previous ref and orphan the new Drive
    // node, so the submit is gated on the same state as the Save button.
    if (submitting || coverUploading || screenshotSnapshot.isUploading) {
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      if (form.icon_ref && !isDrivePackageRef(form.icon_ref)) {
        throw new Error(copy.common.iconRefInvalid);
      }
      const coverRef = trim(form.cover_ref ?? '');
      if (!isBlank(coverRef) && !isMediaRef(coverRef)) {
        throw new Error(copy.common.mediaRefInvalid);
      }
      const screenshotRefs = (form.screenshot_refs ?? [])
        .map((ref) => trim(ref))
        .filter((ref) => !isBlank(ref));
      if (screenshotRefs.length > 8) {
        throw new Error(copy.common.screenshotLimit);
      }
      if (screenshotRefs.some((ref) => !isMediaRef(ref))) {
        throw new Error(copy.common.mediaRefInvalid);
      }
      // `icon_ref` has no empty-clears semantics on the server: an empty
      // string violates the command pattern and is rejected, while an omitted
      // field keeps the stored icon. Omit it when the operator left it blank
      // so a server without an icon (the seeded default) can still save.
      const { icon_ref: iconRefField, ...rest } = form;
      const iconRef = trim(iconRefField ?? '');
      await updateAdminServer(clients, serverKey, {
        ...rest,
        ...(isBlank(iconRef) ? {} : { icon_ref: iconRef }),
        cover_ref: coverRef,
        screenshot_refs: screenshotRefs,
        tags: form.tags?.filter((tag) => !isBlank(trim(tag))),
        allowed_role_codes: normalizeAllowedRoleCodes(form.allowed_role_codes ?? []),
      });
      await onSaved();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <DataPanel>
      <form onSubmit={onSubmit} className="grid max-w-2xl gap-4 p-5">
        <h3 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
          {copy.settings.heading}
        </h3>
        {error ? <p className="text-sm text-red-600 dark:text-red-400">{error}</p> : null}
        <Field label={copy.settings.fields.name}>
          <TextInput
            value={form.name ?? ''}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
            required
          />
        </Field>
        <Field label={copy.settings.fields.description}>
          <TextArea
            value={form.description ?? ''}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
          />
        </Field>
        <Field label={copy.settings.fields.transport}>
          <SelectInput
            value={form.transport ?? 'stdio'}
            onChange={(event) => setForm({ ...form, transport: event.target.value })}
          >
            {MCP_TRANSPORT_VALUES.map((value) => (
              <option key={value} value={value}>
                {mcpAdminLabel(copy, 'transport', value)}
              </option>
            ))}
          </SelectInput>
        </Field>
        <Field label={copy.settings.fields.visibility}>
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
        <Field label={copy.settings.fields.lifecycleStatus}>
          <SelectInput
            value={form.lifecycle_status ?? 'draft'}
            onChange={(event) =>
              setForm({
                ...form,
                lifecycle_status: event.target
                  .value as UpdateMcpServerCommand['lifecycle_status'],
              })
            }
          >
            {MCP_LIFECYCLE_VALUES.map((value) => (
              <option key={value} value={value}>
                {mcpAdminLabel(copy, 'lifecycle', value)}
              </option>
            ))}
          </SelectInput>
        </Field>
        <Field label={copy.settings.fields.categoryCode}>
          <TextInput
            value={form.category_code ?? ''}
            onChange={(event) => setForm({ ...form, category_code: event.target.value })}
          />
        </Field>
        <Field label={copy.settings.fields.tags} hint={copy.settings.fields.tagsHint}>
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
        <Field label={copy.settings.fields.icon}>
          <DriveUploadImage
            service={iconService}
            appResourceId={server.id}
            value={iconValue}
            onChange={(value) =>
              setForm((current) => ({ ...current, icon_ref: value?.uri ?? '' }))
            }
            shape="circle"
            sizePx={64}
            accept={['image/*']}
            copy={copy.icon}
          />
          {form.icon_ref ? (
            <span className="font-mono text-xs text-slate-500 dark:text-zinc-400">
              {form.icon_ref}
            </span>
          ) : null}
        </Field>
        <Field label={copy.settings.fields.cover}>
          <DriveUploadImage
            service={mediaService}
            appResourceId={server.id}
            value={coverValue}
            onChange={(value) =>
              setForm((current) => ({ ...current, cover_ref: value?.uri ?? '' }))
            }
            onUploadingChange={setCoverUploading}
            shape="rounded"
            sizePx={128}
            accept={['image/*']}
            copy={copy.cover}
          />
          {form.cover_ref ? (
            <span className="font-mono text-xs text-slate-500 dark:text-zinc-400">
              {form.cover_ref}
            </span>
          ) : null}
        </Field>
        <Field
          label={copy.settings.fields.screenshots}
          hint={copy.settings.fields.screenshotsHint}
        >
          <DriveUploadImageList
            controller={screenshotController}
            service={mediaService}
            value={screenshotValues}
            maxFiles={8}
            itemSizePx={88}
            accept={['image/*']}
            copy={copy.screenshots}
          />
        </Field>
        <Button
          type="submit"
          disabled={submitting || coverUploading || screenshotSnapshot.isUploading}
        >
          {submitting ? copy.settings.saving : copy.settings.save}
        </Button>
      </form>
    </DataPanel>
  );
}
