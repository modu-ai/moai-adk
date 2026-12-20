//! The routing plan's per-folder rules at the plan level (the known gap the C-708 audit
//! recorded): a linked second config folder reads the default folder through the link, and the
//! plan must show what that link actually reaches — a flow file held behind a routing conflict
//! stays held on the linked folder's row, never rendered as the fine `linked` mark. The real
//! HOME is never touched; every world is a temporary directory.

#[cfg(unix)]
mod linked_unix {
    use moai_cli::home_routing::{apply, plan_with, Options};
    use std::fs;
    use std::path::{Path, PathBuf};

    const PERM: &str = "test-permission";

    fn package() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
    }

    fn home() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = fs::canonicalize(dir.path()).unwrap();
        (dir, path)
    }

    /// SPEC-20261203 (the C-708 known gap, D-3): apply once, then make the default folder's
    /// routing file a conflict and delete its flow file — the plan holds the flow behind the
    /// conflict. A second config folder linked to the default folder reads the same files
    /// through the link: its routing row names the conflict and its flow row stays `held`,
    /// never converted to the fine `linked` mark. At the plan level, where the C-708 audit
    /// found no test pinning the conversion.
    #[test]
    fn a_held_flow_behind_a_linked_config_folder_stays_held_in_the_plan() {
        let (_t, home) = home();
        let p = moai_cli::home_routing::plan(&home, &package()).unwrap();
        apply(&home, &package(), &p.plan_digest, PERM).unwrap();

        // The default folder's routing becomes a conflict and its flow file goes missing, so
        // the plan holds the flow behind the conflict.
        let rules = home.join(".claude/rules");
        fs::write(rules.join("moai.md"), "theirs — edited after the apply").unwrap();
        fs::remove_file(rules.join("moai-flow.md")).unwrap();

        // A second config folder whose `rules` folder is a link to the default folder's
        // `rules`: the plan reads the same files through that link.
        let elsewhere = tempfile::tempdir().unwrap();
        let second = elsewhere.path().join("config");
        fs::create_dir_all(&second).unwrap();
        std::os::unix::fs::symlink(home.join(".claude/rules"), second.join("rules")).unwrap();

        let opts = Options {
            config_dirs: vec![second.clone()],
            ..Options::default()
        };
        let p = plan_with(&home, &package(), &["claude"], &opts).unwrap();

        // The linked folder's own row: the routing keeps the conflict and the flow keeps the
        // held state — the conversion never renames either into the fine `linked` mark.
        let row = p
            .hosts
            .iter()
            .find(|h| h.config_dir == second.to_string_lossy())
            .unwrap_or_else(|| panic!("no plan row for the linked folder: {p:?}"));
        assert_eq!(row.preflight, "ok", "{row:?}");
        let section = row
            .section
            .as_ref()
            .unwrap_or_else(|| panic!("no routing section on the linked row: {row:?}"));
        assert_eq!(section.action, "conflict", "{section:?}");
        let flow = row
            .flow
            .as_ref()
            .unwrap_or_else(|| panic!("no flow plan on the linked row: {row:?}"));
        assert_eq!(flow.action, "held", "{flow:?}");
        assert_ne!(flow.action, "linked", "{flow:?}");
        // SPEC-20261205-update-conflict-visibility AC-2 (REQ-1): the held flow's detail names
        // the waiting file (its name moai-flow.md) and keeps the waiting wording. Today the
        // detail names only the conflicting routing file.
        assert!(
            flow.detail
                .as_deref()
                .is_some_and(|d| d.contains("moai-flow.md") && d.contains("waits")),
            "the held flow names the waiting file and keeps the waiting wording: {flow:?}"
        );
    }

    /// C-1064 REQ-1 (SPEC-20261217-install-update-cleanup): the plan carries a managed
    /// language rule beside the routing and flow files, the apply writes it, and the next
    /// plan reads it as unchanged — moai's own through the state record.
    #[test]
    fn the_plan_carries_a_language_rule_that_applies_and_then_stays() {
        let (_t, home) = home();
        let p = moai_cli::home_routing::plan(&home, &package()).unwrap();
        let row = p
            .hosts
            .first()
            .unwrap_or_else(|| panic!("no default row: {p:?}"));
        let language = row
            .language
            .as_ref()
            .unwrap_or_else(|| panic!("no language plan on the default row: {row:?}"));
        assert_eq!(language.action, "create", "{language:?}");
        assert!(p.language_source_sha256.is_some());
        apply(&home, &package(), &p.plan_digest, PERM).unwrap();
        let written = home.join(".claude/rules/moai-language.md");
        assert!(written.is_file(), "the language rule was not written");
        let p = moai_cli::home_routing::plan(&home, &package()).unwrap();
        let language = p.hosts[0]
            .language
            .as_ref()
            .unwrap_or_else(|| panic!("no language plan after the apply"));
        assert_eq!(language.action, "unchanged", "{language:?}");
    }

    /// C-1064 REQ-2: a language rule that holds bytes moai did not write is a conflict and
    /// the apply writes nothing for it — the bytes on disk stay the user's.
    #[test]
    fn an_edited_language_rule_is_a_conflict_the_apply_keeps() {
        let (_t, home) = home();
        let p = moai_cli::home_routing::plan(&home, &package()).unwrap();
        apply(&home, &package(), &p.plan_digest, PERM).unwrap();
        let written = home.join(".claude/rules/moai-language.md");
        fs::write(&written, "theirs — the user's own wording").unwrap();

        let p = moai_cli::home_routing::plan(&home, &package()).unwrap();
        let language = p.hosts[0]
            .language
            .as_ref()
            .unwrap_or_else(|| panic!("no language plan: {p:?}"));
        assert_eq!(language.action, "conflict", "{language:?}");
        // The apply leaves the user's bytes exactly as they are.
        apply(&home, &package(), &p.plan_digest, PERM).unwrap();
        let now = String::from_utf8(fs::read(&written).unwrap()).unwrap();
        assert_eq!(
            now, "theirs — the user's own wording",
            "the apply overwrote a user-edited language rule"
        );
    }
}
