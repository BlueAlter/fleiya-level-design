//! Tag editing helpers for enum definitions.
//!
//! Enum tags live on [`EnumDef::tags`], exactly like entity, layer and tileset
//! definitions, and are persisted with the definition files. The tag row only
//! emits [`TagEvent`]s, so applying them lives here where it can be unit tested
//! without an egui frame.

use mv_core::defs::EnumDef;
use mv_core::marking::normalize_tag;

use crate::shared::ui::tag_row::TagEvent;

/// Applies one [`TagEvent`] to the enum list.
///
/// Renames follow LDtk's `TagEditor`: the same tag is renamed in every enum, not
/// only in the edited one. Returns true when anything changed.
pub fn apply_tag_event(enums: &mut [EnumDef], enum_idx: usize, event: TagEvent) -> bool {
    match event {
        TagEvent::Add(tag) => enums
            .get_mut(enum_idx)
            .is_some_and(|def| add_tag(&mut def.tags, &tag)),
        TagEvent::Remove(tag) => enums
            .get_mut(enum_idx)
            .is_some_and(|def| remove_tag(&mut def.tags, &tag)),
        TagEvent::Rename { from, to } => rename_tag_in_enums(enums, &from, &to),
    }
}

/// Adds `raw` to `tags`, trimming it and ignoring case-insensitive duplicates.
pub fn add_tag(tags: &mut Vec<String>, raw: &str) -> bool {
    let Some(tag) = normalize_tag(raw) else {
        return false;
    };
    if tags
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&tag))
    {
        return false;
    }
    tags.push(tag);
    true
}

/// Removes `tag` from `tags` (case-insensitive). Returns true when it was present.
pub fn remove_tag(tags: &mut Vec<String>, tag: &str) -> bool {
    let Some(tag) = normalize_tag(tag) else {
        return false;
    };
    let before = tags.len();
    tags.retain(|existing| !existing.eq_ignore_ascii_case(&tag));
    tags.len() != before
}

/// Renames `from` to `to` across every enum definition.
///
/// When an enum already carries `to`, the duplicate is dropped so one enum never
/// lists the same tag twice. Returns true when any enum changed.
pub fn rename_tag_in_enums(enums: &mut [EnumDef], from: &str, to: &str) -> bool {
    let Some(to) = normalize_tag(to) else {
        return false;
    };
    let from = from.trim();
    if from.is_empty() {
        return false;
    }

    let mut changed = false;
    for enum_def in enums.iter_mut() {
        let mut touched = false;
        for tag in &mut enum_def.tags {
            if tag.eq_ignore_ascii_case(from) && *tag != to {
                *tag = to.clone();
                touched = true;
            }
        }
        if !touched {
            continue;
        }
        let before = enum_def.tags.len();
        let mut seen: Vec<String> = Vec::with_capacity(before);
        enum_def.tags.retain(|tag| {
            if seen.iter().any(|s| s.eq_ignore_ascii_case(tag)) {
                false
            } else {
                seen.push(tag.clone());
                true
            }
        });
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::id::EnumDefId;

    fn enum_with(tags: &[&str]) -> EnumDef {
        let mut def = EnumDef::new(EnumDefId(1), "Biome");
        def.tags = tags.iter().map(|t| t.to_string()).collect();
        def
    }

    #[test]
    fn add_tag_normalizes_and_dedupes_case_insensitively() {
        let mut tags = vec!["Terrain".to_string()];
        assert!(!add_tag(&mut tags, " terrain "));
        assert!(!add_tag(&mut tags, "   "));
        assert!(add_tag(&mut tags, " Actors "));
        assert_eq!(tags, vec!["Terrain", "Actors"]);
    }

    #[test]
    fn remove_tag_is_case_insensitive() {
        let mut tags = vec!["Terrain".to_string(), "Actors".to_string()];
        assert!(remove_tag(&mut tags, "terrain"));
        assert!(!remove_tag(&mut tags, "terrain"));
        assert_eq!(tags, vec!["Actors"]);
    }

    #[test]
    fn rename_applies_to_every_enum_and_merges_duplicates() {
        let mut enums = vec![
            enum_with(&["Terrain", "Dungeon"]),
            EnumDef {
                id: EnumDefId(2),
                tags: vec!["dungeon".to_string()],
                ..enum_with(&[])
            },
        ];

        assert!(rename_tag_in_enums(&mut enums, "Dungeon", "Terrain"));
        assert_eq!(enums[0].tags, vec!["Terrain"]);
        assert_eq!(enums[1].tags, vec!["Terrain"]);

        // Renaming to an empty name and renaming an unknown tag change nothing.
        assert!(!rename_tag_in_enums(&mut enums, "Terrain", "  "));
        assert!(!rename_tag_in_enums(&mut enums, "Missing", "Other"));
    }

    #[test]
    fn apply_tag_event_scopes_add_and_remove_to_one_enum() {
        let mut enums = vec![
            enum_with(&[]),
            EnumDef {
                id: EnumDefId(2),
                ..enum_with(&["Shared"])
            },
        ];

        assert!(apply_tag_event(
            &mut enums,
            0,
            TagEvent::Add("Shared".to_string())
        ));
        assert_eq!(enums[0].tags, vec!["Shared"]);
        assert_eq!(enums[1].tags, vec!["Shared"]);

        assert!(apply_tag_event(
            &mut enums,
            0,
            TagEvent::Remove("shared".to_string())
        ));
        assert!(enums[0].tags.is_empty());
        assert_eq!(enums[1].tags, vec!["Shared"]);
    }
}
