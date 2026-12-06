//! The skills that the server gives an agent: folders with a `SKILL.md`
//! that tell how to drive paw, as the MCP extension
//! `io.modelcontextprotocol/skills` serves them (`skills/list`,
//! `skills/get`, and each file through `resources/read`).
//!
//! The core's skills are the folders of `runtime/skills`, built into this
//! program like the API reference. An extension that the kernel loaded can
//! ship a `skills` folder of its own; the server reads it from the disk at
//! each request, so the skills follow the extensions that are loaded.
//!
//! A skill of the core is `skill://paw/<name>/SKILL.md`, and a skill of the
//! extension `ext` is `skill://ext/<name>/SKILL.md`. The other files of a
//! skill follow its folder: `skill://paw/<name>/<path in the folder>`.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use include_dir::{Dir, include_dir};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use rmcp::model::{
    Resource, ResourceContents, SKILL_MD, Skill, SkillFrontmatter, SkillResource, SkillResources,
};

static CORE: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../runtime/skills");

/// The owner of the core's skills: the first segment of their URIs.
pub(crate) const CORE_OWNER: &str = "paw";

/// The most files and bytes in one skill. The spec asks hosts to take
/// skills up to these sizes and servers to stay under them.
const FILE_LIMIT: usize = 512;
const BYTE_LIMIT: u64 = 16 * 1024 * 1024;

/// The bytes of a path that a URI keeps as they are: RFC 3986's
/// unreserved characters, and `/` between folders.
const PATH: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~').remove(b'/');

/// A `skills` folder of an extension, and the extension's name, which
/// starts the URIs of its skills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folder {
    pub owner: String,
    pub dir: PathBuf,
}

/// One file of a skill: its path in the skill's folder, with `/` between
/// folders, and its bytes.
struct SkillFile {
    path: String,
    bytes: Cow<'static, [u8]>,
}

/// A skill as the server serves it: its entry, and the bytes of each file
/// by URI, so that a read gives the bytes that the digests describe.
struct Served {
    skill: Skill,
    files: Vec<(String, Cow<'static, [u8]>)>,
}

/// Every skill that the server serves now.
pub(crate) struct Catalog {
    skills: Vec<Served>,
}

impl Catalog {
    /// The core's skills, then those of `folders` in their order. A skill
    /// that breaks a rule of the spec is left out, and the log says why. A
    /// URI that an earlier skill has is left out too.
    pub(crate) fn build(folders: &[Folder]) -> Self {
        let mut skills: Vec<Served> = Vec::new();
        let mut add = |owner: &str, name: String, files: Result<Vec<SkillFile>, String>| {
            match files.and_then(|files| served(owner, &name, files)) {
                Ok(skill) if skills.iter().any(|s| s.skill.uri == skill.skill.uri) => {
                    tracing::warn!("skill {}: an earlier skill has its URI; it is not served", skill.skill.uri);
                }
                Ok(skill) => skills.push(skill),
                Err(why) => tracing::warn!("skill {name} of {owner} is not served: {why}"),
            }
        };
        for (name, files) in core_skills() {
            add(CORE_OWNER, name, Ok(files));
        }
        for folder in folders {
            if folder.owner == CORE_OWNER {
                tracing::warn!("the skills of the extension {CORE_OWNER} are not served: the core owns skill://{CORE_OWNER}/");
                continue;
            }
            for (name, files) in folder_skills(&folder.dir) {
                add(&folder.owner, name, files);
            }
        }
        Self { skills }
    }

    /// The entries that `skills/list` gives.
    pub(crate) fn skills(&self) -> Vec<Skill> {
        self.skills.iter().map(|s| s.skill.clone()).collect()
    }

    /// The skill whose `SKILL.md` is at `uri`.
    pub(crate) fn get(&self, uri: &str) -> Option<&Skill> {
        self.skills.iter().map(|s| &s.skill).find(|s| s.uri == uri)
    }

    /// The `SKILL.md` of each skill as a resource of `resources/list`, with
    /// the name and description of its frontmatter.
    pub(crate) fn resources(&self) -> Vec<Resource> {
        self.skills
            .iter()
            .map(|s| {
                let front = &s.skill.frontmatter;
                let mut resource = Resource::new(&s.skill.uri, &front.name)
                    .with_title(format!("Skill: {}", front.name))
                    .with_description(&front.description)
                    .with_mime_type("text/markdown");
                resource.size = s.files.iter().find(|(uri, _)| *uri == s.skill.uri).map(|(_, b)| b.len() as u64);
                resource
            })
            .collect()
    }

    /// The contents of the file at `uri`: text when it is UTF-8, else
    /// base64.
    pub(crate) fn read(&self, uri: &str) -> Option<ResourceContents> {
        let bytes = self.skills.iter().flat_map(|s| &s.files).find(|(at, _)| at == uri).map(|(_, b)| b)?;
        let mime = mime_of(uri);
        Some(match std::str::from_utf8(bytes) {
            Ok(text) if !text.contains('\0') => {
                ResourceContents::text(text, uri).with_mime_type(mime.unwrap_or("text/plain"))
            }
            _ => {
                let blob = ResourceContents::blob(base64::engine::general_purpose::STANDARD.encode(bytes), uri);
                match mime {
                    Some(mime) => blob.with_mime_type(mime),
                    None => blob,
                }
            }
        })
    }
}

/// The skill `name` of `owner` from its files, with the URI, the digest
/// and the size of each file.
fn served(owner: &str, name: &str, mut files: Vec<SkillFile>) -> Result<Served, String> {
    if files.len() > FILE_LIMIT {
        return Err(format!("it has {} files, and a skill has at most {FILE_LIMIT}", files.len()));
    }
    let bytes: u64 = files.iter().map(|f| f.bytes.len() as u64).sum();
    if bytes > BYTE_LIMIT {
        return Err(format!("it has {bytes} bytes, and a skill has at most {BYTE_LIMIT}"));
    }
    let skill_md = files.iter().find(|f| f.path == SKILL_MD).ok_or_else(|| format!("its folder has no {SKILL_MD}"))?;
    let frontmatter = frontmatter(&skill_md.bytes)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let base = format!("skill://{}/{}/", encode(owner), encode(name));
    let files: Vec<(String, Cow<'static, [u8]>)> =
        files.into_iter().map(|f| (format!("{base}{}", encode(&f.path)), f.bytes)).collect();
    let resources = files.iter().map(|(uri, bytes)| SkillResource::from_bytes(uri, bytes)).collect();
    let skill = Skill::new(format!("{base}{SKILL_MD}"), frontmatter, SkillResources::Files(resources));
    skill.validate().map_err(|err| err.to_string())?;
    Ok(Served { skill, files })
}

fn encode(path: &str) -> String {
    utf8_percent_encode(path, PATH).to_string()
}

/// The frontmatter of a `SKILL.md`: the YAML between the `---` line that
/// starts the file and the next `---` line, as JSON.
fn frontmatter(bytes: &[u8]) -> Result<SkillFrontmatter, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("its {SKILL_MD} is not UTF-8"))?;
    let mut lines = text.split_inclusive('\n');
    if lines.next().map(str::trim_end) != Some("---") {
        return Err(format!("its {SKILL_MD} does not start with a --- line of frontmatter"));
    }
    let start = text.find('\n').map_or(text.len(), |index| index + 1);
    let mut end = start;
    for line in lines {
        if line.trim_end() == "---" {
            return yaml_serde::from_str(&text[start..end])
                .map_err(|err| format!("the frontmatter of its {SKILL_MD} is wrong: {err}"));
        }
        end += line.len();
    }
    Err(format!("the frontmatter of its {SKILL_MD} has no --- line at its end"))
}

/// The MIME type of a file of a skill, by the extension of its name.
fn mime_of(uri: &str) -> Option<&'static str> {
    let extension = uri.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    Some(match extension.as_str() {
        "md" => "text/markdown",
        "txt" => "text/plain",
        "lua" | "tl" => "text/x-lua",
        "json" => "application/json",
        "toml" => "application/toml",
        "sh" => "text/x-shellscript",
        "py" => "text/x-python",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// The core's skills: each folder of `runtime/skills`.
fn core_skills() -> Vec<(String, Vec<SkillFile>)> {
    fn collect(dir: &'static Dir<'static>, root: &Path, out: &mut Vec<SkillFile>) {
        for file in dir.files() {
            let path = file.path().strip_prefix(root).unwrap_or(file.path());
            out.push(SkillFile { path: slash_path(path), bytes: Cow::Borrowed(file.contents()) });
        }
        for sub in dir.dirs() {
            collect(sub, root, out);
        }
    }
    CORE.dirs()
        .map(|dir| {
            let mut files = Vec::new();
            collect(dir, dir.path(), &mut files);
            (file_name(dir.path()), files)
        })
        .collect()
}

/// The skills of an extension: each folder in `dir` that is not hidden.
/// Hidden files and folders, whose names start with `.`, are not served,
/// and links are not followed.
fn folder_skills(dir: &Path) -> Vec<(String, Result<Vec<SkillFile>, String>)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut skills: Vec<(String, Result<Vec<SkillFile>, String>)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .map(|(name, path)| (name, read_skill(&path)))
        .collect();
    skills.sort_by(|a, b| a.0.cmp(&b.0));
    skills
}

fn read_skill(dir: &Path) -> Result<Vec<SkillFile>, String> {
    let visible = |e: &walkdir::DirEntry| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.');
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(dir).into_iter().filter_entry(visible) {
        let entry = entry.map_err(|err| err.to_string())?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path().strip_prefix(dir).unwrap_or(entry.path());
        let bytes = std::fs::read(entry.path()).map_err(|err| format!("{}: {err}", entry.path().display()))?;
        files.push(SkillFile { path: slash_path(path), bytes: Cow::Owned(bytes) });
    }
    Ok(files)
}

fn slash_path(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = "---\nname: demo\ndescription: A demo.\n---\n\n# Demo\n";

    fn file(path: &str, text: &str) -> SkillFile {
        SkillFile { path: path.to_owned(), bytes: Cow::Owned(text.as_bytes().to_vec()) }
    }

    fn with_files(count: usize) -> Vec<SkillFile> {
        let mut files: Vec<SkillFile> = (1..count).map(|i| file(&format!("f{i}.md"), "x")).collect();
        files.push(file("SKILL.md", DEMO));
        files
    }

    #[test]
    fn a_skill_that_breaks_a_rule_of_the_spec_is_not_served() {
        let cases = [
            ("demo", vec![file("README.md", DEMO)], "its folder has no SKILL.md"),
            ("demo", vec![file("SKILL.md", "# Demo\n")], "does not start with a --- line"),
            ("demo", vec![file("SKILL.md", "---\nname: demo\n")], "has no --- line at its end"),
            ("demo", vec![file("SKILL.md", "---\nname: demo\n---\n")], "description"),
            ("other", vec![file("SKILL.md", DEMO)], "does not end in the frontmatter name demo"),
            ("demo", with_files(FILE_LIMIT + 1), "it has 513 files, and a skill has at most 512"),
        ];
        for (name, files, why) in cases {
            let Err(err) = served("paw", name, files) else { panic!("{why}: served") };
            assert!(err.contains(why), "{why}: {err}");
        }
        assert!(served("paw", "demo", with_files(FILE_LIMIT)).is_ok(), "512 files are a skill");
    }

    #[test]
    fn a_folder_of_skills_serves_each_file_but_not_the_hidden_ones() {
        let dir = paw_test_support::scratch("skills");
        let skill = dir.path().join("demo");
        std::fs::create_dir_all(skill.join("more")).unwrap();
        std::fs::create_dir_all(dir.path().join(".draft")).unwrap();
        std::fs::write(skill.join("SKILL.md"), DEMO).unwrap();
        std::fs::write(skill.join("more/two words.md"), "Two.").unwrap();
        std::fs::write(skill.join(".notes.md"), "hidden").unwrap();
        std::fs::write(dir.path().join(".draft/SKILL.md"), DEMO).unwrap();

        let catalog = Catalog::build(&[Folder { owner: "ext".into(), dir: dir.path().to_owned() }]);
        let skill = catalog.get("skill://ext/demo/SKILL.md").expect("the skill of the folder");
        let SkillResources::Files(files) = &skill.resources else { panic!("a list of files") };
        let uris: Vec<&str> = files.iter().map(|f| f.uri.as_str()).collect();
        assert_eq!(uris, ["skill://ext/demo/SKILL.md", "skill://ext/demo/more/two%20words.md"]);
        let Some(ResourceContents::TextResourceContents { text, mime_type, .. }) =
            catalog.read("skill://ext/demo/more/two%20words.md")
        else {
            panic!("the file reads as text")
        };
        assert_eq!((text.as_str(), mime_type.as_deref()), ("Two.", Some("text/markdown")));
        assert!(catalog.read("skill://ext/demo/.notes.md").is_none());
        assert!(catalog.get("skill://ext/.draft/SKILL.md").is_none());
    }

    #[test]
    fn an_extension_named_paw_cannot_serve_skills_as_the_core() {
        let dir = paw_test_support::scratch("skills");
        std::fs::create_dir_all(dir.path().join("demo")).unwrap();
        std::fs::write(dir.path().join("demo/SKILL.md"), DEMO).unwrap();
        let catalog = Catalog::build(&[Folder { owner: CORE_OWNER.into(), dir: dir.path().to_owned() }]);
        assert!(catalog.get("skill://paw/demo/SKILL.md").is_none());
        assert!(catalog.get("skill://paw/paw-session/SKILL.md").is_some(), "the core's skills stay");
    }
}
