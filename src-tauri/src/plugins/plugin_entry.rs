use std::path::PathBuf;

use super::plugin_manifest::PluginManifest;
use super::plugin_schema::PluginSchema;
#[derive(Debug, Clone)]
pub struct PluginEntry {
    pub manifest: PluginManifest,
    pub path: PathBuf,
}
