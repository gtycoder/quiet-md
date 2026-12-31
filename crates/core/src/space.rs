//! The six spaces the app's rail shows, and the role a top-level folder plays in them.
//!
//! A folder's role is in its `.quiet/space.json`: the role follows the folder, its sync and its
//! backups. `AiWriting` and `Tags` are virtual spaces: no folder can carry them. The file is
//! ignored by older builds (the library layout, and its FORMAT, do not change).

use crate::vfs::PathExt as _;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The six spaces, in the rail's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Space {
    QuickNotes,
    Library,
    Diary,
    AiWriting,
    Tags,
    LocalFiles,
}

impl Space {
    pub const ALL: [Space; 6] = [Space::QuickNotes, Space::Library, Space::Diary, Space::AiWriting, Space::Tags, Space::LocalFiles];
    /// The file inside `.quiet/` that says which folder role this is.
    pub const FILE: &'static str = "space.json";

    /// The name in `.quiet/space.json` and in the tab layouts.
    pub fn id(self) -> &'static str {
        match self {
            Space::QuickNotes => "quick-notes",
            Space::Library => "library",
            Space::Diary => "diary",
            Space::AiWriting => "ai-writing",
            Space::Tags => "tags",
            Space::LocalFiles => "local-files",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> { Self::ALL.into_iter().find(|s| s.id() == id) }

    /// Whether this space is a top-level folder's role (otherwise it is virtual).
    pub fn is_folder(self) -> bool { !matches!(self, Space::AiWriting | Space::Tags) }

    /// The role stored in `root`'s `.quiet/space.json`, if the file is there and names a folder role.
    pub fn read(root: &Path) -> Option<Self> {
        #[derive(Deserialize)]
        struct Marker { space: Space }
        let bytes = crate::vfs::read(root.join(crate::library_paths::INTERNAL).join(Self::FILE)).ok()?;
        let marker: Marker = serde_json::from_slice(&bytes).ok()?;
        marker.space.is_folder().then_some(marker.space)
    }

    /// Write `root`'s `.quiet/space.json`. The directory is created when missing.
    pub fn write(root: &Path, space: Self) -> anyhow::Result<()> {
        #[derive(Serialize)]
        struct Marker { v: u32, space: Space }
        let dir = root.join(crate::library_paths::INTERNAL);
        crate::vfs::create_dir_all(&dir)?;
        let bytes = serde_json::to_vec_pretty(&Marker { v: 1, space })?;
        crate::disk::write_atomic(&dir.join(Self::FILE), &bytes)?;
        Ok(())
    }
}

/// Whether a top-level folder's role marker is there at all (for tests and migrations).
pub fn has_marker(root: &Path) -> bool { root.join(crate::library_paths::INTERNAL).join(Space::FILE).fs_exists() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfs::TestDir;

    #[test]
    fn the_roles_round_trip_and_virtual_spaces_are_not_folder_roles() {
        let lib = TestDir::new("quiet-space-role");
        assert_eq!(Space::read(&lib), None);
        for space in [Space::Library, Space::QuickNotes, Space::Diary, Space::LocalFiles] {
            Space::write(&lib, space).unwrap();
            assert_eq!(Space::read(&lib), Some(space));
            assert!(has_marker(&lib));
        }
        for space in [Space::AiWriting, Space::Tags] {
            Space::write(&lib, space).unwrap();
            assert_eq!(Space::read(&lib), None, "virtual spaces cannot be a folder's role");
        }
        assert_eq!(Space::from_id("quick-notes"), Some(Space::QuickNotes));
        assert_eq!(Space::ALL.map(Space::id), ["quick-notes", "library", "diary", "ai-writing", "tags", "local-files"]);
    }
}
