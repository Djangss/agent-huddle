//! Slash commands a reply can start with: skills, custom commands, safe built-ins.
use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    /// Typed and sent like any reply.
    Send,
    /// Needs one of `choices` after it; bare, it opens a menu.
    Args,
    /// Opens a menu Huddle cannot drive: typed into the session's terminal, not sent.
    Terminal,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Command {
    /// Full name with the slash: `/compact`, `/plugin:skill`.
    pub name: String,
    pub description: String,
    pub route: Route,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

use Route::*;
// Built-ins, hand-checked (#184, #185), so a new Claude Code command is not listed until someone tries it. Args and Terminal ones
// open a menu when sent bare (code.claude.com/docs/en/commands, Claude Code 2.1.352); `/model` and `/effort` with a name go
// through switch.rs, which answers the "Switch model?" dialog (checked on 2.1.347).
const BUILTINS: &[(&str, &str, Route)] = &[
    ("compact", "Summarize the conversation to free context", Send),
    ("clear", "Start a new conversation", Send),
    ("cost", "Show token usage and cost", Terminal),
    ("context", "Show what fills the context window", Send),
    ("init", "Write a CLAUDE.md for this project", Send),
    ("review", "Review a pull request", Send),
    ("model", "Switch this session's model", Args),
    ("effort", "Set this session's effort level", Args),
    ("mcp", "Manage MCP servers", Terminal),
    ("config", "Open the settings", Terminal),
    ("resume", "Resume another conversation", Terminal),
    ("permissions", "Manage tool permission rules", Terminal),
    ("agents", "Manage subagents", Terminal),
    ("theme", "Change the color theme", Terminal),
    ("login", "Sign in to your Anthropic account", Terminal),
    ("hooks", "View hook configurations", Terminal),
    ("memory", "Edit CLAUDE.md files and auto memory", Terminal),
    ("status", "Version, model, account and connectivity", Terminal),
    ("plugin", "Manage plugins", Terminal),
    ("ide", "Manage IDE integrations", Terminal),
    ("output-style", "Pick an output style", Terminal),
    ("rewind", "Rewind the conversation or code", Terminal),
    ("tasks", "View and manage background work", Terminal),
    ("export", "Export the conversation", Terminal),
    ("advisor", "Pick the advisor model", Terminal),
    ("help", "Show help and available commands", Terminal),
];

/// Bare, these open a menu in the pane; `say` refuses them so no session is left stuck on one. Aliases included.
pub const MENUS: &[&str] = &[
    "model", "effort", "mcp", "cost", "config", "settings", "resume", "permissions", "allowed-tools", "agents", "theme", "login", "hooks", "memory", "status", "plugin",
    "ide", "output-style", "rewind", "tasks", "export", "advisor", "help", "autocompact", "feedback", "bug", "share", "privacy-settings", "changelog",
    "release-notes", "sandbox", "statusline", "terminal-setup", "install-github-app", "usage",
];

/// Why `text` must not be sent as a reply: a bare menu command.
pub fn opens_menu(text: &str) -> Option<String> {
    let name = text.trim().strip_prefix('/')?;
    MENUS.contains(&name).then(|| format!("/{name} opens a menu: use it in the session's terminal"))
}

/// `/model <name>` or `/effort <level>`: (model, effort) for switch.rs, which checks the name.
pub fn switch_args(text: &str) -> Option<(Option<&str>, Option<&str>)> {
    let (cmd, arg) = text.trim().split_once(' ')?;
    let arg = arg.trim();
    match cmd {
        "/model" => Some((Some(arg), None)),
        "/effort" => Some((None, Some(arg))),
        _ => None,
    }
}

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
        out.push(Command { name: format!("/{prefix}{n}"), description, route: Send, choices: vec![] });
    }
    for f in rd(cmds).into_iter().filter(|f| f.extension().is_some_and(|e| e == "md")) {
        let Some(n) = f.file_stem().and_then(|s| s.to_str()) else { continue };
        let description = fs::read_to_string(&f).map(|t| frontmatter(&t).1).unwrap_or_default();
        out.push(Command { name: format!("/{prefix}{n}"), description, route: Send, choices: vec![] });
    }
}

/// Only offer actions handled by Huddle or Codex itself. Claude plugins belong to Claude sessions.
pub fn codex_list(models: Vec<crate::switch::CodexModel>, current: Option<&str>) -> Vec<Command> {
    let efforts = models.iter().find(|m| Some(m.slug.as_str()) == current).map(|m| m.efforts.clone()).unwrap_or_default();
    let slugs: Vec<_> = models.into_iter().map(|m| m.slug).collect();
    let mut out = vec![Command { name: "/compact".into(), description: "Summarize the conversation to free context".into(), route: Send, choices: vec![] }];
    if !efforts.is_empty() {
        out.push(Command { name: "/effort".into(), description: "Set this session's reasoning effort".into(), route: Args, choices: efforts });
    }
    if !slugs.is_empty() {
        out.push(Command { name: "/model".into(), description: "Switch this session's Codex model".into(), route: Args, choices: slugs });
    }
    out
}

/// Every command a session in `cwd` can run, sorted, one entry per name. `home` is the user's home (its `.claude` holds the user-level ones).
pub fn list(home: &Path, cwd: &Path) -> Vec<Command> {
    let choices = |n: &str| match n {
        "model" => crate::switch::MODELS.map(String::from).to_vec(),
        "effort" => crate::switch::EFFORTS.map(String::from).to_vec(),
        _ => vec![],
    };
    let mut v: Vec<Command> = BUILTINS.iter().map(|&(n, d, route)| Command { name: format!("/{n}"), description: d.into(), route, choices: choices(n) }).collect();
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
    fn codex_choices_use_the_picker() {
        let v = codex_list(vec![crate::switch::CodexModel { slug: "test-model".into(), name: "Test".into(), efforts: vec!["high".into()] }], Some("test-model"));
        assert_eq!(v.iter().find(|c| c.name == "/effort").unwrap().choices, ["high"]);
        assert_eq!(v.iter().find(|c| c.name == "/model").unwrap().choices, ["test-model"]);
        assert!(!v.iter().any(|c| c.name == "/cost" || c.choices.contains(&"max".into())));
        assert!(codex_list(vec![], None).iter().all(|c| c.route != Args));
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
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn menu_commands_are_never_sent_bare() {
        for &(n, _, route) in BUILTINS {
            assert_eq!(route == Send, !MENUS.contains(&n), "/{n} is {route:?}");
        }
        let list = list(Path::new("/nonexistent"), Path::new("/nonexistent"));
        assert!(list.iter().filter(|c| c.route == Args).all(|c| !c.choices.is_empty()));
        assert!(opens_menu("/mcp").is_some() && opens_menu(" /model ").is_some() && opens_menu("/settings").is_some());
        assert!(opens_menu("/compact").is_none() && opens_menu("/model opus").is_none() && opens_menu("hi /mcp").is_none());
        assert_eq!(switch_args("/model opus"), Some((Some("opus"), None)));
        assert_eq!(switch_args("/effort  high "), Some((None, Some("high"))));
        assert_eq!(switch_args("/models x"), None);
    }
}
