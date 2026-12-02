//! Settings and the current sheet, saved as small JSON files.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::stroke::Tool;
use crate::theme::Look;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ToolSave {
    pub tool: Tool,
    pub size: f32,
    pub opacity: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    pub ink: u32,
    pub ink_name: String,
    pub tools: Vec<ToolSave>,
    pub tool: Tool,
    pub last_draw: Tool,
    pub fmt: String,
    pub dpi: u32,
    pub save_dir: Option<String>,
    /// The Arabic pen's nib angle (degrees) and thickness (px).
    pub qalam_angle: Option<f32>,
    pub qalam_nib_h: Option<f32>,
    /// The Arabic pen's ink effect (its key) and 3D relief.
    pub qalam_fx: Option<String>,
    pub qalam_relief: Option<crate::inkfx::Relief>,
    pub qalam_shape: Option<crate::inkfx::Shape>,
    /// The height of the rows ruled on the sheet (0 or none = no rows).
    pub rows: Option<f32>,
    /// The paper is pinned (touches do not slide it).
    pub pinned: Option<bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            look: Look::Light,
            ink: 0xe5252a,
            ink_name: "Red".into(),
            tools: vec![],
            tool: Tool::Pencil,
            last_draw: Tool::Pencil,
            fmt: "png".into(),
            dpi: 300,
            save_dir: None,
            qalam_angle: None,
            qalam_nib_h: None,
            qalam_fx: None,
            qalam_relief: None,
            qalam_shape: None,
            rows: None,
            pinned: None,
        }
    }
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Writes next to the target first, then renames, so a crash never leaves half a file.
pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec(value).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}
