//! Slash commands a reply can start with: skills, custom commands, safe built-ins.
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Command {
    /// Full name with the slash: `/compact`, `/plugin:skill`.
    pub name: String,
    pub description: String,
}

// Built-ins that run without opening a terminal menu; hand-checked, so a new Claude Code command is not listed until someone tries it.
const BUILTINS: [(&str, &str); 6] = [
    ("compact", "Summarize the conversation to free context"),
    ("clear", "Start a new conversation"),
    ("cost", "Show token usage and cost"),
    ("context", "Show what fills the context window"),
    ("init", "Write a CLAUDE.md for this project"),
    ("review", "Review a pull request"),
];

/// (name, description) from the `---` frontmatter of `text`; simple `key: value` lines only.
pub fn frontmatter(text: &str) -> (Option<String>, String) {
    let (mut name, mut desc) = (None, String::new());
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return (name, desc);
    }
    for l in lines.take_while(|l| l.trim() != "---") {
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
        match k.trim() {
            "name" => name = Some(v),
            "description" => desc = v,
            _ => {}
        }
    }
    (name, desc)
}

/// Skills (`<dir>/*/SKILL.md`) and commands (`<cmds>/*.md`), named `<prefix><name>`.
fn scan(skills: &Path, cmds: &Path, prefix: &str, out: &mut Vec<Command>) {
    let rd = |d: &Path| fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    for d in rd(skills) {
        let Ok(t) = fs::read_to_string(d.join("SKILL.md")) else { continue };
        let (n, description) = frontmatter(&t);
        let Some(n) = n.or_else(|| d.file_name()?.to_str().map(String::from)) else { continue };
        out.push(Command { name: format!("/{prefix}{n}"), description });
    }
    for f in rd(cmds).into_iter().filter(|f| f.extension().is_some_and(|e| e == "md")) {
        let Some(n) = f.file_stem().and_then(|s| s.to_str()) else { continue };
        let description = fs::read_to_string(&f).map(|t| frontmatter(&t).1).unwrap_or_default();
        out.push(Command { name: format!("/{prefix}{n}"), description });
    }
}

/// Every command a session in `cwd` can run, sorted, one entry per name. `home` is the user's home (its `.claude` holds the user-level ones).
pub fn list(home: &Path, cwd: &Path) -> Vec<Command> {
    let mut v: Vec<Command> = BUILTINS.iter().map(|(n, d)| Command { name: format!("/{n}"), description: d.to_string() }).collect();
    for base in [home.join(".claude"), cwd.join(".claude")] {
        scan(&base.join("skills"), &base.join("commands"), "", &mut v);
    }
    let installed = fs::read_to_string(home.join(".claude/plugins/installed_plugins.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    for (key, entries) in installed.as_ref().and_then(|j| j["plugins"].as_object()).into_iter().flatten() {
        let plugin = key.split('@').next().unwrap_or(key);
        for p in entries.as_array().into_iter().flatten().filter_map(|e| e["installPath"].as_str()) {
            scan(&Path::new(p).join("skills"), &Path::new(p).join("commands"), &format!("{plugin}:"), &mut v);
        }
    }
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v.dedup_by(|a, b| a.name == b.name);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_name_and_description() {
        let t = "---\nname: \"demo\"\ndescription: Does a thing: well\nother: x\n---\nbody\ndescription: no";
        assert_eq!(frontmatter(t), (Some("demo".into()), "Does a thing: well".into()));
        assert_eq!(frontmatter("no frontmatter"), (None, String::new()));
    }

    #[test]
    fn lists_user_project_and_plugin_commands() {
        let root = std::env::temp_dir().join(format!("huddle-cmds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (home, cwd, plug) = (root.join("home"), root.join("proj"), root.join("plug"));
        let w = |p: &Path, t: &str| (fs::create_dir_all(p.parent().unwrap()).unwrap(), fs::write(p, t).unwrap());
        w(&home.join(".claude/skills/mine/SKILL.md"), "---\nname: mine\ndescription: user skill\n---\n");
        w(&home.join(".claude/commands/hi.md"), "---\ndescription: say hi\n---\n");
        w(&cwd.join(".claude/skills/local/SKILL.md"), "---\ndescription: project skill\n---\n"); // name falls back to the dir
        w(&plug.join("skills/s/SKILL.md"), "---\nname: s\ndescription: from plugin\n---\n");
        w(&home.join(".claude/plugins/installed_plugins.json"), &format!(r#"{{"plugins":{{"pl@mk":[{{"installPath":"{}"}}]}}}}"#, plug.display()));
        let names: Vec<_> = list(&home, &cwd).into_iter().map(|c| c.name).collect();
        for n in ["/mine", "/hi", "/local", "/pl:s", "/compact"] {
            assert!(names.contains(&n.to_string()), "{n} missing in {names:?}");
        }
        assert!(!names.contains(&"/mcp".to_string()));
        fs::remove_dir_all(&root).unwrap();
    }
}
