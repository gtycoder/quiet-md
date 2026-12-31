//! The six fixed spaces of the rail and what each one is called and drawn with.

use fdl_core::space::Space;

/// The rail's order.
pub const ORDER: [Space; 6] = Space::ALL;

pub fn label(space: Space) -> &'static str {
    match space {
        Space::QuickNotes => crate::l10n::tr("小记", "Quick Notes"),
        Space::Library => crate::l10n::tr("知识库", "Library"),
        Space::Diary => crate::l10n::tr("日记", "Diary"),
        Space::AiWriting => crate::l10n::tr("AI 写作", "AI Writing"),
        Space::Tags => crate::l10n::tr("标签", "Tags"),
        Space::LocalFiles => crate::l10n::tr("本地文件", "Local Files"),
    }
}

pub fn icon(space: Space) -> &'static str {
    match space {
        Space::QuickNotes => "sticky-note",
        Space::Library => "library",
        Space::Diary => "ft-date",
        Space::AiWriting => "sparkles",
        Space::Tags => "tag",
        Space::LocalFiles => "folder",
    }
}

/// Spaces whose content is not there yet: their page says so.
pub fn coming_later(space: Space) -> Option<(&'static str, &'static str)> {
    match space {
        Space::Tags => Some((crate::l10n::tr("标签", "Tags"), crate::l10n::tr("标签聚合会在这里出现，稍后再做。", "Your tags will gather here soon."))),
        Space::AiWriting => Some((crate::l10n::tr("AI 写作", "AI Writing"), crate::l10n::tr("AI 写作会在这里出现，稍后再做。", "AI writing will live here soon."))),
        _ => None,
    }
}