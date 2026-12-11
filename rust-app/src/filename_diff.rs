//! Filename-only comparison; displayed text always remains the exact filename.
use crate::theme;
use eframe::egui::{self, FontId, Stroke, TextFormat, text::LayoutJob};
use std::path::Path;

#[derive(Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub changed: bool,
}
fn tokens(text: &str) -> Vec<&str> {
    let mut result = vec![];
    let mut start = 0;
    let mut previous = None;
    for (offset, ch) in text.char_indices() {
        let word = ch.is_alphanumeric();
        if previous.is_some_and(|p| p != word) {
            result.push(&text[start..offset]);
            start = offset;
        }
        previous = Some(word);
    }
    if start < text.len() {
        result.push(&text[start..]);
    }
    result
}
fn append(spans: &mut Vec<Span>, text: &str, changed: bool) {
    if let Some(last) = spans.last_mut().filter(|last| last.changed == changed) {
        last.text.push_str(text);
    } else {
        spans.push(Span {
            text: text.into(),
            changed,
        });
    }
}
pub fn compare(old: &str, new: &str) -> (Vec<Span>, Vec<Span>) {
    let (a, b) = (tokens(old), tokens(new));
    // Normal filenames are bounded by the filesystem. Keep malformed/long
    // provider data from allocating a large matrix in the UI thread.
    if a.len() > 256 || b.len() > 256 {
        return (
            vec![Span {
                text: old.into(),
                changed: old != new,
            }],
            vec![Span {
                text: new.into(),
                changed: old != new,
            }],
        );
    }
    let mut lengths = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lengths[i][j] = if a[i] == b[j] {
                1 + lengths[i + 1][j + 1]
            } else {
                lengths[i + 1][j].max(lengths[i][j + 1])
            };
        }
    }
    let (mut before, mut after) = (vec![], vec![]);
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            append(&mut before, a[i], false);
            append(&mut after, b[j], false);
            i += 1;
            j += 1;
        } else if i < a.len() && (j == b.len() || lengths[i + 1][j] >= lengths[i][j + 1]) {
            append(&mut before, a[i], true);
            i += 1;
        } else {
            append(&mut after, b[j], true);
            j += 1;
        }
    }
    (before, after)
}
pub fn layout(old: &str, new: &str, proposed: bool) -> LayoutJob {
    let (before, after) = compare(old, new);
    let mut job = LayoutJob::default();
    for span in if proposed { after } else { before } {
        job.append(
            &span.text,
            0.0,
            TextFormat {
                font_id: FontId::monospace(13.0),
                color: if !proposed {
                    theme::MUTED
                } else if span.changed {
                    theme::GREEN
                } else {
                    theme::TEXT
                },
                background: if proposed && span.changed {
                    theme::SELECTION
                } else {
                    egui::Color32::TRANSPARENT
                },
                strikethrough: if !proposed && span.changed {
                    Stroke::new(1.0_f32, theme::MUTED)
                } else {
                    Stroke::NONE
                },
                ..Default::default()
            },
        );
    }
    job
}
pub fn path_layout(old: &Path, new: &Path, proposed: bool) -> LayoutJob {
    let path = if proposed { new } else { old };
    let full = path.display().to_string();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let prefix = full.strip_suffix(name.as_ref()).unwrap_or_default();
    let mut result = LayoutJob::default();
    result.append(
        &format!("{}: {prefix}", if proposed { "New" } else { "Current" }),
        0.0,
        TextFormat {
            font_id: FontId::monospace(13.0),
            color: theme::MUTED,
            ..Default::default()
        },
    );
    let names = layout(
        &old.file_name().unwrap_or_default().to_string_lossy(),
        &new.file_name().unwrap_or_default().to_string_lossy(),
        proposed,
    );
    for section in names.sections {
        result.append(&names.text[section.byte_range], 0.0, section.format);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_unicode_text_and_marks_additions_and_removals() {
        for (old, new) in [
            ("Show.S01E02.1080p.mkv", "Show - S01E02 - Pilot.mkv"),
            ("été - café.mkv", "été - 東京.mkv"),
            ("same.mkv", "same.mkv"),
            ("Show extra.mkv", "Show.mkv"),
            ("", "Title.mkv"),
        ] {
            let (a, b) = compare(old, new);
            assert_eq!(a.iter().map(|s| s.text.as_str()).collect::<String>(), old);
            assert_eq!(b.iter().map(|s| s.text.as_str()).collect::<String>(), new);
            assert_eq!(layout(old, new, true).text, new);
            if old == new {
                assert!(a.iter().chain(&b).all(|s| !s.changed));
            }
        }
        let (a, b) = compare("Show.S01E02.1080p.mkv", "Show - S01E02 - Pilot.mkv");
        assert!(a.iter().any(|s| s.changed && s.text.contains("1080p")));
        assert!(b.iter().any(|s| s.changed && s.text.contains("Pilot")));
        assert!(b.iter().any(|s| !s.changed && s.text.contains("S01E02")));
    }
    #[test]
    fn complete_paths_remain_present_in_the_review() {
        let old = Path::new("/demo/share/old.mkv");
        let new = Path::new("/demo/share/New (2024).mkv");
        assert_eq!(
            path_layout(old, new, false).text,
            format!("Current: {}", old.display())
        );
        assert_eq!(
            path_layout(old, new, true).text,
            format!("New: {}", new.display())
        );
    }
}
