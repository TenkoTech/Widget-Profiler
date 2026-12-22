//! Arrange the Widget Profiler: the order of its tabs, the metric columns of its widget, plugin and startup tables, and compact rows.
//! Select a recorded session, then choose a metric. Tenko measures, aggregates and sorts every value and keeps each title and unit.
//! Opening or changing this layout never starts or stops recording and never reads a session again.
use serde_json::{json, Value};
use tenko_layout_sdk::bindings;

// Action, short caption and public icon. An empty icon keeps Tenko's glyph.
// Edit the last two values or reorder the layout below. Actions stay local.
const BUTTONS: &[(&str, &str, &str)] = &[
    ("widgets", "Widgets", "eye"),
    ("plugins", "Plugins", "folder"),
    ("startups", "Startup", "clock"),
    ("slowest", "Slow connections", "history"),
    ("busiest", "Busy widgets", "sliders"),
];

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "overview" => &["widgets", "plugins", "startups"],
        "boot" => &["startups", "plugins", "slowest"],
        _ => &["slowest", "busiest", "plugins", "startups"],
    }
}

// The profiler's three tables. Tenko fills every cell from its own measurements and keeps the
// recording, the session, the sort and each startup's breakdown.
struct View {
    // The tabs from left to right: "widget-table", "plugin-table" and "startup-table", each once.
    // A layout never switches the open tab.
    tabs: [&'static str; 3],
    // Each table lists its columns in order, as a field and a caption, each field at most once.
    // Tenko keeps its own title and unit as the header. A caption that differs from that title
    // follows it in the tooltip: up to 36 characters, starting with a letter or digit.
    // The column a table is sorted by always shows: Tenko adds it after the others when it is left out.
    //
    // Widget table: "tag" (required), "plugin", "unique", "connects", "reconnects",
    // "avg-render", "avg-connected", "max-connected", "total".
    widgets: &'static [(&'static str, &'static str)],
    // Plugin totals: "plugin" (required), "widgets", "unique", "connects", "reconnects", "total", "max".
    plugins: &'static [(&'static str, &'static str)],
    // Startups: "time" (required), "duration", "widgets" and "leaders" (the top three plugins) on each
    // startup's line, then "count", "total", "max" and "average" in its breakdown after the Plugin column.
    // The line has no header row, so a caption there shows in the value's tooltip.
    startups: &'static [(&'static str, &'static str)],
    // Tighter cells and startup rows.
    compact: bool,
}

// Tenko's own tables: every metric in Tenko's order, under Tenko's titles.
const COST: View = View {
    tabs: ["widget-table", "plugin-table", "startup-table"],
    widgets: &[
        ("tag", "Tag Name"), ("plugin", "Plugin"), ("unique", "Unique"), ("connects", "Connects"), ("reconnects", "Reconnects"),
        ("avg-render", "Avg Render (ms)"), ("avg-connected", "Avg Connected (ms)"), ("max-connected", "Max Connected (ms)"),
        ("total", "Total (ms)"),
    ],
    plugins: &[
        ("plugin", "Plugin"), ("widgets", "Widgets"), ("unique", "Unique"), ("connects", "Connects"), ("reconnects", "Reconnects"),
        ("total", "Total (ms)"), ("max", "Max (ms)"),
    ],
    startups: &[
        ("time", "Time"), ("duration", "Duration"), ("widgets", "Widgets"), ("leaders", "Top plugins"),
        ("count", "Count"), ("total", "Total (ms)"), ("max", "Max (ms)"), ("average", "Avg (ms)"),
    ],
    compact: false,
};

// Totals first and fewer columns in every table.
const OVERVIEW: View = View {
    tabs: ["widget-table", "plugin-table", "startup-table"],
    widgets: &[
        ("tag", "Widget element"), ("plugin", "Plugin"), ("total", "Time in total"), ("connects", "Connections"), ("unique", "Instances"),
    ],
    plugins: &[("plugin", "Plugin"), ("total", "Time in total"), ("widgets", "Widget types"), ("connects", "Connections")],
    startups: &[
        ("time", "Finished at"), ("duration", "Startup time"), ("widgets", "Widgets started"), ("count", "Widgets"), ("total", "Time in total"),
    ],
    compact: false,
};

// Startups first, the slowest values leading, compact rows.
const BOOT: View = View {
    tabs: ["startup-table", "plugin-table", "widget-table"],
    widgets: &[
        ("tag", "Widget element"), ("max-connected", "Slowest connection"), ("avg-connected", "Average connection"),
        ("avg-render", "Average render"), ("total", "Time in total"), ("plugin", "Plugin"),
    ],
    plugins: &[("plugin", "Plugin"), ("max", "Slowest single event"), ("total", "Time in total"), ("widgets", "Widget types")],
    startups: &[
        ("time", "Finished at"), ("duration", "Startup time"), ("leaders", "Slowest plugins"), ("widgets", "Widgets started"),
        ("max", "Slowest widget"), ("total", "Time in total"), ("average", "Average per widget"), ("count", "Widgets"),
    ],
    compact: true,
};

fn view(layout: &str) -> &'static View {
    match layout {
        "overview" => &OVERVIEW,
        "boot" => &BOOT,
        _ => &COST,
    }
}

// The shortcut row above the tables. Tenko binds each action to the matching
// local command and adds its description to the tooltip.
fn toolbar(settings: &Value) -> Result<Vec<Value>, String> {
    let layout = tools(settings["layout"].as_str().unwrap_or_default());
    let first = settings["first"].as_str().filter(|key| BUTTONS.iter().any(|b| b.0 == *key));
    let style = settings["toolbar"].as_str().unwrap_or_default();
    let count = if style == "compact" { 2 } else { BUTTONS.len() };
    let mut nodes = vec![json!({"id":"tools","kind":"row","parent":null,"props":{"wrap":true}})];
    let others = layout.iter().copied().filter(|key| Some(*key) != first);
    for id in first.into_iter().chain(others).take(count) {
        let &(_, caption, icon) = BUTTONS.iter().find(|b| b.0 == id).ok_or("Unknown shortcut")?;
        let mut button = json!({"action":id, "label":id, "size":"compact"});
        if style != "system" {
            button["iconOnly"] = json!(true);
            button["label"] = json!(caption);
            if !icon.is_empty() { button["icon"] = json!(icon); }
        }
        nodes.push(json!({"id":id, "kind":"button", "parent":"tools", "props":button}));
    }
    Ok(nodes)
}

// Declare the three tables after the shortcuts, in tab order: each table's columns, then its row.
// No measurement, tag, plugin name or time is sent.
fn declare(nodes: &mut Vec<Value>, view: &View) -> Result<(), String> {
    // Each table's fields in Tenko's order. The first one names the table's rows and is required.
    let tables: [(&str, &[(&str, &str)], &[&str]); 3] = [
        ("widget-table", view.widgets, &["tag", "plugin", "unique", "connects", "reconnects", "avg-render", "avg-connected", "max-connected", "total"]),
        ("plugin-table", view.plugins, &["plugin", "widgets", "unique", "connects", "reconnects", "total", "max"]),
        ("startup-table", view.startups, &["time", "duration", "widgets", "leaders", "count", "total", "max", "average"]),
    ];
    // A misspelt, repeated or missing tab or column fails the render, so the tables never change without notice.
    if tables.iter().any(|table| !view.tabs.contains(&table.0)) {
        return Err("Unknown or repeated profiler tab".into());
    }
    for &(_, columns, fields) in &tables {
        let count = |field: &str| columns.iter().filter(|column| column.0 == field).count();
        if count(fields[0]) == 0 || columns.iter().any(|column| !fields.contains(&column.0) || count(column.0) > 1) {
            return Err("Unknown, repeated or missing profiler column".into());
        }
    }
    let density = if view.compact { json!({"token":"compact"}) } else { json!({}) };
    nodes.push(json!({"id":"view", "kind":"column", "parent":null, "props":density}));
    for tab in view.tabs {
        let &(section, columns, _) = tables.iter().find(|table| table.0 == tab).ok_or("Unknown profiler tab")?;
        let lane = format!("{section}.columns");
        nodes.push(json!({"id":section, "kind":"column", "parent":"view", "props":{}}));
        nodes.push(json!({"id":lane, "kind":"row", "parent":section, "props":{}}));
        for &(field, header) in columns {
            nodes.push(json!({"id":format!("{lane}.{field}"), "kind":"text", "parent":lane, "props":{"text":header}}));
        }
        // The item row stays the last child. Tenko draws every row, and the tables hold no actions.
        nodes.push(json!({"id":format!("{section}.row"), "kind":"row", "parent":section, "props":{}}));
    }
    Ok(())
}

struct Panel;

impl bindings::exports::nucleus::public_widget::widget::Guest for Panel {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid panel settings")?;
        // Older desktops get the original buttons.
        if input["panelToolbarVersion"].as_u64() != Some(1) {
            return tenko_layout_sdk::render(&props, tools);
        }
        let settings = &input["settings"];
        let mut nodes = toolbar(settings)?;
        if input["panelViewVersion"].as_u64().is_some_and(|version| version >= 1) {
            declare(&mut nodes, view(settings["layout"].as_str().unwrap_or_default()))?;
        }
        Ok(json!({"version":4, "nodes":nodes}).to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> { Ok(None) }
}

bindings::export!(Panel with_types_in bindings);
