//! `docs-status` (SPEC-20261128-docs-capture REQ-7): the inbox items no guide page has folded and
//! the SPECs with user text that are nowhere. Reads only.

use moai_cli::docs_capture::{self, Guide, Skipped, Spec, UserDocs};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// List inbox items and SPEC docs not yet in the guide
///
/// `unfolded` is each `docs/guide/_inbox/*.md` item whose SPEC no guide page names in its
/// `sources:` front matter; `missing` is each SPEC with user text in `## Docs` that is neither in
/// the inbox nor named by a page. Links are not followed and are listed in `skipped`. Writes
/// nothing; a project without `docs/guide` lists no inbox item and exits 0.
#[derive(clap::Args)]
pub struct Args {
    /// The project folder.
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "docs.status";

pub fn run(args: Args) -> Result<Value, String> {
    let (root, specs, mut skipped) = docs_capture::specs(&args.project)?;
    let guide = docs_capture::guide(&root)?;
    skipped.extend(guide.skipped.iter().cloned());
    Ok(status(&specs, &guide, &skipped))
}

fn status(specs: &[Spec], guide: &Guide, skipped: &[Skipped]) -> Value {
    let unfolded: Vec<_> = guide
        .inbox
        .iter()
        .filter(|i| !guide.folded.contains(&i.spec))
        .collect();
    let inboxed: BTreeSet<&str> = guide.inbox.iter().map(|i| i.spec.as_str()).collect();
    let missing: Vec<Value> = specs
        .iter()
        .filter(|s| matches!(s.docs, UserDocs::Text(_)))
        .filter(|s| !inboxed.contains(s.id.as_str()) && !guide.folded.contains(&s.id))
        .map(|s| json!({"spec": s.id, "title": s.title}))
        .collect();
    json!({"unfolded": unfolded, "missing": missing, "skipped": skipped, "writes": false})
}

#[cfg(test)]
mod tests {
    use super::*;
    use moai_cli::docs_capture::InboxItem;

    fn spec(id: &str, docs: UserDocs) -> Spec {
        Spec {
            id: id.into(),
            title: id.into(),
            status: None,
            created: None,
            docs,
        }
    }

    #[test]
    fn a_folded_spec_leaves_both_lists() {
        let specs = [
            spec("a", UserDocs::Text("t".into())),
            spec("b", UserDocs::Text("t".into())),
            spec("c", UserDocs::NoChange("r".into())),
            spec("d", UserDocs::Missing),
        ];
        let mut guide = Guide::default();
        guide.inbox.push(InboxItem {
            spec: "a".into(),
            title: "a".into(),
            path: "p".into(),
        });
        let before = status(&specs, &guide, &[]);
        assert_eq!(before["unfolded"][0]["spec"], "a");
        assert_eq!(before["missing"], json!([{"spec": "b", "title": "b"}]));
        guide.folded.extend(["a".to_string(), "b".to_string()]);
        let after = status(&specs, &guide, &[]);
        assert_eq!(after["unfolded"], json!([]));
        assert_eq!(after["missing"], json!([]));
    }
}
