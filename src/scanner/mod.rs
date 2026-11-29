pub mod thumbs;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::RotationMediaFilter;

/// Returns true when both paths point to the same file. The plain comparison
/// covers the common case; canonicalization catches symlinked Pictures folders
/// and paths written by older Aura versions.
pub fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

/// True when `path` lives inside `base`, resolving symlinks when the plain
/// prefix check fails (for example `~/Pictures` pointing elsewhere).
pub fn path_in(path: &Path, base: &Path) -> bool {
    if path.starts_with(base) {
        return true;
    }
    match (std::fs::canonicalize(path), std::fs::canonicalize(base)) {
        (Ok(p), Ok(b)) => p.starts_with(b),
        _ => false,
    }
}

pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "webm", "mkv", "avi", "mov"];
pub const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];

/// Shared playlist selection used by the app and by the CLI commands. Favorites
/// keep their historical fallback: selecting favorites before marking any does
/// not leave rotation stranded. A media-type filter, however, is strict: if the
/// user asks for only static or only live wallpapers, unmatched pools stay empty.
pub fn rotation_pool_refs<'a>(
    items: &'a [VideoItem],
    favorites: &HashSet<String>,
    only_favorites: bool,
    media_filter: RotationMediaFilter,
) -> Vec<&'a VideoItem> {
    let base: Vec<&VideoItem> = if only_favorites {
        let favs: Vec<&VideoItem> = items
            .iter()
            .filter(|item| favorites.contains(item.path.to_string_lossy().as_ref()))
            .collect();
        if favs.is_empty() {
            items.iter().collect()
        } else {
            favs
        }
    } else {
        items.iter().collect()
    };

    base.into_iter()
        .filter(|item| match media_filter {
            RotationMediaFilter::All => true,
            RotationMediaFilter::Live => item.is_video,
            RotationMediaFilter::Static => !item.is_video,
        })
        .collect()
}

pub fn rotation_pool_paths(
    items: &[VideoItem],
    favorites: &HashSet<String>,
    only_favorites: bool,
    media_filter: RotationMediaFilter,
) -> Vec<PathBuf> {
    rotation_pool_refs(items, favorites, only_favorites, media_filter)
        .into_iter()
        .map(|item| item.path.clone())
        .collect()
}

pub fn is_supported_wallpaper_ext(ext: &str) -> bool {
    let lower = ext.to_lowercase();
    VIDEO_EXTENSIONS.contains(&lower.as_str()) || IMAGE_EXTENSIONS.contains(&lower.as_str())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoItem {
    pub path: PathBuf,
    pub name: String,
    pub name_lower: String,
    pub size_bytes: u64,
    pub size_formatted: String,
    pub modified: u64,
    /// Unix timestamp of the moment the user imported this file into Aura.
    /// `None` for files discovered by scanning a folder.
    pub added_at: Option<u64>,
    pub thumb_path: Option<PathBuf>,
    pub is_video: bool,
    pub is_downloaded: bool,
}

impl VideoItem {
    pub fn new(
        path: PathBuf,
        name: String,
        size_bytes: u64,
        size_formatted: String,
        modified: u64,
        thumb_path: Option<PathBuf>,
    ) -> Self {
        let is_video = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| VIDEO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
            .unwrap_or(false);
        let online_dir = crate::online::wallpapers_online_dir();
        let is_downloaded = path_in(&path, &online_dir);
        let name_lower = name.to_lowercase();
        Self {
            path,
            name,
            name_lower,
            size_bytes,
            size_formatted,
            modified,
            added_at: None,
            thumb_path,
            is_video,
            is_downloaded,
        }
    }

    /// Attaches the import timestamp used by the "newest/oldest" library sort.
    pub fn with_added_at(mut self, added_at: Option<u64>) -> Self {
        self.added_at = added_at;
        self
    }

    /// Timestamp used for library recency: the import time when the file was
    /// added manually, otherwise the file's modification time. Taking the max
    /// keeps a re-downloaded file recent as well.
    pub fn recency(&self) -> u64 {
        self.modified.max(self.added_at.unwrap_or(0))
    }

    #[allow(dead_code)]
    #[inline]
    pub fn is_video(&self) -> bool {
        self.is_video
    }

    #[allow(dead_code)]
    #[inline]
    pub fn is_image(&self) -> bool {
        !self.is_video
    }

    #[allow(dead_code)]
    #[inline]
    pub fn is_downloaded(&self) -> bool {
        self.is_downloaded
    }
}

fn resolve_or_link_thumb(path: &Path) -> Option<PathBuf> {
    let potential_thumb = thumbs::thumb_path_for_video(path);

    if potential_thumb.exists() {
        if let Ok(meta) = potential_thumb.metadata() {
            // If the thumbnail is larger than 350KB, it's an uncompressed or full-HD image.
            // Remove it so generate_thumbnail produces a crisp compact 480x270 thumbnail (~30KB).
            if meta.len() > 350_000 {
                let _ = std::fs::remove_file(&potential_thumb);
                return None;
            }
        }
        return Some(potential_thumb);
    }

    // If it's a downloaded online wallpaper, check if its preloaded online thumbnail exists
    let online_dir = crate::online::wallpapers_online_dir();
    if path.starts_with(&online_dir) {
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let online_thumbs_dir = crate::online::cache::thumbs_online_cache_dir();
            for ext in &["jpg", "jpeg", "png", "webp"] {
                let candidate = online_thumbs_dir.join(format!("{}.{}", stem, ext));
                if candidate.exists() {
                    // Only reuse if it's genuinely a compact thumbnail
                    let is_compact = candidate.metadata().map(|m| m.len() <= 350_000).unwrap_or(false);
                    if is_compact {
                        return Some(candidate);
                    }
                }
            }
        }
    }

    None
}

pub fn scan_directories(
    dirs: &[String],
    extra_files: &[String],
    hidden: &[String],
    added_at: &HashMap<String, u64>,
) -> Vec<VideoItem> {
    let mut items = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    // Ensure the online wallpapers dir is always scanned
    let online_dir = crate::online::wallpapers_online_dir().to_string_lossy().to_string();
    let mut all_dirs = dirs.to_vec();
    if !all_dirs.contains(&online_dir) {
        all_dirs.insert(0, online_dir);
    }

    // Resolve the hidden list once. Canonical paths let us match entries even
    // when the folder is reached through a symlink.
    let hidden_paths: HashSet<PathBuf> = hidden
        .iter()
        .map(|entry| {
            let path = Path::new(entry);
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        })
        .collect();
    let is_hidden = |path: &Path| -> bool {
        if hidden_paths.is_empty() {
            return false;
        }
        if hidden_paths.contains(path) {
            return true;
        }
        std::fs::canonicalize(path)
            .map(|canonical| hidden_paths.contains(&canonical))
            .unwrap_or(false)
    };

    // Import timestamps are keyed by the path stored in the config. Index the
    // canonical form as well so symlinked or normalized paths still match.
    let added_index: HashMap<PathBuf, u64> = added_at
        .iter()
        .filter_map(|(entry, timestamp)| {
            std::fs::canonicalize(entry)
                .ok()
                .map(|canonical| (canonical, *timestamp))
        })
        .collect();
    let added_for = |path: &Path| -> Option<u64> {
        if added_at.is_empty() {
            return None;
        }
        if let Some(timestamp) = added_at.get(path.to_string_lossy().as_ref()) {
            return Some(*timestamp);
        }
        std::fs::canonicalize(path)
            .ok()
            .and_then(|canonical| added_index.get(&canonical).copied())
    };

    // 1. Scan configured directories
    for dir_str in &all_dirs {
        let dir = Path::new(dir_str);
        if !dir.exists() {
            continue;
        }

        for entry in WalkDir::new(dir).max_depth(2).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();
            if is_hidden(path) {
                continue;
            }
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if is_supported_wallpaper_ext(ext) {
                        let canonical = path.to_path_buf();
                        if seen_paths.insert(canonical.clone()) {
                            let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Wallpaper".into());
                            let meta = entry.metadata().ok();
                            let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                            let size_formatted = format_file_size(size_bytes);
                            let modified = meta
                                .and_then(|m| m.modified().ok())
                                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                .map(|d| d.as_secs())
                                .unwrap_or(0);

                            let thumb_path = resolve_or_link_thumb(path);
                            let imported_at = added_for(path);

                            items.push(VideoItem::new(
                                canonical,
                                name,
                                size_bytes,
                                size_formatted,
                                modified,
                                thumb_path,
                            ).with_added_at(imported_at));
                        }
                    }
                }
            }
        }
    }

    // 2. Scan individually added custom files (via XDG Picker or Drag & Drop)
    for file_str in extra_files {
        let path = Path::new(file_str);
        if is_hidden(path) {
            continue;
        }
        if path.is_file() {
            let canonical = path.to_path_buf();
            if seen_paths.insert(canonical.clone()) {
                let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Wallpaper".into());
                let meta = path.metadata().ok();
                let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let size_formatted = format_file_size(size_bytes);
                let modified = meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);

                let thumb_path = resolve_or_link_thumb(path);
                let imported_at = added_for(path);

                items.push(VideoItem::new(
                    canonical,
                    name,
                    size_bytes,
                    size_formatted,
                    modified,
                    thumb_path,
                ).with_added_at(imported_at));
            }
        }
    }

    // Sort alphabetically by name using precomputed name_lower
    items.sort_by(|a, b| a.name_lower.cmp(&b.name_lower));
    items
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_file_size() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(500), "500 B");
        assert_eq!(format_file_size(1024), "1 KB");
        assert_eq!(format_file_size(1536), "2 KB");
        assert_eq!(format_file_size(10 * 1024 * 1024), "10.0 MB");
        assert_eq!(format_file_size(2 * 1024 * 1024 * 1024), "2.0 GB");
    }

    #[test]
    fn test_video_extensions() {
        assert!(VIDEO_EXTENSIONS.contains(&"mp4"));
        assert!(VIDEO_EXTENSIONS.contains(&"webm"));
        assert!(VIDEO_EXTENSIONS.contains(&"mkv"));
        assert!(VIDEO_EXTENSIONS.contains(&"avi"));
        assert!(VIDEO_EXTENSIONS.contains(&"mov"));
        assert!(!VIDEO_EXTENSIONS.contains(&"png"));
        assert!(!VIDEO_EXTENSIONS.contains(&"exe"));
    }

    #[test]
    fn test_image_and_supported_extensions() {
        assert!(IMAGE_EXTENSIONS.contains(&"jpg"));
        assert!(IMAGE_EXTENSIONS.contains(&"jpeg"));
        assert!(IMAGE_EXTENSIONS.contains(&"png"));
        assert!(IMAGE_EXTENSIONS.contains(&"webp"));
        assert!(is_supported_wallpaper_ext("mp4"));
        assert!(is_supported_wallpaper_ext("JPG"));
        assert!(is_supported_wallpaper_ext("PNG"));
        assert!(!is_supported_wallpaper_ext("exe"));
        assert!(!is_supported_wallpaper_ext("txt"));
    }

    #[test]
    fn test_video_item_methods() {
        let vid = VideoItem::new(
            PathBuf::from("/home/antwny/Videos/cool.mp4"),
            "cool".into(),
            10_000_000,
            "10 MB".into(),
            1700000000,
            None,
        );
        assert!(vid.is_video());
        assert!(!vid.is_image());
        assert!(!vid.is_downloaded());
        assert_eq!(vid.size_bytes, 10_000_000);
        assert_eq!(vid.modified, 1700000000);

        let img = VideoItem::new(
            crate::online::wallpapers_online_dir().join("bing_123.jpg"),
            "bing_123".into(),
            2_000_000,
            "2 MB".into(),
            1700000500,
            None,
        );
        assert!(!img.is_video());
        assert!(img.is_image());
        assert!(img.is_downloaded());
    }

    #[test]
    fn test_resolve_or_link_thumb_online() {
        let online_dir = crate::online::wallpapers_online_dir();
        let thumbs_dir = crate::online::cache::thumbs_online_cache_dir();
        let wallpaper_file = online_dir.join("test_online_sample.jpg");
        let online_thumb = thumbs_dir.join("test_online_sample.jpg");

        // Create a dummy online thumbnail
        let _ = std::fs::write(&online_thumb, b"dummy-thumb-content");

        let resolved = resolve_or_link_thumb(&wallpaper_file);
        assert!(resolved.is_some());
        let p = resolved.unwrap();
        assert!(p.exists());

        // Clean up test file
        let _ = std::fs::remove_file(&online_thumb);
    }

    #[test]
    fn test_video_items_sorting() {
        let v1 = VideoItem::new(
            PathBuf::from("/a.mp4"),
            "A".into(),
            100,
            "100 B".into(),
            1000,
            None,
        );
        let v2 = VideoItem::new(
            PathBuf::from("/b.mp4"),
            "B".into(),
            200,
            "200 B".into(),
            2000,
            None,
        );
        let v3 = VideoItem::new(
            PathBuf::from("/c.mp4"),
            "C".into(),
            300,
            "300 B".into(),
            1500,
            None,
        );

        let mut list = vec![v1, v2, v3];

        // Sort by newest
        list.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name_lower.cmp(&b.name_lower)));
        assert_eq!(list[0].name, "B");
        assert_eq!(list[1].name, "C");
        assert_eq!(list[2].name, "A");

        // Sort by oldest
        list.sort_by(|a, b| a.modified.cmp(&b.modified).then_with(|| a.name_lower.cmp(&b.name_lower)));
        assert_eq!(list[0].name, "A");
        assert_eq!(list[1].name, "C");
        assert_eq!(list[2].name, "B");
    }

    #[test]
    fn test_resolve_oversized_thumb_purged() {
        let dummy_wallpaper = PathBuf::from("/tmp/test_heavy_wallpaper_123.mp4");
        let thumb_path = thumbs::thumb_path_for_video(&dummy_wallpaper);
        if let Some(parent) = thumb_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Write a 400KB dummy thumbnail
        let dummy_data = vec![0u8; 400_000];
        let _ = std::fs::write(&thumb_path, dummy_data);
        assert!(thumb_path.exists());

        // resolve_or_link_thumb should detect it is > 350KB, remove it, and return None
        let resolved = resolve_or_link_thumb(&dummy_wallpaper);
        assert!(resolved.is_none());
        assert!(!thumb_path.exists());
    }

    #[test]
    fn test_rotation_pool_media_filter_and_favorites() {
        let video = VideoItem::new(
            PathBuf::from("/video.mp4"),
            "video".into(),
            1,
            "1 B".into(),
            1,
            None,
        );
        let image = VideoItem::new(
            PathBuf::from("/image.png"),
            "image".into(),
            1,
            "1 B".into(),
            1,
            None,
        );
        let items = vec![video, image];
        let mut favorites = HashSet::new();
        favorites.insert("/video.mp4".to_string());

        let all = rotation_pool_refs(&items, &favorites, false, RotationMediaFilter::All);
        assert_eq!(all.len(), 2);

        let live = rotation_pool_refs(&items, &favorites, false, RotationMediaFilter::Live);
        assert_eq!(live.len(), 1);
        assert!(live[0].is_video);

        let statics = rotation_pool_refs(&items, &favorites, false, RotationMediaFilter::Static);
        assert_eq!(statics.len(), 1);
        assert!(!statics[0].is_video);

        let favs = rotation_pool_refs(&items, &favorites, true, RotationMediaFilter::All);
        assert_eq!(favs.len(), 1);
        assert!(favs[0].is_video);

        favorites.clear();
        let fallback = rotation_pool_refs(&items, &favorites, true, RotationMediaFilter::All);
        assert_eq!(fallback.len(), 2, "empty favorites keep the historical all-media fallback");
    }

    #[test]
    fn test_scan_filters_hidden_and_keeps_import_timestamp() {
        let dir = tempfile::tempdir().expect("tempdir");
        let visible = dir.path().join("visible.mp4");
        let hidden = dir.path().join("hidden.mp4");
        std::fs::write(&visible, b"x").expect("write visible");
        std::fs::write(&hidden, b"x").expect("write hidden");

        let mut added_at = HashMap::new();
        added_at.insert(visible.to_string_lossy().to_string(), 42u64);

        let items = scan_directories(
            &[dir.path().to_string_lossy().to_string()],
            &[],
            &[hidden.to_string_lossy().to_string()],
            &added_at,
        );

        assert!(items.iter().any(|item| item.path == visible));
        assert!(!items.iter().any(|item| item.path == hidden));
        let item = items.iter().find(|item| item.path == visible).expect("visible item");
        assert_eq!(item.added_at, Some(42));
        assert!(item.recency() >= 42);
    }

    #[cfg(unix)]
    #[test]
    fn test_same_path_and_path_in_resolve_symlinks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let real = dir.path().join("real.mp4");
        std::fs::write(&real, b"x").expect("write real");
        let link = dir.path().join("link.mp4");
        std::os::unix::fs::symlink(&real, &link).expect("symlink file");
        let base_link = dir.path().join("base-link");
        std::os::unix::fs::symlink(dir.path(), &base_link).expect("symlink dir");

        assert!(same_path(&real, &link));
        assert!(path_in(&real, &base_link));
        assert!(!same_path(&real, &dir.path().join("other.mp4")));
    }
}

