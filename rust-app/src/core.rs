use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};

static EP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^a-z0-9])(?:s(\d{1,2})[ ._-]*e(\d{1,3})|(\d{1,2})x(\d{2,3})|season[ ._-]*(\d{1,2})[ ._-]+episode[ ._-]*(\d{1,3}))").unwrap()
});
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:19|20)\d{2}\b").unwrap());
static QUALITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[ ._\[(\-])(?:2160p|1080[pi]|720p|576p|480p|4k|bluray|blu[ ._-]?ray|bdrip|brrip|webrip|web[ ._-]?dl|hdtv|dvdrip|remux|x26[45]|h[ ._-]?26[45]|hevc|avc|hdr10?\+?|10bit)(?:[^a-z0-9]|$)").unwrap()
});
static MULTI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:[ ,._]*e[ ._-]*\d{1,3}|[ ._]*[-+&][ ._-]*(?:e|s\d{1,2}e)?\d{1,3}|x\d{1,3}|s\d{1,2}[ ._-]*e\d{1,3}|[ ._]+\d{1,3}(?:[^a-z0-9]|$))")
        .unwrap()
});
static DATE_EP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^0-9])(?:19|20)\d{2}[ ._-](?:0[1-9]|1[0-2])[ ._-](?:0[1-9]|[12]\d|3[01])(?:[^0-9]|$)").unwrap()
});
static ABSOLUTE_EP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?: - |[ ._]EP?[ ._-]?)(\d{1,3})(?:[ ._\[(]|$)").unwrap());
static SEASON_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[ ._-])(?:s\d{1,2}|season[ ._-]*\d{1,2})(?:[^a-z0-9]|$)").unwrap()
});
static RELEASE_GROUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[[^\]]+\][ ._-]+").unwrap());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Movie,
    Tv,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Movie => "Movie",
            Self::Tv => "TV",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub device: u64,
    pub inode: u64,
    pub size: u64,
    pub modified_ns: u64,
}
pub fn identity(path: &Path) -> Result<Identity> {
    let meta =
        fs::symlink_metadata(path).with_context(|| format!("Cannot read {}", path.display()))?;
    ensure!(
        meta.is_file() && !meta.file_type().is_symlink(),
        "Not a regular media file: {}",
        path.display()
    );
    #[cfg(unix)]
    let (device, inode) = {
        use std::os::unix::fs::MetadataExt;
        (meta.dev(), meta.ino())
    };
    #[cfg(not(unix))]
    let (device, inode) = (0, 0);
    let modified_ns = meta
        .modified()?
        .duration_since(UNIX_EPOCH)?
        .as_nanos()
        .try_into()
        .context("File timestamp is out of range")?;
    Ok(Identity {
        device,
        inode,
        size: meta.len(),
        modified_ns,
    })
}

#[derive(Debug, Clone)]
pub struct Media {
    pub path: PathBuf,
    pub kind: Kind,
    pub query: String,
    pub year: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub proposed: String,
    pub source: String,
    pub parsing_warning: Option<String>,
    pub identity: Identity,
}
impl Media {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn extension(&self) -> String {
        self.path
            .extension()
            .map(|x| format!(".{}", x.to_string_lossy()))
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Match {
    pub id: Option<u64>,
    pub title: String,
    pub year: String,
    pub label: String,
    pub description: String,
    pub source: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Episode {
    pub season: Option<u32>,
    pub number: Option<u32>,
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
}

pub fn parse(path: PathBuf) -> Result<Media> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ep = EP.captures(&stem);
    let quality_stop = QUALITY.find(&stem).map(|m| m.start()).unwrap_or(stem.len());
    let marker_stop = ep.as_ref().map(|c| c.get(0).unwrap().start());
    let date = DATE_EP.find(&stem);
    let absolute = ABSOLUTE_EP.find(&stem);
    let season_only = SEASON_ONLY.find(&stem);
    let stop = marker_stop
        .or_else(|| date.map(|m| m.start()))
        .or_else(|| absolute.map(|m| m.start()))
        .or_else(|| season_only.map(|m| m.start()))
        .unwrap_or(quality_stop)
        .min(quality_stop);
    let mut prefix = stem[..stop].to_owned();
    // Only discard a bracketed release group when a textual title follows it.
    if let Some(group) = RELEASE_GROUP.find(&prefix)
        && prefix[group.end()..].chars().any(char::is_alphabetic)
    {
        prefix = prefix[group.end()..].to_owned();
    }
    let normalized = prefix.replace(['.', '_'], " ");
    // The final year is usually release metadata; a leading numeric title
    // (1917, 2001: A Space Odyssey) must remain part of the search title.
    let year = YEAR
        .find_iter(&normalized)
        .filter(|m| {
            !normalized[..m.start()]
                .trim_matches([' ', '-', '[', ']', '(', ')'])
                .is_empty()
        })
        .last();
    let title_end = year.map(|m| m.start()).unwrap_or(normalized.len());
    let title = normalized[..title_end].trim_matches([' ', '-', '[', ']', '(', ')']);
    let query = if title.is_empty() {
        stem.to_string()
    } else {
        title.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let season = ep
        .as_ref()
        .and_then(|c| c.get(1).or_else(|| c.get(3)).or_else(|| c.get(5)))
        .and_then(|v| v.as_str().parse().ok());
    let episode = ep
        .as_ref()
        .and_then(|c| c.get(2).or_else(|| c.get(4)).or_else(|| c.get(6)))
        .and_then(|v| v.as_str().parse().ok());
    let parsing_warning = if let Some(marker) = ep.as_ref().and_then(|c| c.get(0)) {
        if stem[marker.end()..].starts_with(|c: char| c.is_ascii_digit()) {
            Some("Episode number exceeds the supported three digits. Supply an explicit filename in Adjust this file.".into())
        } else if EP.find_iter(&stem).count() > 1 || MULTI.is_match(&stem[marker.end()..]) {
            Some("Multiple episodes in one file. Use Adjust this file to supply an explicit name; automatic batch matching is skipped.".into())
        } else {
            None
        }
    } else if date.is_some() {
        Some("Date-based episode numbering needs a season and episode. Use Adjust this file and Match only this file.".into())
    } else if absolute.is_some() {
        Some("Possible absolute episode numbering. Choose the media type and set the season/episode explicitly in Adjust this file.".into())
    } else if season_only.is_some() {
        Some(
            "Season found without an episode number. Set both in Adjust this file before matching."
                .into(),
        )
    } else {
        None
    };
    let item = Media {
        identity: identity(&path)?,
        kind: if ep.is_some() || parsing_warning.is_some() {
            Kind::Tv
        } else {
            Kind::Movie
        },
        query,
        year: year.map(|y| y.as_str().to_owned()).unwrap_or_default(),
        parsing_warning,
        season,
        episode,
        proposed: String::new(),
        source: String::new(),
        path: path.clone(),
    };
    Ok(item)
}

pub struct Scan {
    pub items: Vec<Media>,
    pub warnings: Vec<String>,
}
pub fn scan(folder: &Path, recursive: bool) -> Result<Scan> {
    let folder = folder
        .canonicalize()
        .context("Choose an existing folder or mounted network share")?;
    ensure!(folder.is_dir(), "Choose a folder, rather than a file");
    let walker = walkdir::WalkDir::new(folder)
        .follow_links(false)
        .max_depth(if recursive { usize::MAX } else { 1 });
    let mut report = Scan {
        items: vec![],
        warnings: vec![],
    };
    for entry in walker.into_iter().filter_entry(|e| {
        e.depth() == 0
            || !e.file_type().is_dir()
            || !e.file_name().to_string_lossy().starts_with('.')
    }) {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                report.warnings.push(e.to_string());
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let extension = entry
            .path()
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if ![
            "mkv", "mp4", "avi", "mov", "m4v", "wmv", "webm", "ts", "mpg", "mpeg",
        ]
        .contains(&extension.as_str())
        {
            continue;
        }
        match parse(entry.into_path()) {
            Ok(item) => report.items.push(item),
            Err(e) => report.warnings.push(format!("{e:#}")),
        }
    }
    report.items.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(report)
}

pub fn safe_name(name: &str) -> Result<String> {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                " - ".to_owned()
            } else {
                c.to_string()
            }
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches([' ', '.']).to_owned();
    let base = cleaned.split('.').next().unwrap_or_default().to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str())
        || (1..=9).any(|n| base == format!("COM{n}") || base == format!("LPT{n}"));
    ensure!(!cleaned.is_empty() && !reserved, "Invalid filename");
    Ok(cleaned)
}
pub fn proposal(item: &Media, matched: &Match, episode_title: Option<&str>) -> Result<String> {
    let stem = match item.kind {
        Kind::Movie => format!(
            "{}{}",
            matched.title,
            if matched.year.is_empty() {
                String::new()
            } else {
                format!(" ({})", matched.year)
            }
        ),
        Kind::Tv => format!(
            "{} - S{:02}E{:02} - {}",
            matched.title,
            item.season.context("Set this file's season number")?,
            item.episode.context("Set this file's episode number")?,
            episode_title.context("No episode title found")?
        ),
    };
    Ok(format!("{}{}", safe_name(&stem)?, item.extension()))
}
pub fn show_key(item: &Media) -> Option<String> {
    if item.kind != Kind::Tv {
        return None;
    }
    let stem = item.path.file_stem()?.to_string_lossy();
    let start = EP
        .find(&stem)
        .map(|m| m.start())
        .or_else(|| DATE_EP.find(&stem).map(|m| m.start()))
        .or_else(|| ABSOLUTE_EP.find(&stem).map(|m| m.start()))
        .or_else(|| SEASON_ONLY.find(&stem).map(|m| m.start()))?;
    let prefix = &stem[..start];
    let prefix = if let Some(group) = RELEASE_GROUP.find(prefix)
        && prefix[group.end()..].chars().any(char::is_alphabetic)
    {
        &prefix[group.end()..]
    } else {
        prefix
    };
    let key: String = prefix
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    (!key.is_empty()).then_some(key)
}

pub struct Batch {
    pub prepared: Vec<(usize, Media)>,
    pub skipped: Vec<(usize, String)>,
}
pub fn prepare_tv(
    items: &[(usize, Media)],
    matched: &Match,
    guide: &[Episode],
    store: &Store,
) -> Batch {
    let mut index: HashMap<(u32, u32), Vec<&Episode>> = HashMap::new();
    for ep in guide {
        if let (Some(s), Some(n)) = (ep.season, ep.number) {
            index.entry((s, n)).or_default().push(ep);
        }
    }
    let mut result = Batch {
        prepared: vec![],
        skipped: vec![],
    };
    let mut targets = HashSet::new();
    for (row, item) in items {
        let prepare = || -> Result<Media> {
            ensure!(item.kind == Kind::Tv, "Not a TV episode");
            if let Some(warning) = &item.parsing_warning {
                bail!("{warning}");
            }
            let stem = item.path.file_stem().unwrap_or_default().to_string_lossy();
            let marker = EP.find(&stem);
            let tail = marker.map(|m| &stem[m.end()..]).unwrap_or_default();
            ensure!(
                EP.find_iter(&stem).count() <= 1 && !MULTI.is_match(tail),
                "Multiple episodes in one file; match this file manually"
            );
            let key = (
                item.season.context("Missing season number")?,
                item.episode.context("Missing episode number")?,
            );
            let found = index
                .get(&key)
                .filter(|v| v.len() == 1)
                .and_then(|v| v.first())
                .context(format!(
                    "S{:02}E{:02} is missing or ambiguous in the episode guide",
                    key.0, key.1
                ))?;
            ensure!(!found.name.is_empty(), "Episode has no title");
            let mut candidate = item.clone();
            candidate.proposed = proposal(item, matched, Some(&found.name))?;
            candidate.source = found.url.clone().unwrap_or_else(|| matched.source.clone());
            store.validate(std::slice::from_ref(&candidate))?;
            Ok(candidate)
        };
        match prepare() {
            Ok(candidate) => {
                let key = candidate
                    .path
                    .with_file_name(&candidate.proposed)
                    .to_string_lossy()
                    .to_lowercase();
                if targets.insert(key) {
                    result.prepared.push((*row, candidate));
                } else {
                    result
                        .skipped
                        .push((*row, "Duplicate proposed filename".to_owned()));
                }
            }
            Err(e) => result.skipped.push((*row, format!("{e:#}"))),
        }
    }
    result
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Operation {
    pub old: PathBuf,
    pub new: PathBuf,
    pub identity: Identity,
}
#[derive(Serialize, Deserialize)]
struct Journal {
    schema: u32,
    created_ns: u64,
    undone: bool,
    operations: Vec<Operation>,
}
#[derive(Clone)]
pub struct Store {
    pub folder: PathBuf,
}

pub fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path.parent().context("Missing settings directory")?;
    fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut temporary, value)?;
    temporary.write_all(b"\n")?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|e| e.error)?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}
pub fn occupied(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
pub fn move_no_replace(source: &Path, target: &Path) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        match renameat_with(CWD, source, CWD, target, RenameFlags::NOREPLACE) {
            Ok(()) => return Ok(()),
            Err(e) if [rustix::io::Errno::NOSYS, rustix::io::Errno::INVAL, rustix::io::Errno::OPNOTSUPP].contains(&e) => (),
            Err(e) => return Err(io::Error::from(e)).with_context(|| format!("Cannot rename {} to {}. Check rename/delete permissions on the containing folder", source.display(), target.display())),
        }
    }
    #[cfg(windows)]
    {
        fs::rename(source, target)?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        fs::hard_link(source, target).context("The mount does not permit a safe no-overwrite move. Try the share's directly mounted folder and check rename/delete permissions")?;
        fs::remove_file(source)?;
        Ok(())
    }
}

impl Store {
    pub fn validate(&self, items: &[Media]) -> Result<Vec<Operation>> {
        let mut targets = HashSet::new();
        let mut operations = vec![];
        for item in items {
            ensure!(
                !item.proposed.is_empty(),
                "No proposed name for {}",
                item.name()
            );
            ensure!(
                Path::new(&item.proposed)
                    .file_name()
                    .and_then(|n| n.to_str())
                    == Some(item.proposed.as_str())
                    && safe_name(&item.proposed)? == item.proposed,
                "Use a valid filename without folders"
            );
            ensure!(
                Path::new(&item.proposed).extension() == item.path.extension(),
                "Keep the original file extension"
            );
            ensure!(
                item.proposed.len() <= 240,
                "Filename is too long; shorten it"
            );
            ensure!(
                identity(&item.path)? == item.identity,
                "File changed since scanning: {}. Scan again",
                item.name()
            );
            let new = item.path.with_file_name(&item.proposed);
            if new == item.path {
                continue;
            }
            ensure!(
                targets.insert(new.to_string_lossy().to_lowercase()) && !occupied(&new)?,
                "Destination already exists or is duplicated: {}",
                new.display()
            );
            operations.push(Operation {
                old: item.path.clone(),
                new,
                identity: item.identity.clone(),
            });
        }
        Ok(operations)
    }
    pub fn apply(&self, items: &[Media]) -> Result<usize> {
        self.apply_using(items, move_no_replace)
    }
    fn apply_using(
        &self,
        items: &[Media],
        mover: impl Fn(&Path, &Path) -> Result<()>,
    ) -> Result<usize> {
        let operations = self.validate(items)?;
        if operations.is_empty() {
            return Ok(0);
        }
        let journal = Journal {
            schema: 1,
            created_ns: SystemTime::now()
                .duration_since(UNIX_EPOCH)?
                .as_nanos()
                .try_into()?,
            undone: false,
            operations,
        };
        let path = self.folder.join(format!("{}.json", uuid::Uuid::new_v4()));
        atomic_json(&path, &journal)?;
        for (completed, op) in journal.operations.iter().enumerate() {
            let perform = || -> Result<()> {
                ensure!(
                    identity(&op.old)? == op.identity,
                    "File changed before renaming: {}",
                    op.old.display()
                );
                mover(&op.old, &op.new)
            };
            perform().with_context(|| format!(
                "Rename stopped after {completed} of {} files completed.\nFailed: {} -> {}\nUse Undo last batch to restore completed renames before retrying.\nRecovery record: {}",
                journal.operations.len(), op.old.display(), op.new.display(), path.display()
            ))?;
        }
        Ok(journal.operations.len())
    }
    pub fn undo(&self) -> Result<usize> {
        if !self.folder.exists() {
            return Ok(0);
        }
        let mut journals = vec![];
        for entry in fs::read_dir(&self.folder)? {
            let path = entry?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let journal: Journal = serde_json::from_reader(fs::File::open(&path)?)
                .context("An undo record is unreadable; keep it for recovery")?;
            ensure!(journal.schema == 1, "Unsupported undo record version");
            if !journal.undone {
                journals.push((path, journal));
            }
        }
        journals.sort_by_key(|(_, j)| std::cmp::Reverse(j.created_ns));
        let Some((path, mut journal)) = journals.into_iter().next() else {
            return Ok(0);
        };
        let mut restored = 0;
        for op in journal.operations.iter().rev() {
            let old_matches = identity(&op.old).is_ok_and(|i| i == op.identity);
            if !occupied(&op.new)? {
                ensure!(
                    old_matches,
                    "Cannot restore {}: file is missing or changed",
                    op.old.display()
                );
                continue;
            }
            if !identity(&op.new).is_ok_and(|i| i == op.identity) {
                // An unrelated destination created after preflight was never
                // ours to undo. Leave it alone if the source is still intact.
                if old_matches {
                    continue;
                }
                bail!("Cannot undo {}: renamed file changed", op.new.display());
            }
            if occupied(&op.old)? {
                ensure!(
                    old_matches,
                    "Cannot restore {}: original name is occupied",
                    op.old.display()
                );
                fs::remove_file(&op.new)?; // Recover interrupted link/unlink.
            } else {
                move_no_replace(&op.new, &op.old)?;
            }
            restored += 1;
        }
        journal.undone = true;
        atomic_json(&path, &journal)?;
        Ok(restored)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Store) {
        let t = tempfile::tempdir().unwrap();
        let store = Store {
            folder: t.path().join("history"),
        };
        (t, store)
    }
    fn item(root: &Path, name: &str, proposed: &str) -> Media {
        let path = root.join(name);
        fs::write(&path, b"media bytes").unwrap();
        let mut m = parse(path).unwrap();
        m.proposed = proposed.to_owned();
        m
    }
    #[test]
    fn parses_media_and_groups() {
        let (t, _) = fixture();
        let a = item(t.path(), "Example.Show.S01E02.1080p.mkv", "");
        let b = item(t.path(), "example_show - 2x01.mp4", "");
        assert_eq!((a.kind, a.season, a.episode), (Kind::Tv, Some(1), Some(2)));
        assert_eq!(show_key(&a), show_key(&b));
        let movie = item(t.path(), "Arrival.2016.1080p.mkv", "");
        assert_eq!(
            (movie.query.as_str(), movie.year.as_str()),
            ("Arrival", "2016")
        );
        fs::write(t.path().join("Artist - Song.flac"), b"audio").unwrap();
        assert!(
            scan(t.path(), false)
                .unwrap()
                .items
                .iter()
                .all(|m| m.extension() != ".flac")
        );
    }
    #[test]
    fn parses_release_variants_without_losing_numeric_titles() {
        let (t, _) = fixture();
        for (name, query, year) in [
            (
                "Blade.Runner.2049.2017.2160p.mkv",
                "Blade Runner 2049",
                "2017",
            ),
            ("1917.2019.BluRay.mkv", "1917", "2019"),
            (
                "2001.A.Space.Odyssey.1968.mkv",
                "2001 A Space Odyssey",
                "1968",
            ),
            ("[Group] Arrival_2016_WEB-DL_H.265.mkv", "Arrival", "2016"),
            ("Arrival_WEB-DL_H.265.mkv", "Arrival", ""),
        ] {
            let m = item(t.path(), name, "");
            assert_eq!((m.query.as_str(), m.year.as_str()), (query, year), "{name}");
            assert_eq!(m.kind, Kind::Movie);
        }
        let standard = item(t.path(), "Example.Show.S01E02.mkv", "");
        for name in [
            "[Group] Example.Show.S01.E02.mkv",
            "Example_Show_1x02.mkv",
            "Example Show Season 1 Episode 2.mkv",
        ] {
            let m = item(t.path(), name, "");
            assert_eq!((m.season, m.episode), (Some(1), Some(2)), "{name}");
            assert!(m.parsing_warning.is_none(), "{name}");
            assert_eq!(show_key(&m), show_key(&standard), "{name}");
        }
        assert_eq!(item(t.path(), "Show.S00E01.mkv", "").season, Some(0));
        assert_ne!(
            show_key(&item(t.path(), "Show.2005.S01E01.mkv", "")),
            show_key(&item(t.path(), "Show.2024.S01E01.mkv", ""))
        );
    }
    #[test]
    fn ambiguous_numbering_is_flagged_and_skipped_in_batches() {
        let (t, store) = fixture();
        let matched = Match {
            id: Some(1),
            title: "Show".into(),
            year: String::new(),
            label: "Show".into(),
            description: String::new(),
            source: String::new(),
        };
        for name in [
            "Show.S01E01.02.mkv",
            "Show.S01E01S01E02.mkv",
            "Show.S01E1234.mkv",
            "Show.S01E01E02.mkv",
            "Show.S01E01E02E03.mkv",
            "Show.S01E01-03.mkv",
            "Show.1x01x02.mkv",
            "Show.2024.05.03.mkv",
            "[Group] Show - 012.mkv",
            "Show.Season.1.mkv",
        ] {
            let m = item(t.path(), name, "");
            assert_eq!(m.kind, Kind::Tv, "{name}");
            assert!(m.parsing_warning.is_some(), "{name}");
            let batch = prepare_tv(&[(0, m)], &matched, &[], &store);
            assert!(batch.prepared.is_empty(), "{name}");
            assert_eq!(batch.skipped.len(), 1, "{name}");
        }
    }
    #[test]
    fn rename_restart_and_undo() {
        let (t, store) = fixture();
        let m = item(t.path(), "before.mkv", "After.mkv");
        assert_eq!(store.apply(std::slice::from_ref(&m)).unwrap(), 1);
        assert!(!m.path.exists());
        assert_eq!(
            Store {
                folder: store.folder.clone()
            }
            .undo()
            .unwrap(),
            1
        );
        assert_eq!(fs::read(m.path).unwrap(), b"media bytes");
        assert_eq!(store.undo().unwrap(), 0);
    }
    #[test]
    fn preflight_rejects_collisions_and_changed_files() {
        let (t, store) = fixture();
        let a = item(t.path(), "a.mkv", "Target.mkv");
        let b = item(t.path(), "b.mkv", "Target.mkv");
        assert!(store.apply(&[a.clone(), b]).is_err());
        assert!(a.path.exists());
        fs::write(t.path().join("Target.mkv"), b"other").unwrap();
        assert!(store.apply(std::slice::from_ref(&a)).is_err());
        fs::remove_file(t.path().join("Target.mkv")).unwrap();
        fs::write(&a.path, b"changed").unwrap();
        assert!(store.apply(&[a]).is_err());
    }
    #[test]
    fn destination_race_is_never_overwritten() {
        let (t, store) = fixture();
        let a = item(t.path(), "a.mkv", "Target.mkv");
        let result = store.apply_using(std::slice::from_ref(&a), |src, dst| {
            fs::write(dst, b"other client")?;
            move_no_replace(src, dst)
        });
        assert!(result.is_err());
        assert_eq!(
            fs::read(t.path().join("Target.mkv")).unwrap(),
            b"other client"
        );
        assert!(a.path.exists());
        assert_eq!(store.undo().unwrap(), 0);
    }
    #[test]
    fn partial_batch_is_recoverable() {
        let (t, store) = fixture();
        let a = item(t.path(), "a.mkv", "A.mkv");
        let b = item(t.path(), "b.mkv", "B.mkv");
        let error = store
            .apply_using(&[a.clone(), b.clone()], |src, dst| {
                if src == b.path {
                    bail!("simulated error");
                }
                move_no_replace(src, dst)
            })
            .unwrap_err();
        let details = format!("{error:#}");
        assert!(details.contains("1 of 2 files completed"));
        assert!(details.contains(&b.path.display().to_string()));
        assert!(details.contains("Recovery record:"));
        assert!(details.contains("simulated error"));
        assert_eq!(store.undo().unwrap(), 1);
        assert!(a.path.exists() && b.path.exists());
    }
    #[test]
    fn undo_refuses_occupied_or_edited_files() {
        let (t, store) = fixture();
        let a = item(t.path(), "a.mkv", "A.mkv");
        store.apply(std::slice::from_ref(&a)).unwrap();
        fs::write(&a.path, b"new file").unwrap();
        assert!(store.undo().is_err());
        fs::remove_file(&a.path).unwrap();
        fs::write(t.path().join("A.mkv"), b"edited file").unwrap();
        assert!(store.undo().is_err());
    }
    #[test]
    fn interrupted_link_is_recoverable() {
        let (t, store) = fixture();
        let a = item(t.path(), "a.mkv", "A.mkv");
        let journal = Journal {
            schema: 1,
            created_ns: 1,
            undone: false,
            operations: store.validate(std::slice::from_ref(&a)).unwrap(),
        };
        atomic_json(&store.folder.join("interrupted.json"), &journal).unwrap();
        fs::hard_link(&a.path, t.path().join("A.mkv")).unwrap();
        assert_eq!(store.undo().unwrap(), 1);
        assert!(a.path.exists());
        assert!(!t.path().join("A.mkv").exists());
    }
    #[test]
    fn rejects_paths_and_extensions() {
        let (t, store) = fixture();
        let mut a = item(t.path(), "a.mkv", "../escape.mkv");
        assert!(store.validate(&[a.clone()]).is_err());
        a.proposed = "a.mp4".to_owned();
        assert!(store.validate(&[a]).is_err());
        assert!(safe_name("CON").is_err());
    }
    #[test]
    fn batch_preserves_numbers_and_skips_missing_and_multi() {
        let (t, store) = fixture();
        let items: Vec<_> = [
            "Show.S01E02.mkv",
            "Show.S02E01.mkv",
            "Show.S01E99.mkv",
            "Show.S01E01E02.mkv",
        ]
        .iter()
        .enumerate()
        .map(|(i, n)| (i, item(t.path(), n, "")))
        .collect();
        let matched = Match {
            id: Some(1),
            title: "Show".into(),
            year: "".into(),
            label: "Show".into(),
            description: "".into(),
            source: "https://www.tvmaze.com/shows/1".into(),
        };
        let guide = vec![
            Episode {
                season: Some(1),
                number: Some(2),
                name: "Second".into(),
                url: None,
            },
            Episode {
                season: Some(2),
                number: Some(1),
                name: "Return".into(),
                url: None,
            },
        ];
        let batch = prepare_tv(&items, &matched, &guide, &store);
        assert_eq!(batch.prepared.len(), 2);
        assert_eq!(batch.skipped.len(), 2);
        assert_eq!(batch.prepared[1].1.proposed, "Show - S02E01 - Return.mkv");
        assert!(items.iter().all(|(_, i)| i.path.exists()));
    }
    #[cfg(unix)]
    #[test]
    fn scanner_ignores_symlinks_and_optional_subfolders() {
        let (t, _) = fixture();
        let a = item(t.path(), "a.mkv", "");
        std::os::unix::fs::symlink(&a.path, t.path().join("link.mkv")).unwrap();
        fs::create_dir(t.path().join("sub")).unwrap();
        item(&t.path().join("sub"), "nested.mp4", "");
        assert_eq!(scan(t.path(), false).unwrap().items.len(), 1);
        assert_eq!(scan(t.path(), true).unwrap().items.len(), 2);
    }
}
