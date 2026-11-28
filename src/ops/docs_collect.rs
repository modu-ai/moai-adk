//! `docs-collect` (SPEC-20261128-docs-capture REQ-8): one block of user text per SPEC, for whoever
//! writes the guide. Reads only.

use moai_cli::docs_capture::{self, Guide, Skipped, Spec, UserDocs};
use moai_cli::spec_doc::id_form;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Print each SPEC's user docs for the guide writer
///
/// `blocks` holds, in SPEC id order, every SPEC with user text in `## Docs`: id, title, status,
/// created date, the text as written (without the template guidance) and `where` it stands:
/// `folded` (a guide page names it in `sources:`), `inbox` or `spec`. `none` holds the SPECs that
/// say `none:` with their reasons. Writes nothing.
#[derive(clap::Args)]
pub struct Args {
    /// Only this SPEC.
    #[arg(long)]
    spec: Option<String>,
    /// The project folder.
    #[arg(long, default_value = ".")]
    project: PathBuf,
}

pub const OPERATION: &str = "docs.collect";

pub fn run(args: Args) -> Result<Value, String> {
    if args.spec.as_deref().is_some_and(|id| id_form(id).is_none()) {
        return Err("docs-collect refused: not a SPEC id".into());
    }
    let (root, specs, mut skipped) = match &args.spec {
        Some(id) => {
            let (root, one) = docs_capture::find(&args.project, id)?;
            (root, vec![one], Vec::new())
        }
        None => docs_capture::specs(&args.project)?,
    };
    let guide = docs_capture::guide(&root)?;
    skipped.extend(guide.skipped.iter().cloned());
    Ok(collect(&specs, &guide, &skipped))
}

fn collect(specs: &[Spec], guide: &Guide, skipped: &[Skipped]) -> Value {
    let (mut blocks, mut none) = (Vec::new(), Vec::new());
    for s in specs {
        match &s.docs {
            UserDocs::Missing => {}
            UserDocs::NoChange(reason) => none.push(json!({"spec": s.id, "reason": reason})),
            UserDocs::Text(text) => {
                let at = if guide.folded.contains(&s.id) {
                    "folded"
                } else if guide.inbox.iter().any(|i| i.spec == s.id) {
                    "inbox"
                } else {
                    "spec"
                };
                blocks.push(json!({
                    "spec": s.id,
                    "title": s.title,
                    "status": s.status,
                    "created": s.created,
                    "where": at,
                    "text": text,
                }));
            }
        }
    }
    json!({"blocks": blocks, "none": none, "skipped": skipped, "writes": false})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_goes_out_as_it_is_and_missing_docs_are_left_out() {
        let spec = |id: &str, docs| Spec {
            id: id.into(),
            title: "t".into(),
            status: Some("draft".into()),
            created: Some("2026-11-29".into()),
            docs,
        };
        let specs = [
            spec("a", UserDocs::Text("  two\n\nlines  ".into())),
            spec("b", UserDocs::Missing),
            spec("c", UserDocs::NoChange("tests only".into())),
        ];
        let out = collect(&specs, &Guide::default(), &[]);
        assert_eq!(out["blocks"].as_array().unwrap().len(), 1);
        assert_eq!(out["blocks"][0]["text"], "  two\n\nlines  ");
        assert_eq!(out["blocks"][0]["where"], "spec");
        assert_eq!(out["none"], json!([{"spec": "c", "reason": "tests only"}]));
    }
}
