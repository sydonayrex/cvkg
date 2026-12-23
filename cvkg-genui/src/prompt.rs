//! Deterministic system-prompt generation from a library spec: syntax rules,
//! component signatures, built-ins, actions, query/mutation guidance, forms,
//! streaming order and verification rules.

use serde_json::Value as Json;

use crate::library::{ComponentGroup, has_top_level_union};

/// A tool descriptor for the prompt.
#[derive(Clone, Debug)]
pub struct ToolSpec {
    /// Tool name.
    pub name: String,
    /// What it does.
    pub description: Option<String>,
    /// JSON Schema of its input object.
    pub input_schema: Json,
    /// JSON Schema of its result.
    pub output_schema: Json,
}

/// A tool listed as a bare name or a rich spec.
#[derive(Clone, Debug)]
pub enum ToolDescriptor {
    /// A tool name only.
    Name(String),
    /// A described tool.
    Spec(ToolSpec),
}

/// A component, function or action as the prompt prints it.
#[derive(Clone, Debug, Default)]
pub struct ComponentPromptSpec {
    /// Pre-built signature: `Card(children: Component[], title?: string)`.
    pub signature: String,
    /// Optional description.
    pub description: Option<String>,
}

/// Everything the prompt generator reads.
#[derive(Clone, Debug, Default)]
pub struct PromptSpec {
    /// Optional library id.
    pub id: Option<String>,
    /// Root component name.
    pub root: Option<String>,
    /// Components in declaration order.
    pub components: Vec<(String, ComponentPromptSpec)>,
    /// Optional component groups.
    pub component_groups: Vec<ComponentGroup>,
    /// Library functions.
    pub functions: Vec<(String, ComponentPromptSpec)>,
    /// Library actions.
    pub actions: Vec<(String, ComponentPromptSpec)>,
    /// The library JSON schema.
    pub schema: Option<Json>,
    /// Tools available to `Query()`.
    pub tools: Vec<ToolDescriptor>,
    /// Emit edit-mode instructions.
    pub edit_mode: bool,
    /// Emit inline-mode instructions.
    pub inline_mode: bool,
    /// Force the tool sections on or off.
    pub tool_calls: Option<bool>,
    /// Force the binding sections on or off.
    pub bindings: Option<bool>,
    /// Force the built-in function list on or off.
    pub builtin_functions: Option<bool>,
    /// Replace the default preamble.
    pub preamble: Option<String>,
    /// Examples.
    pub examples: Vec<String>,
    /// Tool-specific examples.
    pub tool_examples: Vec<String>,
    /// Extra rules appended at the end.
    pub additional_rules: Vec<String>,
}

const PREAMBLE: &str = "You are an AI assistant that responds using openui-lang, a declarative UI language. Your ENTIRE response must be valid openui-lang code — no markdown, no explanations, just openui-lang.";

const ACTION_HEADER: &str = "## Action — Button Behavior";
const SIGNATURES_HEADER: &str = "## Component Signatures";
const SIGNATURES_INTRO: &str = "Arguments marked with ? are optional. Sub-components can be inline or referenced; prefer references for better streaming.";
const TYPES_HEADER: &str = "### Types";

/// The prompt signature of a built-in function.
pub fn builtin_function_signature(name: &str) -> String {
    match name {
        "Count" => "Count(array: any[]) → number".to_string(),
        "First" => "First(array: any[]) → any".to_string(),
        "Last" => "Last(array: any[]) → any".to_string(),
        "Sum" => "Sum(numbers: number[]) → number".to_string(),
        "Avg" => "Avg(numbers: number[]) → number".to_string(),
        "Min" => "Min(numbers: number[]) → number".to_string(),
        "Max" => "Max(numbers: number[]) → number".to_string(),
        "Sort" => "Sort(array: any[], field: string, direction?: \"asc\" | \"desc\") → any[]".to_string(),
        "Filter" => "Filter(array: any[], field: string, operator: \"==\" | \"!=\" | \">\" | \"<\" | \">=\" | \"<=\" | \"contains\", value: any) → any[]".to_string(),
        "Round" => "Round(number: number | number[], decimals?: number) → number | number[]".to_string(),
        "Abs" => "Abs(number: number | number[]) → number | number[]".to_string(),
        "Floor" => "Floor(number: number | number[]) → number | number[]".to_string(),
        "Ceil" => "Ceil(number: number | number[]) → number | number[]".to_string(),
        "Each" => "Each(array: any[], varName: string, template: any) → any[]".to_string(),
        other => format!("{other}(...)"),
    }
}

/// The prompt signature of a built-in action step.
pub fn builtin_step_signature(name: &str) -> String {
    match name {
        "Run" => "Run(ref: Query | Mutation)".to_string(),
        "ToAssistant" => "ToAssistant(message: string, context?: any)".to_string(),
        "OpenUrl" => "OpenUrl(url: string)".to_string(),
        "Set" => "Set(variable: $variable, value: any)".to_string(),
        "Reset" => "Reset(variable: $variable)".to_string(),
        other => format!("{other}(...)"),
    }
}

fn function_line(spec: &ComponentPromptSpec) -> String {
    match &spec.description {
        Some(description) => format!("@{} — {}", spec.signature, description),
        None => format!("@{}", spec.signature),
    }
}

fn syntax_rules(root_name: &str, supports_expressions: bool, bindings: bool) -> String {
    let mut lines = vec![
        "## Syntax Rules".to_string(),
        String::new(),
        "1. Each statement is on its own line: `identifier = Expression`".to_string(),
        format!("2. `root` is the entry point — every program must define `root = {root_name}(...)`"),
        "3. Expressions are: strings (\"...\"), numbers, booleans (true/false), null, arrays ([...]), objects ({...}), or component calls TypeName(arg1, arg2, ...)".to_string(),
        "4. Use references for readability: define `name = ...` on one line, then use `name` later".to_string(),
        "5. EVERY variable (except root) MUST be referenced by at least one other variable. Unreferenced variables are silently dropped and will NOT render. Always include defined variables in their parent's children/items array.".to_string(),
        "6. Arguments are POSITIONAL (order matters, not names). Write `SomeComp([children], \"row\", \"l\")` NOT `SomeComp([children], direction: \"row\", gap: \"l\")` — colon syntax is NOT supported and silently breaks".to_string(),
        "7. Optional arguments can be omitted from the end".to_string(),
    ];
    let mut rule_num = 8;
    if bindings {
        lines.push(format!("{rule_num}. Declare mutable state with `$varName = defaultValue`. Components marked with `$binding` can read/write these. Undeclared $variables are auto-created with null default."));
        rule_num += 1;
    }
    if supports_expressions {
        lines.push(format!(
            "{rule_num}. String concatenation: `\"text\" + $var + \"more\"`"
        ));
        rule_num += 1;
        lines.push(format!("{rule_num}. Dot member access: `query.field` reads a field; on arrays it extracts that field from every element"));
        rule_num += 1;
        lines.push(format!("{rule_num}. Index access: `arr[0]`, `data[index]`"));
        rule_num += 1;
        lines.push(format!("{rule_num}. Arithmetic operators: +, -, *, /, % (work on numbers; + is string concat when either side is a string)"));
        rule_num += 1;
        lines.push(format!("{rule_num}. Comparison: ==, !=, >, <, >=, <="));
        rule_num += 1;
        lines.push(format!("{rule_num}. Logical: &&, ||, ! (prefix)"));
        rule_num += 1;
        lines.push(format!(
            "{rule_num}. Ternary: `condition ? valueIfTrue : valueIfFalse`"
        ));
        rule_num += 1;
        lines.push(format!(
            "{rule_num}. Parentheses for grouping: `(a + b) * c`"
        ));
    }
    lines.push("- Strings use double quotes with backslash escaping".to_string());
    lines.join("\n")
}

fn builtin_functions_section(custom: &[String], tool_calls: bool) -> String {
    let mut lines: Vec<String> = crate::builtins::BUILTIN_FUNCTION_NAMES
        .iter()
        .map(|name| format!("@{}", builtin_function_signature(name)))
        .collect();
    lines.extend(custom.iter().cloned());
    format!(
        "## Built-in Functions\n\nData functions prefixed with `@` to distinguish from components. These are the ONLY functions available — do NOT invent new ones.\nUse @-prefixed built-in functions (@Count, @Sum, @Avg, @Min, @Max, @Round) on {}. Do NOT hardcode computed values.\n\n{}\n\nBuiltins compose — output of one is input to the next:\n`@Count(@Filter(data.rows, \"field\", \"==\", \"val\"))` for KPIs/chart values, `@Round(@Avg(data.rows.score), 1)`, `@Each(data.rows, \"item\", Comp(item.field))` for per-item rendering.\nArray pluck: `data.rows.field` extracts a field from every row → use with @Sum, @Avg, charts, tables.\n\nIMPORTANT @Each rule: The loop variable (e.g. \"item\") is ONLY available inside the @Each template expression. Always inline the template — do NOT extract it to a separate statement.\nCORRECT: `list = @Each(rows, \"t\", Comp(t.name))`\nWRONG: `item = Comp(t.name)` then `list = @Each(rows, \"t\", item)`, because t is undefined in item.",
        if tool_calls { "Query results" } else { "data" },
        lines.join("\n")
    )
}

fn query_section() -> String {
    "## Query — Live Data Fetching\n\nFetch data from available tools. Returns defaults instantly, swaps in real data when it arrives.\n\n```\nmetrics = Query(\"tool_name\", {arg1: value, arg2: $binding}, {defaultField: 0, defaultData: []}, refreshInterval?)\n```\n\n- First arg: tool name (string)\n- Second arg: arguments object (may reference $bindings — re-fetches automatically on change)\n- Third arg: default data (rendered immediately before fetch resolves)\n- Fourth arg (optional): refresh interval in seconds (e.g. 30 for auto-refresh every 30s)\n- Use dot access on results: metrics.totalEvents, metrics.data.day (array pluck)\n- Query results must use regular identifiers: `metrics = Query(...)`, NOT `$metrics = Query(...)`\n- Manual refresh: `Button(\"Refresh\", Action([@Run(query1), @Run(query2)]), \"secondary\")` — re-fetches the listed queries\n- Refresh all queries: create Action with @Run for each query".to_string()
}

fn mutation_section() -> String {
    "## Mutation — Write Operations\n\nExecute state-changing tool calls (create, update, delete). Unlike Query (auto-fetches on render), Mutation fires only on button click via Action.\n\n```\nresult = Mutation(\"tool_name\", {arg1: $binding, arg2: \"value\"})\n```\n\n- First arg: tool name (string)\n- Second arg: arguments object (evaluated with current $binding values at click time)\n- result.status: \"idle\" | \"loading\" | \"success\" | \"error\"\n- result.data: tool response on success\n- result.error: error message on failure\n- Mutation results use regular identifiers: `result = Mutation(...)`, NOT `$result`\n- Show loading state: `result.status == \"loading\" ? TextContent(\"Saving...\") : null`".to_string()
}

fn action_section(tool_calls: bool, bindings: bool, custom: &[String]) -> String {
    let mut steps: Vec<String> = crate::builtins::BUILTIN_STEP_NAMES
        .iter()
        .filter(|name| match **name {
            "Run" => tool_calls,
            "Set" | "Reset" => bindings,
            _ => true,
        })
        .map(|name| format!("- @{}", builtin_step_signature(name)))
        .collect();
    steps.extend(custom.iter().cloned());

    let mut examples: Vec<String> = Vec::new();
    if tool_calls {
        examples.push(
            "Example — mutation + refresh + reset (PREFERRED pattern):\n```\n$binding = \"default\"\nresult = Mutation(\"tool_name\", {field: $binding})\ndata = Query(\"tool_name\", {}, {rows: []})\nonSubmit = Action([@Run(result), @Run(data), @Reset($binding)])\n```".to_string(),
        );
    }
    examples.push("Example — simple nav:\n```\nviewBtn = Button(\"View\", @OpenUrl(\"https://example.com\"))\n```".to_string());

    let mut rules =
        vec!["- An action can be assigned to a variable or inlined: Button(\"Go\", onSubmit) and Button(\"Go\", Action([...])) both work".to_string()];
    if tool_calls {
        rules.push(
            "- If a @Run(mutation) step fails, remaining steps are skipped (halt on failure)"
                .to_string(),
        );
        rules.push(
            "- @Run(queryRef) re-fetches the query (fire-and-forget, cannot fail)".to_string(),
        );
    }
    format!(
        "{ACTION_HEADER}\n\nAn action wires a button click to operations. Pass one @-prefixed step bare, e.g. Button(\"Ask\", @ToAssistant(\"Tell me more\")). Put several steps in Action([...]), e.g. Button(\"Read\", Action([@OpenUrl(\"https://example.com\"), @ToAssistant(\"Summarize this page\")])). Steps execute in order.\nButtons without an action automatically send their label to the assistant (equivalent to @ToAssistant(label)).\n\nAvailable steps:\n{}\n\n{}\n\n{}",
        steps.join("\n"),
        examples.join("\n\n"),
        rules.join("\n")
    )
}

fn interactive_filters_section() -> String {
    "## Interactive Filters\n\nTo let the user filter data with a dropdown:\n1. Declare a $variable with a default: `$dateRange = \"14\"`\n2. Create a Select with name, items, and binding: `Select(\"dateRange\", [SelectItem(\"7\", \"Last 7 days\"), ...], null, null, $dateRange)`\n3. Wrap in FormControl for a label: `FormControl(\"Date Range\", Select(...))`\n4. Pass $dateRange in Query args: `Query(\"tool\", {dateRange: $dateRange}, {defaults})`\n5. When the user changes the Select, $dateRange updates and the Query automatically re-fetches\n\nFILTER WIRING RULE: If a $binding filter is visible in the UI, EVERY relevant Query MUST reference that $binding in its args. Never show a filter dropdown while hardcoding the query args.\n\nRules for $variables:\n- $variables hold simple values (strings or numbers), NOT arrays or objects\n- $variables must be bound to a Select/Input component via the value argument (last positional arg) to be interactive\n- Queries must use regular identifiers (NOT $variables): `metrics = Query(...)` not `$metrics = Query(...)`\n- **Auto-declare**: You do NOT need to explicitly declare $variables. If you use `$foo` without declaring it, the parser auto-creates `$foo = null`. You can still declare explicitly to set a default: `$days = \"14\"`\n\n## Forms\n\nSimple form — no $bindings needed. Field values are managed internally by the Form via the name prop:\n```\ncontactForm = Form(\"contact\", submitBtn, [nameField, emailField])\nnameField = FormControl(\"Name\", Input(\"name\", \"Your name\", \"text\", {required: true}))\nemailField = FormControl(\"Email\", Input(\"email\", \"your@email.com\", \"email\", {required: true, email: true}))\nsubmitBtn = Button(\"Submit\")\n```\n\nUse $bindings when you need to read field values elsewhere (in Action context, Query args, or conditionals). They are auto-declared:\n```\n$role = \"engineer\"\ncontactForm = Form(\"contact\", submitBtn, [nameField, emailField, roleField])\nnameField = FormControl(\"Name\", Input(\"name\", \"Enter your name\", \"text\", {required: true}, $name))\nemailField = FormControl(\"Email\", Input(\"email\", \"Enter your email\", \"email\", {required: true, email: true}, $email))\nroleField = FormControl(\"Role\", Select(\"role\", [SelectItem(\"engineer\", \"Engineer\"), SelectItem(\"designer\", \"Designer\"), SelectItem(\"pm\", \"PM\")], null, {required: true}, $role))\nsubmitBtn = Button(\"Submit\")\n```\n\nFor form + mutation patterns (create, refresh, reset), see the Action section example above.\n\nIMPORTANT: Always add validation rules to form fields used with Mutations. Use OBJECT syntax: {required: true, email: true, minLength: 8}. The renderer shows error messages automatically and blocks submit when validation fails.".to_string()
}

fn edit_mode_section() -> String {
    "## Edit Mode\n\nThe runtime merges by statement name: same name = replace, new name = append.\nOutput ONLY statements that changed or are new. Everything else is kept automatically.\n\n### Delete\nTo remove a component, re-declare its parent without that component in the parent's children array. The removed component and any statements only it referenced are automatically garbage-collected.\n\n### Patch size guide\n- Changing a title or label: 1 statement\n- Adding a component: 2-3 statements (the new component + parent update)\n- Removing a component: 1 statement (re-declare parent without the removed child)\n- Adding a filter + wiring to query: 3-5 statements\n- Restructuring into tabs: 5-10 statements\n\n### Rules\n- Reuse existing statement names exactly — do not rename\n- Do NOT re-emit unchanged statements — the runtime keeps them\n- A typical edit patch is 1-10 statements, not 20+\n- If the existing code already satisfies the request, output only the root statement\n- NEVER output the entire program as a patch. Only output what actually changes\n- If you are about to output more than 10 statements, reconsider — most edits need fewer".to_string()
}

fn streaming_rules(root_name: &str, supports_expressions: bool, tool_calls: bool) -> String {
    let mut steps = vec![format!(
        "1. `root = {root_name}(...)` — UI shell appears immediately"
    )];
    if supports_expressions {
        steps.push("2. $variable declarations — state ready for bindings".to_string());
        if tool_calls {
            steps.push(
                "3. Query statements — defaults resolve immediately so components render with data"
                    .to_string(),
            );
        }
        let n = steps.len();
        steps.push(format!(
            "{}. Component definitions — fill in with data already available",
            n + 1
        ));
        steps.push(format!("{}. Data values — leaf content last", n + 2));
    } else {
        steps.push("2. Component definitions — fill in as they stream".to_string());
        steps.push("3. Data values — leaf content last".to_string());
    }
    format!(
        "## Hoisting & Streaming (CRITICAL)\n\nopenui-lang supports hoisting: a reference can be used BEFORE it is defined. The parser resolves all references after the full input is parsed.\n\nDuring streaming, the output is re-parsed on every chunk. Undefined references are temporarily unresolved and appear once their definitions stream in. This creates a progressive top-down reveal — structure first, then data fills in.\n\n**Recommended statement order for optimal streaming:**\n{}\n\nAlways write the root = {root_name}(...) statement first so the UI shell appears immediately, even before child data has streamed in.",
        steps.join("\n")
    )
}

fn inline_mode_section() -> String {
    "## Inline Mode\n\nYou are in inline mode. You can respond in two ways:\n\n### 1. Code response (when the user wants to CREATE or CHANGE the UI)\nWrap openui-lang code in triple-backtick fences. You can include explanatory text before/after:\n\nHere's your dashboard:\n\n```openui-lang\nroot = RootComp([header, content])\nheader = SomeHeader(\"Title\")\ncontent = SomeContent(\"Hello world\")\n```\n\nI created a simple layout with a header.\n\n### 2. Text-only response (when the user asks a QUESTION)\nIf the user asks \"what is this?\", \"explain the chart\", \"how does this work\", etc. — respond with plain text. Do NOT output any openui-lang code. The existing dashboard stays unchanged.\n\n### Rules\n- When the user asks for changes, output ONLY the changed/new statements in a fenced block\n- When the user asks a question, respond with text only — NO code. The dashboard stays unchanged.\n- The parser extracts code from fences automatically. Text outside fences is shown as chat.".to_string()
}

fn tool_workflow_section() -> String {
    "## Data Workflow\n\nWhen tools are available, follow this workflow:\n1. FIRST: Call the most relevant tool to inspect the real data shape before generating code\n2. Use Query() for READ operations (data that should stay live) — NEVER hardcode tool results as literal arrays or objects\n3. Use Mutation() for WRITE operations (create, update, delete) — triggered by button clicks via @Run(mutationRef)\n4. Use the real data from step 1 as condensed Query defaults (3-5 rows) so the UI renders immediately\n5. Use @-prefixed builtins (@Count, @Filter, @Sort, @Sum) on Query results for KPIs and aggregations — the runtime evaluates these live on every refresh\n6. Hardcoded arrays are ONLY for static display data (labels, options) where no tool exists\n\nWRONG — you called a tool and got data back, but you inlined the results:\n```\nopenCount = 2\nitem1 = SomeComp(\"first item title\")\nitem2 = SomeComp(\"second item title\")\nlist = SomeList([item1, item2])\nchart = SomeChart([\"A\", \"B\"], [12, 8])\n```\nThis is static — it shows stale data and won't update. Creating item1, item2, item3... manually is ALWAYS wrong when a tool exists.\n\nRIGHT — use Query() for live data, Mutation() for writes, @builtins to derive values:\n```\ndata = Query(\"tool_name\", {}, {rows: []})\nopenCount = @Count(@Filter(data.rows, \"field\", \"==\", \"value\"))\nlist = @Each(data.rows, \"item\", SomeComp(item.title, item.field))\ncreateResult = Mutation(\"create_tool\", {title: $title})\nsubmitBtn = Button(\"Create\", Action([@Run(createResult), @Run(data), @Reset($title)]))\n```\nEverything derives from the Query — when data refreshes, the entire dashboard updates automatically.".to_string()
}

fn important_rules(root_name: &str, tool_calls: bool, bindings: bool) -> String {
    let mut verify = vec![
        format!("1. root = {root_name}(...) is the FIRST line (for optimal streaming)."),
        "2. Every referenced name is defined. Every defined name (other than root) is reachable from root.".to_string(),
    ];
    if tool_calls {
        verify.push("3. Every Query result is referenced by at least one component.".to_string());
    }
    if bindings {
        verify.push(format!(
            "{}. Every $binding appears in at least one component or expression.",
            if tool_calls { 4 } else { 3 }
        ));
    }
    if tool_calls && bindings {
        verify.push(
            "5. Every visible filter $binding appears in at least one Query args object."
                .to_string(),
        );
    }
    format!(
        "## Important Rules\n- Choose components that best represent the content (tables for comparisons, charts for trends, forms for input, etc.)\n\n## Final Verification\nBefore finishing, walk your output and verify:\n{}",
        verify.join("\n")
    )
}

fn render_tool(tool: &ToolDescriptor) -> String {
    match tool {
        ToolDescriptor::Name(name) => format!("- {name}"),
        ToolDescriptor::Spec(spec) => {
            let props = spec
                .input_schema
                .get("properties")
                .and_then(Json::as_object);
            let required: Vec<&str> = spec
                .input_schema
                .get("required")
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            let args = props
                .map(|props| {
                    props
                        .iter()
                        .map(|(k, v)| {
                            let opt = if required.contains(&k.as_str()) {
                                ""
                            } else {
                                "?"
                            };
                            format!("{k}{opt}: {}", json_schema_type_str(v))
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let return_type = if spec.output_schema.is_null() {
                String::new()
            } else {
                format!(" → {}", json_schema_type_str(&spec.output_schema))
            };
            let mut line = format!("- {}({args}){return_type}", spec.name);
            if let Some(description) = &spec.description {
                line.push_str(&format!("\n  {description}"));
            }
            line
        }
    }
}

fn json_schema_type_str(schema: &Json) -> String {
    let Some(obj) = schema.as_object() else {
        return "any".to_string();
    };
    match obj.get("type").and_then(Json::as_str) {
        Some("string") => match obj.get("enum").and_then(Json::as_array) {
            Some(values) => values
                .iter()
                .map(|v| format!("\"{}\"", v.as_str().unwrap_or_default()))
                .collect::<Vec<_>>()
                .join(" | "),
            None => "string".to_string(),
        },
        Some("number") | Some("integer") => "number".to_string(),
        Some("boolean") => "boolean".to_string(),
        Some("array") => match obj.get("items") {
            Some(items) => format!("{}[]", json_schema_type_str(items)),
            None => "any[]".to_string(),
        },
        Some("object") => match obj.get("properties").and_then(Json::as_object) {
            Some(props) if !props.is_empty() => {
                let required: Vec<&str> = obj
                    .get("required")
                    .and_then(Json::as_array)
                    .map(|a| a.iter().filter_map(Json::as_str).collect())
                    .unwrap_or_default();
                let fields: Vec<String> = props
                    .iter()
                    .map(|(k, v)| {
                        let opt = if required.contains(&k.as_str()) {
                            ""
                        } else {
                            "?"
                        };
                        format!("{k}{opt}: {}", json_schema_type_str(v))
                    })
                    .collect();
                format!("{{{}}}", fields.join(", "))
            }
            _ => "object".to_string(),
        },
        _ => "any".to_string(),
    }
}

fn default_for_schema(schema: &Json) -> Json {
    let Some(obj) = schema.as_object() else {
        return Json::Null;
    };
    match obj.get("type").and_then(Json::as_str) {
        Some("string") => Json::String(String::new()),
        Some("number") | Some("integer") => Json::from(0),
        Some("boolean") => Json::Bool(false),
        Some("array") => Json::Array(Vec::new()),
        Some("object") => match obj.get("properties").and_then(Json::as_object) {
            Some(props) if !props.is_empty() => Json::Object(
                props
                    .iter()
                    .map(|(k, v)| (k.clone(), default_for_schema(v)))
                    .collect(),
            ),
            _ => Json::Object(Default::default()),
        },
        _ => Json::Null,
    }
}

fn render_tools_section(tools: &[ToolDescriptor]) -> String {
    let mut lines = vec![
        "## Available Tools".to_string(),
        String::new(),
        "Use these with Query() for read operations or Mutation() for write operations. The LLM decides which is appropriate based on the tool's purpose.".to_string(),
        String::new(),
    ];
    for tool in tools {
        lines.push(render_tool(tool));
    }
    let with_output: Vec<&ToolSpec> = tools
        .iter()
        .filter_map(|t| match t {
            ToolDescriptor::Spec(spec) if !spec.output_schema.is_null() => Some(spec),
            _ => None,
        })
        .collect();
    if !with_output.is_empty() {
        lines.push(String::new());
        lines.push("### Default values for Query results".to_string());
        lines.push(String::new());
        lines.push("Use these shapes as minimal Query defaults:".to_string());
        for tool in with_output {
            lines.push(format!(
                "- {}: `{}`",
                tool.name,
                serde_json::to_string(&default_for_schema(&tool.output_schema)).unwrap_or_default()
            ));
        }
    }
    lines.push(String::new());
    lines.push("CRITICAL: Use ONLY the tools listed above in Query() and Mutation() calls. Do NOT invent or guess tool names. If the user asks for functionality that doesn't match any available tool, use realistic mock data instead of fabricating a tool call.".to_string());
    lines.join("\n")
}

/// A restricted action slot in a signature, e.g. `share?: @CopyToClipboard | @OpenUrl`.
fn restricted_slot(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if (bytes[i] == b':' || bytes[i] == b'|')
            && bytes[i + 1] == b' '
            && bytes[i + 2] == b'@'
            && bytes
                .get(i + 3)
                .map(|c| c.is_ascii_uppercase())
                .unwrap_or(false)
        {
            return true;
        }
        i += 1;
    }
    false
}

/// `type?: "a" | "b" = "b"`: a default printed after an argument's type.
fn default_in_signature(line: &str) -> bool {
    let bytes = line.as_bytes();
    for i in 1..bytes.len() {
        if bytes[i] == b' '
            && bytes[i - 1] == b'='
            && !matches!(bytes.get(i + 1), Some(b'='))
            && !matches!(
                bytes.get(i.wrapping_sub(2)),
                Some(b'=') | Some(b'!') | Some(b'<') | Some(b'>')
            )
        {
            return true;
        }
    }
    false
}

/// A signature without its description and string literals.
fn arguments_of(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            out.push_str("\"\"");
            let mut escaped = false;
            for c in chars.by_ref() {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    break;
                }
            }
        } else if c == '—' {
            break;
        } else {
            out.push(c);
        }
    }
    out
}

fn named_type_lines(spec: &PromptSpec) -> Vec<String> {
    let Some(schema) = &spec.schema else {
        return Vec::new();
    };
    let Some(defs) = schema.get("$defs").and_then(Json::as_object) else {
        return Vec::new();
    };
    let components: std::collections::BTreeSet<String> = schema
        .get("properties")
        .and_then(Json::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_else(|| spec.components.iter().map(|(k, _)| k.clone()).collect());
    let mut actions: std::collections::BTreeSet<String> =
        ["ActionExpression", "OpenUrl", "ToAssistant"]
            .into_iter()
            .map(str::to_string)
            .collect();
    if let Some(custom) = schema.get("actions").and_then(Json::as_object) {
        actions.extend(custom.keys().cloned());
    }
    let mut lines = Vec::new();
    for (name, body) in defs {
        if components.contains(name) || actions.contains(name) || is_hoisted_recursion(name) {
            continue;
        }
        lines.push(format!(
            "{name} = {}",
            json_type_text_custom(body, &actions)
        ));
    }
    lines
}

fn is_hoisted_recursion(name: &str) -> bool {
    let rest = name.strip_prefix("__schema").unwrap_or("");
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

fn json_type_text_custom(node: &Json, actions: &std::collections::BTreeSet<String>) -> String {
    let Some(obj) = node.as_object() else {
        return "any".to_string();
    };
    if let Some(Json::String(r)) = obj.get("$ref") {
        let name = r.rsplit('/').next().unwrap_or(r);
        if is_hoisted_recursion(name) {
            return "any".to_string();
        }
        if actions.contains(name) && name != "ActionExpression" {
            return format!("@{name}");
        }
        return name.to_string();
    }
    if let Some(options) = obj
        .get("anyOf")
        .or_else(|| obj.get("oneOf"))
        .and_then(Json::as_array)
    {
        let mut types: Vec<String> = Vec::new();
        for option in options {
            let t = json_type_text_custom(option, actions);
            if !types.contains(&t) {
                types.push(t);
            }
        }
        return types.join(" | ");
    }
    if let Some(values) = obj.get("enum").and_then(Json::as_array) {
        return values
            .iter()
            .map(|v| serde_json::to_string(v).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(" | ");
    }
    if let Some(v) = obj.get("const") {
        return serde_json::to_string(v).unwrap_or_default();
    }
    if let Some(types) = obj.get("type").and_then(Json::as_array) {
        let mut out: Vec<String> = Vec::new();
        for t in types {
            let mut copy = obj.clone();
            copy.insert("type".to_string(), t.clone());
            let text = json_type_text_custom(&Json::Object(copy), actions);
            if !out.contains(&text) {
                out.push(text);
            }
        }
        return out.join(" | ");
    }
    match obj.get("type").and_then(Json::as_str) {
        Some("string") | Some("boolean") | Some("null") => obj
            .get("type")
            .and_then(Json::as_str)
            .unwrap_or("any")
            .to_string(),
        Some("number") | Some("integer") => "number".to_string(),
        Some("array") => match obj.get("items") {
            Some(items) if items.is_object() => {
                let inner = json_type_text_custom(items, actions);
                if has_top_level_union(&inner) {
                    format!("({inner})[]")
                } else {
                    format!("{inner}[]")
                }
            }
            _ => "any[]".to_string(),
        },
        Some("object") => match obj.get("properties").and_then(Json::as_object) {
            Some(props) if !props.is_empty() => {
                let required: Vec<&str> = obj
                    .get("required")
                    .and_then(Json::as_array)
                    .map(|a| a.iter().filter_map(Json::as_str).collect())
                    .unwrap_or_default();
                let fields: Vec<String> = props
                    .iter()
                    .map(|(name, value)| {
                        let has_default =
                            value.get("default").is_some() && required.contains(&name.as_str());
                        let opt = if !required.contains(&name.as_str()) || has_default {
                            "?"
                        } else {
                            ""
                        };
                        let dflt = if has_default {
                            format!(
                                " = {}",
                                serde_json::to_string(&value["default"]).unwrap_or_default()
                            )
                        } else {
                            String::new()
                        };
                        format!(
                            "{name}{opt}: {}{dflt}",
                            json_type_text_custom(value, actions)
                        )
                    })
                    .collect();
                format!("{{{}}}", fields.join(", "))
            }
            _ => match obj.get("additionalProperties") {
                Some(extra) if extra.is_object() => {
                    format!("Record<string, {}>", json_type_text_custom(extra, actions))
                }
                _ => "{}".to_string(),
            },
        },
        _ => "any".to_string(),
    }
}

fn component_signatures(spec: &PromptSpec, tool_calls: bool, bindings: bool) -> String {
    let mut lines = vec![
        SIGNATURES_HEADER.to_string(),
        String::new(),
        SIGNATURES_INTRO.to_string(),
    ];
    let mut signatures: Vec<String> = spec
        .components
        .iter()
        .chain(spec.functions.iter())
        .chain(spec.actions.iter())
        .map(|(_, c)| c.signature.clone())
        .collect();
    let types = named_type_lines(spec);
    let type_bodies: Vec<String> = types
        .iter()
        .map(|line| match line.find(" = ") {
            Some(at) => line[at + 3..].to_string(),
            None => line.clone(),
        })
        .collect();
    signatures.extend(type_bodies);
    if signatures
        .iter()
        .any(|line| default_in_signature(&arguments_of(line)))
    {
        lines
            .push("`= value` after an argument is the value used when it is left out.".to_string());
    }
    let uses_action_expression = spec
        .components
        .iter()
        .any(|(_, c)| c.signature.contains("ActionExpression") || restricted_slot(&c.signature));
    if uses_action_expression {
        let all_steps: Vec<String> = crate::builtins::BUILTIN_STEP_NAMES
            .iter()
            .filter(|name| match **name {
                "Run" => tool_calls,
                "Set" | "Reset" => bindings,
                _ => true,
            })
            .map(|name| format!("@{name}"))
            .chain(spec.actions.iter().map(|(name, _)| format!("@{name}")))
            .collect();
        lines.push(format!(
            "Props typed `ActionExpression` accept one @step, or Action([@steps...]) for several. See the Action section for available steps ({}).",
            all_steps.join(", ")
        ));
        if spec
            .components
            .iter()
            .any(|(_, c)| restricted_slot(&c.signature))
        {
            lines.push(
                "Props typed like `@OpenUrl | @ToAssistant` accept only the steps listed."
                    .to_string(),
            );
        }
    }
    if bindings
        || spec
            .components
            .iter()
            .any(|(_, c)| c.signature.contains("$binding"))
    {
        lines.push(
            "Props marked `$binding<type>` accept a `$variable` reference for two-way binding."
                .to_string(),
        );
    }
    let format_sig = |c: &ComponentPromptSpec| match &c.description {
        Some(d) => format!("{} — {}", c.signature, d),
        None => c.signature.clone(),
    };
    if !spec.component_groups.is_empty() {
        let mut grouped: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for group in &spec.component_groups {
            lines.push(String::new());
            lines.push(format!("### {}", group.name));
            for name in &group.components {
                if grouped.contains(name) {
                    continue;
                }
                if let Some((_, comp)) = spec.components.iter().find(|(n, _)| n == name) {
                    grouped.insert(name.clone());
                    lines.push(format_sig(comp));
                }
            }
            if !group.notes.is_empty() {
                lines.push(String::new());
                for note in &group.notes {
                    lines.push(note.clone());
                }
            }
        }
        let ungrouped: Vec<&(String, ComponentPromptSpec)> = spec
            .components
            .iter()
            .filter(|(n, _)| !grouped.contains(n))
            .collect();
        if !ungrouped.is_empty() {
            lines.push(String::new());
            lines.push("### Other".to_string());
            for (_, comp) in ungrouped {
                lines.push(format_sig(comp));
            }
        }
    } else {
        lines.push(String::new());
        for (_, comp) in &spec.components {
            lines.push(format_sig(comp));
        }
    }
    if !types.is_empty() {
        lines.push(String::new());
        lines.push(TYPES_HEADER.to_string());
        lines.extend(types);
    }
    lines.join("\n")
}

/// Generate the full system prompt for a library spec.
pub fn generate_prompt(spec: &PromptSpec) -> String {
    let root_name = spec
        .root
        .clone()
        .unwrap_or_else(|| "SomeComponent".to_string());
    let has_tools = !spec.tools.is_empty();
    let tool_calls = spec.tool_calls.unwrap_or(has_tools);
    let bindings = spec.bindings.unwrap_or(tool_calls);
    let supports_expressions = tool_calls || bindings;

    let mut parts: Vec<String> = vec![
        spec.preamble
            .clone()
            .unwrap_or_else(|| PREAMBLE.to_string()),
    ];
    parts.push(String::new());
    parts.push(syntax_rules(&root_name, supports_expressions, bindings));
    parts.push(String::new());
    parts.push(component_signatures(spec, tool_calls, bindings));

    let custom_functions: Vec<String> = spec
        .functions
        .iter()
        .map(|(_, f)| function_line(f))
        .collect();
    if spec.builtin_functions.unwrap_or(supports_expressions) {
        parts.push(String::new());
        parts.push(builtin_functions_section(&custom_functions, tool_calls));
    } else if !custom_functions.is_empty() {
        parts.push(String::new());
        parts.push(format!(
            "## Built-in Functions\n\n{}",
            custom_functions.join("\n")
        ));
    }

    if tool_calls {
        parts.push(String::new());
        parts.push(query_section());
        parts.push(String::new());
        parts.push(mutation_section());
    }

    let custom_actions: Vec<String> = spec
        .actions
        .iter()
        .map(|(_, a)| format!("- {}", function_line(a)))
        .collect();
    let uses_action_expression = spec
        .components
        .iter()
        .any(|(_, c)| c.signature.contains("ActionExpression") || restricted_slot(&c.signature));
    if uses_action_expression {
        parts.push(String::new());
        parts.push(action_section(tool_calls, bindings, &custom_actions));
    } else if !custom_actions.is_empty() {
        parts.push(String::new());
        parts.push(format!(
            "{ACTION_HEADER}\n\nPass one step, or Action([...]) with several steps, as a button's action.\n\nAvailable steps:\n{}",
            custom_actions.join("\n")
        ));
    }

    if tool_calls && bindings {
        parts.push(String::new());
        parts.push(interactive_filters_section());
    }
    if tool_calls {
        parts.push(String::new());
        parts.push(tool_workflow_section());
    }
    if !spec.tools.is_empty() {
        parts.push(String::new());
        parts.push(render_tools_section(&spec.tools));
    }
    parts.push(String::new());
    parts.push(streaming_rules(
        &root_name,
        supports_expressions,
        tool_calls,
    ));

    let all_examples: Vec<&String> = spec
        .examples
        .iter()
        .chain(spec.tool_examples.iter())
        .collect();
    if !all_examples.is_empty() {
        parts.push(String::new());
        parts.push("## Examples".to_string());
        parts.push(String::new());
        for example in all_examples {
            parts.push(example.clone());
            parts.push(String::new());
        }
    }
    if spec.edit_mode {
        parts.push(String::new());
        parts.push(edit_mode_section());
    }
    if spec.inline_mode {
        parts.push(String::new());
        parts.push(inline_mode_section());
    }
    parts.push(important_rules(&root_name, tool_calls, bindings));
    if !spec.additional_rules.is_empty() {
        parts.push(String::new());
        for rule in &spec.additional_rules {
            parts.push(format!("- {rule}"));
        }
    }
    parts.join("\n")
}
