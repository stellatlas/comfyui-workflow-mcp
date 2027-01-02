use std::collections::HashMap;
use std::path::PathBuf;

use comfyui_workflow_config::builtin;

use super::upload::{LocatedFile, attach_stored_names, unique_uploads};

#[test]
fn the_same_content_is_uploaded_once() {
    let located = vec![
        LocatedFile {
            pointer: "/6/inputs/image".to_string(),
            path: PathBuf::from("/a.png"),
            name: "abc.png".to_string(),
        },
        LocatedFile {
            pointer: "/9/inputs/image".to_string(),
            path: PathBuf::from("/b.png"),
            name: "abc.png".to_string(),
        },
        LocatedFile {
            pointer: "/7/inputs/image".to_string(),
            path: PathBuf::from("/c.png"),
            name: "def.png".to_string(),
        },
    ];

    assert_eq!(
        unique_uploads(&located),
        vec![
            ("abc.png".to_string(), PathBuf::from("/a.png")),
            ("def.png".to_string(), PathBuf::from("/c.png")),
        ]
    );
}

#[test]
fn one_upload_names_every_parameter_that_shares_it() {
    let messages = builtin();
    let located = vec![
        LocatedFile {
            pointer: "/8/inputs/audio".to_string(),
            path: PathBuf::from("/a.flac"),
            name: "abc.flac".to_string(),
        },
        LocatedFile {
            pointer: "/11/inputs/audio".to_string(),
            path: PathBuf::from("/a.flac"),
            name: "abc.flac".to_string(),
        },
    ];
    let stored = HashMap::from([("abc.flac".to_string(), "abc.flac".to_string())]);

    let named = attach_stored_names(&located, &stored, messages).unwrap();
    assert_eq!(
        named,
        vec![
            ("/8/inputs/audio".to_string(), "abc.flac".to_string()),
            ("/11/inputs/audio".to_string(), "abc.flac".to_string()),
        ]
    );
}
