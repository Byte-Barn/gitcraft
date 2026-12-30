//! The manifests are how templates are found, so they must match the files
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Template paths listed in a manifest, as `group/file` or `file`
fn listed(folder: &Path) -> BTreeSet<String> {
    let manifest: serde_yaml::Value =
        serde_yaml::from_str(&fs::read_to_string(folder.join("manifest.yml")).unwrap()).unwrap();
    let templates = &manifest["templates"];
    let names = |list: &serde_yaml::Value, prefix: &str| -> Vec<String> {
        list.as_sequence()
            .unwrap()
            .iter()
            .map(|n| format!("{}{}", prefix, n.as_str().unwrap()))
            .collect()
    };
    match templates.as_mapping() {
        Some(groups) => groups
            .iter()
            .flat_map(|(group, list)| names(list, &format!("{}/", group.as_str().unwrap())))
            .collect(),
        None => names(templates, "").into_iter().collect(),
    }
}

fn files(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.file_name().unwrap() != "manifest.yml" {
                let relative = path.strip_prefix(root).unwrap();
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

#[test]
fn manifests_match_the_files() {
    let templates = Path::new("templates");
    for folder in [
        "issue-templates",
        "gitlab-issue-templates",
        "pr-templates",
        "ci-templates/python",
    ] {
        let folder = templates.join(folder);
        assert_eq!(listed(&folder), files(&folder), "{}", folder.display());
    }
}

#[test]
fn github_and_gitlab_offer_the_same_templates() {
    let templates = Path::new("templates");
    assert_eq!(
        files(&templates.join("ci-templates/python")),
        files(&templates.join("gitlab-ci-templates/python"))
    );
    let stems = |folder: &str| -> BTreeSet<String> {
        files(&templates.join(folder))
            .iter()
            .map(|f| f.rsplit_once('.').unwrap().0.to_string())
            .collect()
    };
    assert_eq!(stems("issue-templates"), stems("gitlab-issue-templates"));
}

/// GitHub refuses an issue form whose dropdown options are not plain text
#[test]
fn issue_forms_have_text_options() {
    for file in files(Path::new("templates/issue-templates")) {
        let path = Path::new("templates/issue-templates").join(&file);
        let form: serde_yaml::Value =
            serde_yaml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        for field in form["body"].as_sequence().unwrap() {
            if field["type"].as_str() == Some("dropdown") {
                for option in field["attributes"]["options"].as_sequence().unwrap() {
                    assert!(option.is_string(), "{}: {:?}", file, option);
                }
            }
        }
    }
}
