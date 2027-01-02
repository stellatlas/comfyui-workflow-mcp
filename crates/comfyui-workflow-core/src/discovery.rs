//! Discovery answers stay small and point to the next step with a hint:
//! a model needs one narrow fact at a time, not a manual up front.

use serde_json::{Map, Value as Json, json};

use comfyui_workflow_config::{
    self as config, Descriptions, Host, Messages, Param, ParamType, Workflow, Workflows, fill,
};

pub fn list_hosts() -> Result<Json, String> {
    let loaded = config::load()?;
    Ok(hosts(&loaded.workflows, &loaded.settings.descriptions))
}

pub fn list_workflows(host_name: &str) -> Result<Json, String> {
    let loaded = config::load()?;
    let workflows = &loaded.workflows;
    find_host(workflows, host_name, &loaded.settings.messages)?;
    Ok(host_workflows(
        workflows,
        host_name,
        &loaded.settings.descriptions,
    ))
}

pub fn get_workflow_params(host_name: &str, workflow_name: &str) -> Result<Json, String> {
    let loaded = config::load()?;
    let workflows = &loaded.workflows;
    let messages = &loaded.settings.messages;
    find_host(workflows, host_name, messages)?;
    let workflow = find_workflow(workflows, host_name, workflow_name, messages)?;
    Ok(workflow_params(workflow))
}

pub(crate) fn find_host<'a>(
    workflows: &'a Workflows,
    name: &str,
    messages: &Messages,
) -> Result<&'a Host, String> {
    workflows
        .host(name)
        .ok_or_else(|| unknown_host(workflows, name, messages))
}

pub(crate) fn find_workflow<'a>(
    workflows: &'a Workflows,
    host: &str,
    name: &str,
    messages: &Messages,
) -> Result<&'a Workflow, String> {
    workflows
        .get(host, name)
        .ok_or_else(|| unknown_workflow(workflows, host, name, messages))
}

// An unknown name lists every available name:
// the number of hosts and workflows is single digit,
// so listing them beats fuzzy matching, which would quietly run a different workflow.
pub(crate) fn unknown_host(workflows: &Workflows, name: &str, messages: &Messages) -> String {
    let names: Vec<&str> = workflows
        .hosts()
        .iter()
        .map(|host| host.name.as_str())
        .collect();
    if names.is_empty() {
        return fill(
            &messages.tools.unknown_host_without_hosts,
            &[("name", name)],
        );
    }
    fill(
        &messages.tools.unknown_host,
        &[
            ("name", name),
            ("names", &names.join(&messages.list_separator)),
        ],
    )
}

pub(crate) fn unknown_workflow(
    workflows: &Workflows,
    host: &str,
    name: &str,
    messages: &Messages,
) -> String {
    let names = workflows.workflow_names(host);
    if names.is_empty() {
        return fill(
            &messages.tools.unknown_workflow_without_workflows,
            &[("name", name), ("host", host)],
        );
    }
    fill(
        &messages.tools.unknown_workflow,
        &[
            ("name", name),
            ("host", host),
            ("names", &names.join(&messages.list_separator)),
        ],
    )
}

// Only the name and the human description:
// a host may carry a token or an internal address,
// and the model has no use for either.
fn hosts(workflows: &Workflows, descriptions: &Descriptions) -> Json {
    let items: Vec<Json> = workflows
        .hosts()
        .iter()
        .map(|host| {
            json!({
                "name": host.name,
                "description": host.description,
            })
        })
        .collect();

    json!({
        "hosts": items,
        "hint": descriptions.hint_hosts,
    })
}

fn host_workflows(workflows: &Workflows, host: &str, descriptions: &Descriptions) -> Json {
    let items: Vec<Json> = workflows
        .workflows_for_host(host)
        .map(|workflow| {
            json!({
                "name": workflow.name,
                "description": workflow.description,
            })
        })
        .collect();

    json!({
        "host": host,
        "workflows": items,
        "hint": descriptions.hint_workflows,
    })
}

// The top level is the parameter map itself:
// callers already know the host and workflow, and wrapper fields would only add noise.
fn workflow_params(workflow: &Workflow) -> Json {
    let params: Map<String, Json> = workflow
        .manifest
        .params
        .iter()
        .map(|(name, param)| (name.clone(), param_json(param)))
        .collect();

    Json::Object(params)
}

fn param_json(param: &Param) -> Json {
    let mut object = Map::new();
    object.insert("type".to_string(), Json::from(param.ty.as_str()));

    // The wording never mentions random:
    // a model cannot ask for randomness, it can only omit a parameter.
    // The three "what if omitted" variants are mutually exclusive.
    if param.required() {
        object.insert("required".to_string(), Json::Bool(true));
    } else if param.hooks.is_empty()
        && let Some(default) = &param.default
    {
        object.insert("default".to_string(), default.clone());
    } else {
        // The default is the marker that the hook fires on,
        // not a value the model should copy:
        // dropping the input is the template's business, not an argument.
        object.insert("optional".to_string(), Json::Bool(true));
    }

    if let Some((min, max)) = param.range {
        // Integer bounds are rendered as integers, float bounds keep their fraction:
        // the numbers the model copies must be the numbers the workflow declared.
        let bounds = match param.ty {
            ParamType::Float => json!([min, max]),
            _ => json!([min as i64, max as i64]),
        };
        object.insert("range".to_string(), bounds);
    }
    if let Some(values) = &param.values {
        object.insert(
            "enum".to_string(),
            Json::Array(values.iter().map(|v| Json::from(v.as_str())).collect()),
        );
    }
    if let Some(description) = &param.description {
        object.insert("description".to_string(), Json::from(description.as_str()));
    }

    Json::Object(object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use comfyui_workflow_config::Param;

    fn param(ty: ParamType) -> Param {
        Param {
            target: vec!["1".to_string(), "inputs".to_string(), "x".to_string()],
            ty,
            default: None,
            random: false,
            range: None,
            values: None,
            description: None,
            hooks: Vec::new(),
        }
    }

    #[test]
    fn a_random_parameter_is_optional_and_keeps_its_range() {
        let mut p = param(ParamType::Integer);
        p.random = true;
        p.range = Some((0.0, 9007199254740991.0));
        let json = param_json(&p);
        assert_eq!(json["range"], json!([0i64, 9_007_199_254_740_991i64]));
        assert_eq!(json["optional"], json!(true));
        // The word "random" is not for the model:
        // it cannot ask for randomness, it can only omit a parameter.
        assert!(json.get("random").is_none());
    }

    #[test]
    fn float_range_keeps_fraction() {
        let mut p = param(ParamType::Float);
        p.default = Some(json!(8.0));
        p.range = Some((1.0, 30.0));
        let json = param_json(&p);
        // The text we send must match the TOML, whatever the client renders.
        assert_eq!(json["default"], json!(8.0));
        assert_eq!(json["range"], json!([1.0, 30.0]));
    }

    #[test]
    fn no_default_means_required() {
        let json = param_json(&param(ParamType::String));
        assert_eq!(json["required"], json!(true));
        assert!(json.get("optional").is_none());
        assert!(json.get("default").is_none());
    }
}
