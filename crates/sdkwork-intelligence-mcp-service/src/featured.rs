//! Featured curation for the MCP catalog.
//!
//! A shelf is either a single placement (`kind = item`, exactly one member) or a
//! collection (`kind = collection`, at least one member). The write command
//! carries the whole member set so replacing a shelf is one idempotent request:
//! a member the command no longer lists is dropped from the shelf.
//!
//! The cross-catalog shapes come from [`sdkwork_featured_contract`]; this module
//! adds only the write command and the Admin projection (which carries the
//! governance columns the shared consumer record does not).

use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use serde::{Deserialize, Serialize};

use crate::{McpRepository, McpResult, McpService, McpServiceError};

/// The only catalog this service curates. The MCP store is scoped to `mcp`;
/// other catalogs own their own shelf store.
pub const FEATURED_MCP_SCOPE: &str = "mcp";

/// The presentation kinds a shelf can declare.
pub const FEATURED_KINDS: [&str; 2] = ["item", "collection"];

/// The visibility lanes a shelf can declare.
pub const FEATURED_VISIBILITIES: [&str; 4] = ["private", "organization", "tenant", "public"];

const SHELF_CODE_MAX_LEN: usize = 128;
const TITLE_MAX_LEN: usize = 255;

/// One member of a shelf write command.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeaturedShelfMemberCommand {
    /// The MCP `serverKey` this placement names.
    pub item_key: String,
    /// Curation order inside the shelf; lower sorts first.
    #[serde(default)]
    pub sort_order: i32,
    /// Whether a one-click collection install includes this member.
    #[serde(default = "default_true")]
    pub install_with_collection: bool,
    /// Optional copy that overrides the server's own name on this shelf.
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub display_description: Option<String>,
}

fn default_true() -> bool {
    true
}

fn empty_json_object() -> serde_json::Value {
    serde_json::json!({})
}

/// Place or replace one curated shelf together with its whole member set.
///
/// `scope` and `shelfCode` are optional because the backend route carries both
/// in its path; when supplied they must agree with the path, which the route
/// handler enforces.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertFeaturedShelfCommand {
    /// Always `mcp` for this catalog.
    #[serde(default)]
    pub scope: String,
    /// Stable handle inside the scope.
    #[serde(default)]
    pub shelf_code: String,
    /// `item` (one card) or `collection` (a card that opens its members).
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "empty_json_object")]
    pub title_locales: serde_json::Value,
    #[serde(default = "empty_json_object")]
    pub description_locales: serde_json::Value,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    /// `private`, `organization`, `tenant` or `public`.
    #[serde(default)]
    pub visibility: Option<String>,
    #[serde(default)]
    pub allowed_role_codes: Vec<String>,
    pub members: Vec<FeaturedShelfMemberCommand>,
}

/// A shelf plus the governance columns of the admin surface.
///
/// The shared [`FeaturedShelfRecord`] is the consuming surface's shape: it
/// carries curation only. The admin surface also has to show and round-trip the
/// shelf's visibility and granted roles, so it projects those two stored columns
/// next to the shared record instead of inventing a second curation model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeaturedShelfAdminRecord {
    #[serde(flatten)]
    pub shelf: FeaturedShelfRecord,
    pub visibility: String,
    pub allowed_role_codes: Vec<String>,
    /// Audience columns kept internal for the consumer visibility gate. The
    /// Admin wire contract only exposes `visibility` and `allowedRoleCodes`.
    #[serde(skip)]
    pub organization_id: u64,
    #[serde(skip)]
    pub created_by: u64,
}

impl From<FeaturedShelfAdminRecord> for FeaturedShelfRecord {
    fn from(record: FeaturedShelfAdminRecord) -> Self {
        record.shelf
    }
}

/// Whether `scope` names the catalog this service curates.
pub fn is_mcp_featured_scope(scope: &str) -> bool {
    scope == FEATURED_MCP_SCOPE
}

/// Validate one shelf command before it reaches a store.
///
/// The kind and the member count must agree, member keys must be unique MCP
/// server keys because they are the only handle this catalog resolves, and the
/// scope must name the MCP catalog.
pub fn validate_featured_shelf_command(command: &UpsertFeaturedShelfCommand) -> McpResult<()> {
    let scope = command.scope.trim();
    if !is_mcp_featured_scope(scope) {
        return Err(McpServiceError::InvalidArgument(format!(
            "unsupported featured scope for the MCP catalog: {scope}; expected {FEATURED_MCP_SCOPE}"
        )));
    }
    let shelf_code = command.shelf_code.trim();
    if shelf_code.is_empty() || shelf_code.chars().count() > SHELF_CODE_MAX_LEN {
        return Err(McpServiceError::InvalidArgument(format!(
            "featured shelfCode must be between 1 and {SHELF_CODE_MAX_LEN} characters"
        )));
    }
    if !FEATURED_KINDS.contains(&command.kind.as_str()) {
        return Err(McpServiceError::InvalidArgument(format!(
            "unsupported featured kind: {}",
            command.kind
        )));
    }
    let title = command.title.trim();
    if title.is_empty() || title.chars().count() > TITLE_MAX_LEN {
        return Err(McpServiceError::InvalidArgument(format!(
            "featured shelf title must be between 1 and {TITLE_MAX_LEN} characters"
        )));
    }
    if command.kind == "item" && command.members.len() != 1 {
        return Err(McpServiceError::InvalidArgument(
            "an item shelf holds exactly one member".to_string(),
        ));
    }
    if command.members.is_empty() {
        return Err(McpServiceError::InvalidArgument(
            "a featured shelf needs at least one member".to_string(),
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for member in &command.members {
        let item_key = member.item_key.trim();
        crate::validation::validate_server_key(item_key)?;
        if !seen.insert(item_key.to_string()) {
            return Err(McpServiceError::InvalidArgument(format!(
                "duplicate featured member: {item_key}"
            )));
        }
    }
    if let Some(visibility) = command.visibility.as_deref() {
        if !FEATURED_VISIBILITIES.contains(&visibility) {
            return Err(McpServiceError::InvalidArgument(format!(
                "unsupported featured visibility: {visibility}"
            )));
        }
    }
    crate::validation::validate_role_codes(&command.allowed_role_codes)?;
    if !command.title_locales.is_object() {
        return Err(McpServiceError::InvalidArgument(
            "featured titleLocales must be a JSON object".to_string(),
        ));
    }
    if !command.description_locales.is_object() {
        return Err(McpServiceError::InvalidArgument(
            "featured descriptionLocales must be a JSON object".to_string(),
        ));
    }
    Ok(())
}

/// The members a command lands, ordered by curation order and then key.
///
/// The write response uses this deterministic order. Persistent reads keep the
/// curated `sort_order` first and break equal-order ties by newest first
/// (`created_at DESC, id DESC`).
pub(crate) fn command_members_in_order(
    command: &UpsertFeaturedShelfCommand,
) -> Vec<FeaturedShelfItemRecord> {
    let mut items: Vec<FeaturedShelfItemRecord> = command
        .members
        .iter()
        .map(|member| FeaturedShelfItemRecord {
            item_key: member.item_key.trim().to_string(),
            sort_order: member.sort_order,
            install_with_collection: member.install_with_collection,
            display_name: member.display_name.clone(),
            display_description: member.display_description.clone(),
        })
        .collect();
    items.sort_by(|left, right| {
        left.sort_order
            .cmp(&right.sort_order)
            .then_with(|| left.item_key.cmp(&right.item_key))
    });
    items
}

impl<R: McpRepository> McpService<R> {
    /// Raw curated shelves of the MCP scope. This store projection does not
    /// apply viewer visibility; the consumer read in `sdkwork-routes-mcp-shared`
    /// applies the shelf and member server audience/role gates.
    pub async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfRecord>> {
        self.repository
            .list_featured_shelves(tenant_id, organization_id, require_mcp_scope(scope)?)
            .await
    }

    /// Curated shelves of the MCP scope with the governance columns Admin edits.
    pub async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfAdminRecord>> {
        self.repository
            .list_featured_shelves_admin(tenant_id, organization_id, require_mcp_scope(scope)?)
            .await
    }

    /// Place or replace one shelf and its whole member set.
    pub async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> McpResult<FeaturedShelfAdminRecord> {
        validate_featured_shelf_command(command)?;
        self.repository
            .upsert_featured_shelf(tenant_id, organization_id, operator_id, command)
            .await
    }

    /// Remove one shelf and its members. A missing shelf is not an error.
    pub async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> McpResult<()> {
        let shelf_code = shelf_code.trim();
        if shelf_code.is_empty() {
            return Err(McpServiceError::InvalidArgument(
                "featured shelfCode is required".to_string(),
            ));
        }
        self.repository
            .delete_featured_shelf(
                tenant_id,
                organization_id,
                require_mcp_scope(scope)?,
                shelf_code,
            )
            .await
    }
}

/// Normalizes the request scope and rejects any catalog this store does not own.
fn require_mcp_scope(scope: &str) -> McpResult<&str> {
    let scope = scope.trim();
    if is_mcp_featured_scope(scope) {
        Ok(FEATURED_MCP_SCOPE)
    } else {
        Err(McpServiceError::InvalidArgument(format!(
            "unsupported featured scope for the MCP catalog: {scope}; expected {FEATURED_MCP_SCOPE}"
        )))
    }
}
