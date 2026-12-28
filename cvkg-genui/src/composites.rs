//! Declarative GenUI vocabulary for the CVKG composition layer.
//!
//! Registers the mockup-shaped composites and their semantic-token props so
//! a GenUI program can express screens declaratively without manual geometry:

use serde_json::{Value as Json, json};

use crate::library::{ComponentSpec, GenUiLibrary, compile_schema};

/// JSON Schema `$defs` for CVKG composition composites.
pub fn cvkg_composite_schema() -> Json {
    let component = |description: &str, props: Json| {
        json!({
            "type": "object",
            "description": description,
            "properties": props,
        })
    };
    let text = json!({"type": "string"});
    let color = json!({"type": "string", "description": "Semantic token name or var(--token)"});
    let num = json!({"type": "number"});
    let items = json!({"type": "array", "items": {"type": "string"}});

    json!({
        "$defs": {
            "AppTopbar": component("Application top bar with crumb, title, actions and configurable height", json!({
                "crumb": text, "title": text, "height": num
            })),
            "StatusChip": component("Semantic status label with paired bg/line/fg tokens", json!({
                "label": text, "variant": text
            })),
            "MetricTile": component("Label + value metric card with accent token", json!({
                "label": text, "value": text, "accent": color
            })),
            "FormRow": component("Label + description + control row", json!({
                "label": text, "description": text
            })),
            "SettingsCard": component("Settings card with title and description", json!({
                "title": text, "description": text
            })),
            "DangerCard": component("Destructive card with inline hunk preview", json!({
                "title": text, "description": text, "hunk": text
            })),
            "EmptyStatePanel": component("Empty-state panel with title and description", json!({
                "title": text, "description": text
            })),
            "PillTabs": component("Segmented pill tabs with active index", json!({
                "tabs": items, "active": num
            })),
            "ToggleRow": component("Label + description + toggle switch", json!({
                "label": text, "description": text, "checked": {"type": "boolean"}
            })),
            "ThemeSwatchGrid": component("Grid of semantic color swatches", json!({
                "swatches": items, "columns": num
            })),
            "SetupNav": component("Vertical setup navigation", json!({
                "items": items, "active": num
            })),
            "KeystoneDock": component("Inset dock with active pip and fixed hit targets", json!({
                "items": items, "active": num
            })),
            "SetupShell": component("AppTopbar + SetupNav + content pane", json!({
                "crumb": text, "title": text, "items": items
            })),
            "CompletionPopup": component("IDE completion popup with ghost text", json!({
                "suggestions": items, "ghost": text
            }))
        }
    })
}

/// GenUI library containing the CVKG composite vocabulary (root `SetupShell`).
pub fn cvkg_composite_library() -> GenUiLibrary {
    let schema = cvkg_composite_schema();
    let defs = schema
        .get("$defs")
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    let mut lib = GenUiLibrary::new().with_root("SetupShell");
    for (name, def) in &defs {
        lib = lib.with_component(ComponentSpec {
            name: name.clone(),
            description: def
                .get("description")
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_string(),
            signature: None,
            params: def.clone(),
        });
    }
    lib
}

/// Parameter map for [`cvkg_composite_library`], ready for `parse`/`Parser`.
pub fn cvkg_composite_params() -> crate::types::ParamMap {
    compile_schema(&cvkg_composite_schema())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_tokens::SemanticTokens;
    use crate::value::Value;

    #[test]
    fn parses_declarative_composite_program() {
        let params = cvkg_composite_params();
        let res = crate::parse(
            r#"root = SetupShell("Setup", "Appearance")
bar = AppTopbar("Setup", "Appearance", 64.0)
chip = StatusChip("Ready", "success")
tile = MetricTile("Tasks", "12", "var(--gold-2)")"#,
            &params,
            Some("SetupShell"),
        );
        assert!(res.meta.errors.is_empty(), "errors: {:?}", res.meta.errors);
        let root = res.root.expect("root element");
        assert_eq!(root.type_name, "SetupShell");
        assert_eq!(root.prop("crumb"), Some(&Value::String("Setup".into())));

        // Semantic token resolution on parsed props.
        let tokens = SemanticTokens::ruck_defaults();
        let mut tile = crate::types::ElementNode {
            type_name: "MetricTile".into(),
            props: vec![("accent".into(), Value::String("var(--gold-2)".into()))],
            statement_id: None,
            component_id: None,
            partial: false,
            has_dynamic_props: false,
        };
        tokens.apply_to_element(&mut tile);
        assert!(matches!(tile.prop("accent"), Some(Value::Array(v)) if v.len() == 4));
    }

    #[test]
    fn library_registers_all_composites() {
        let lib = cvkg_composite_library();
        assert_eq!(lib.components.len(), 14);
        assert_eq!(lib.root.as_deref(), Some("SetupShell"));
    }
}
